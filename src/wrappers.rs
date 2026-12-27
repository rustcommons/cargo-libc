//! Discover and retain Cargo compiler-wrapper chains without parsing TOML.
use crate::flags::{CAPTURE, NEXT, NEXT_WORKSPACE, QUERY};
use std::{
    env,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
const LIMIT: usize = 1024 * 1024;
static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
struct Probe(PathBuf);
impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
/// Keep Cargo's workspace artifact identity tied to the recorded wrapper chain,
/// including host build scripts/proc macros (target rustflags cannot do that).
pub(crate) fn workspace_guard(
    source: &Path,
    wrappers: &[(String, String)],
) -> Result<PathBuf, String> {
    let bytes = fs::read(source)
        .map_err(|e| format!("cannot read workspace guard {}: {e}", source.display()))?;
    let identity = wrappers
        .iter()
        .map(|(key, value)| format!("{key}={value}\n"))
        .collect::<String>();
    // A cache discriminator, not an integrity check. Exact identity/content
    // comparisons below refuse collisions or modified entries.
    let mut hash = 0xcbf29ce484222325u64;
    for b in identity.bytes().chain(bytes.iter().copied()) {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|p| PathBuf::from(p).join(".cargo"))
        })
        .ok_or("cannot locate guard cache; set CARGO_HOME and regenerate settings")?;
    let dir = home.join("libc-rustc-guards").join(format!("{hash:016x}"));
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create guard cache {}: {e}; choose a writable CARGO_HOME and regenerate settings", dir.display()))?;
    let identity_path = dir.join("wrappers");
    if identity_path.exists() {
        if fs::read(&identity_path).map_err(|e| e.to_string())? != identity.as_bytes() {
            return Err(
                "guard cache identity differs; choose a clean CARGO_HOME and regenerate settings"
                    .into(),
            );
        }
    } else {
        let temp = dir.join(format!(
            "identity-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&temp, identity.as_bytes()).map_err(|e| e.to_string())?;
        if let Err(e) = fs::hard_link(&temp, &identity_path) {
            let _ = fs::remove_file(&temp);
            if fs::read(&identity_path).ok().as_deref() != Some(identity.as_bytes()) {
                return Err(e.to_string());
            }
        }
        let _ = fs::remove_file(&temp);
    }
    let dest = dir.join(
        source
            .file_name()
            .ok_or("workspace guard has no filename")?,
    );
    if dest.exists() {
        if fs::read(&dest).map_err(|e| e.to_string())? != bytes {
            return Err(
                "guard cache executable differs; choose a clean CARGO_HOME and regenerate settings"
                    .into(),
            );
        }
    } else {
        let temporary = dir.join(format!(
            "copy-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::copy(source, &temporary).map_err(|e| e.to_string())?;
        if let Err(e) = fs::hard_link(&temporary, &dest) {
            let _ = fs::remove_file(&temporary);
            if fs::read(&dest).ok().as_deref() != Some(bytes.as_slice()) {
                return Err(e.to_string());
            }
        }
        let _ = fs::remove_file(&temporary);
    }
    fs::canonicalize(dest).map_err(|e| e.to_string())
}

/// The wrappers Cargo selected in the invocation directory. Controlled failed
/// -vV queries expose one wrapper at a time without compiling any source or
/// running build scripts. Only an exact Cargo command header is accepted.
pub(crate) fn wrappers(
    cargo: &OsString,
    guards: &[&Path],
) -> Result<Vec<(String, String)>, String> {
    let root = env::temp_dir().join(format!(
        "cargo-libc-wrappers-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).map_err(|e| e.to_string())?;
    let probe = Probe(root);
    fs::create_dir(probe.0.join("src")).map_err(|e| e.to_string())?;
    fs::write(probe.0.join("Cargo.toml"), "[package]\nname='cargo-libc-wrapper-probe'\nversion='0.0.0'\nedition='2021'\n[workspace]\n").map_err(|e| e.to_string())?;
    fs::write(probe.0.join("src/lib.rs"), "").map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for (option, other, next) in [
        ("RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", NEXT),
        ("RUSTC_WORKSPACE_WRAPPER", "RUSTC_WRAPPER", NEXT_WORKSPACE),
    ] {
        let marker = format!(
            "cargo-libc-missing-compiler-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        );
        let record = probe.0.join(option);
        let output = Command::new(cargo).args(["check", "--offline", "--color", "never", "--manifest-path"]).arg(probe.0.join("Cargo.toml"))
            .args(["--target", super::toolchain::TARGET, "--target-dir"]).arg(probe.0.join("target"))
            .env("RUSTC", &marker).env(other, "").env(QUERY, &record).env_remove(CAPTURE).output()
            .map_err(|e| format!("cannot discover {option}/build.{}: {e}; unset {option} or correct that Cargo option and regenerate settings", option.to_lowercase().replace('_', "-")))?;
        let selected = if let Ok(file) = fs::File::open(record) {
            let mut saved = String::new();
            file.take((LIMIT + 1) as u64)
                .read_to_string(&mut saved)
                .map_err(|e| e.to_string())?;
            if saved.len() > LIMIT {
                return Err(format!("{option} saved wrapper exceeds 1 MiB; remove the old generated settings and regenerate"));
            }
            if saved.is_empty() {
                None
            } else {
                Some(saved)
            }
        } else {
            wrapper_command(&String::from_utf8_lossy(&output.stderr), &marker)
                .map_err(|e| format!("cannot safely chain {option}/build.{}: {e}; unset {option} or correct that Cargo option and regenerate settings\n{}", option.to_lowercase().replace('_', "-"), String::from_utf8_lossy(&output.stderr)))?
        };
        let value = match selected {
            None => String::new(),
            Some(value) => wrapper_path(&value, option, guards)?.to_str().ok_or_else(|| format!("{option} wrapper {value:?} is not UTF-8; choose a UTF-8 executable path and regenerate settings"))?.to_string(),
        };
        result.push((next.to_string(), value));
    }
    Ok(result)
}

pub(crate) fn wrapper_command(text: &str, marker: &str) -> Result<Option<String>, String> {
    if text.len() > LIMIT
        || marker.is_empty()
        || !marker
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err("unsupported Cargo wrapper query".into());
    }
    let line = text
        .lines()
        .find(|l| l.starts_with("error:"))
        .ok_or("Cargo did not expose its wrapper command")?;
    let command = line
        .strip_prefix("error: could not execute process `")
        .or_else(|| line.strip_prefix("error: process didn't exit successfully: `"))
        .ok_or("unrecognized Cargo wrapper command header")?;
    let (command, status) = command
        .split_once('`')
        .ok_or("unterminated Cargo wrapper command")?;
    if !status.starts_with(" (never executed)")
        && !status.starts_with(" (exit status:")
        && !status.starts_with(" (exit code:")
    {
        return Err("unrecognized Cargo wrapper command status".into());
    }
    if command == format!("{marker} -vV") {
        return Ok(None);
    }
    let path = command
        .strip_suffix(&format!(" {marker} -vV"))
        .filter(|p| !p.is_empty() && !p.chars().any(char::is_control))
        .ok_or("ambiguous Cargo wrapper command")?;
    Ok(Some(path.to_string()))
}
fn wrapper_path(value: &str, option: &str, guards: &[&Path]) -> Result<PathBuf, String> {
    let refuse = |why: &str| {
        format!("cannot safely chain {option}/build.{} wrapper {value:?}: {why}; select one installed executable with that option (put wrapper arguments in a script), or unset/remove it and regenerate settings", option.to_lowercase().replace('_', "-"))
    };
    if value.chars().any(char::is_control) || value.contains('`') {
        return Err(refuse("unsupported characters in executable path"));
    }
    let path = Path::new(value);
    let candidates = if path.is_absolute() || path.components().count() > 1 {
        vec![path.to_path_buf()]
    } else {
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .flat_map(|dir| {
                let path = dir.join(value);
                if cfg!(windows) && path.extension().is_none() {
                    vec![path.clone(), path.with_extension("exe")]
                } else {
                    vec![path]
                }
            })
            .collect()
    };
    let path = candidates
        .into_iter()
        .find_map(|p| fs::canonicalize(p).ok().filter(|p| p.is_file()))
        .ok_or_else(|| refuse("executable was not found"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(&path)
            .map_err(|e| refuse(&e.to_string()))?
            .permissions()
            .mode()
            & 0o111
            == 0
        {
            return Err(refuse("file is not executable"));
        }
    }
    if guards
        .iter()
        .any(|g| fs::canonicalize(g).ok().as_ref() == Some(&path))
    {
        return Err(refuse(
            "recursive cargo-libc guard; remove the old generated wrappers before regenerating",
        ));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cargo_headers_preserve_paths_spaces_and_windows_statuses() {
        assert_eq!(
            wrapper_command(
                "error: could not execute process `sentinel -vV` (never executed)",
                "sentinel"
            )
            .unwrap(),
            None
        );
        for (path, status) in [
            ("/sdk/fake wrapper", "exit status: 127"),
            (r"C:\sdk\fake wrapper.exe", "exit code: 1"),
        ] {
            assert_eq!(wrapper_command(&format!("warning: note\nerror: process didn't exit successfully: `{path} sentinel -vV` ({status})\n--- stderr\nuntrusted output"), "sentinel").unwrap(), Some(path.to_string()));
        }
        for text in [
            "error: other `wrapper sentinel -vV` (exit status: 1)",
            "error: could not execute process `wrapper other -vV` (never executed)",
            "error: could not execute process `wrapper sentinel -vV` (unknown)",
            "no Cargo header",
        ] {
            assert!(wrapper_command(text, "sentinel").is_err(), "{text}");
        }
        assert!(wrapper_command("", "bad marker").is_err());
    }
    #[test]
    fn missing_recursive_and_non_executable_wrappers_refuse_with_remedy() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = env::temp_dir().join(format!(
                "cargo-libc-nonexec-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::write(&path, "not executable").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            let error =
                wrapper_path(path.to_str().unwrap(), "RUSTC_WORKSPACE_WRAPPER", &[]).unwrap_err();
            fs::remove_file(path).unwrap();
            assert!(error.contains("not executable"));
            assert!(error.contains("RUSTC_WORKSPACE_WRAPPER/build.rustc-workspace-wrapper"));
        }
        let actual = std::env::current_exe().unwrap();
        let error =
            wrapper_path(actual.to_str().unwrap(), "RUSTC_WRAPPER", &[&actual]).unwrap_err();
        assert!(error.contains("recursive"));
        assert!(error.contains("RUSTC_WRAPPER/build.rustc-wrapper"));
        assert!(error.contains("select one installed executable"));
        assert!(wrapper_path(
            "cargo-libc-nonexistent-wrapper-for-unit-test",
            "RUSTC_WRAPPER",
            &[]
        )
        .unwrap_err()
        .contains("was not found"));
        assert_eq!(
            wrapper_path(actual.to_str().unwrap(), "RUSTC_WRAPPER", &[]).unwrap(),
            fs::canonicalize(actual).unwrap()
        );
    }
}

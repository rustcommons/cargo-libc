//! Best-effort GNU ld reference traces from a diagnostic-only relink.
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
const LIMIT: u64 = 16 * 1024 * 1024;
pub(crate) const DIRECTORY: &str = "CARGO_LIBC_LINK_EVIDENCE_DIR";
pub(crate) const BASELINE: &str = "CARGO_LIBC_LINK_EVIDENCE_GLIBC";
static NEXT: AtomicUsize = AtomicUsize::new(0);
pub(crate) struct Directory(pub(crate) PathBuf);
impl Directory {
    pub(crate) fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "cargo-libc-origin-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Parse only exact GNU ld reference lines for this symbol. Multiple distinct
/// referring inputs are ambiguous; neither definitions nor diagnostics count.
pub(crate) fn reference(text: &str, symbol: &str) -> Option<(String, String)> {
    if text.len() > LIMIT as usize || symbol.is_empty() || symbol.chars().any(char::is_whitespace) {
        return None;
    }
    let suffix = format!(": reference to {symbol}");
    let base_suffix = format!(
        ": reference to {}",
        symbol.split_once('@').map_or(symbol, |p| p.0)
    );
    let mut inputs = BTreeSet::new();
    for line in text.lines() {
        let Some(prefix) = line
            .strip_suffix(&suffix)
            .or_else(|| line.strip_suffix(&base_suffix))
        else {
            continue;
        };
        let (tool, object) = prefix.split_once(": ")?;
        if Path::new(tool).file_name().is_none_or(|n| n != "ld.bfd")
            || object.is_empty()
            || object.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return None;
        }
        // Trace inputs can be objects or archive members. Do not accept arbitrary
        // linker chatter, or classify a shared library as an originating object.
        if object.ends_with(".o") || object.ends_with(".o)") {
            inputs.insert(object.to_owned());
        } else {
            return None;
        }
    }
    if inputs.len() != 1 {
        return None;
    }
    let object = inputs.into_iter().next()?;
    let name = Path::new(object.split_once('(').map_or(object.as_str(), |p| p.0))
        .file_name()?
        .to_str()?;
    let stem = if let Some(s) = name
        .strip_prefix("lib")
        .and_then(|s| s.strip_suffix(".rlib"))
    {
        s
    } else if let Some(s) = name.strip_suffix(".rcgu.o") {
        s.split_once('.').map_or(s, |p| p.0)
    } else {
        return Some((object, "unknown".into()));
    };
    let krate = stem
        .rsplit_once('-')
        .and_then(|(name, hash)| {
            (hash.len() == 16
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
            .then_some(name.to_owned())
        })
        .unwrap_or_else(|| "unknown".into());
    Some((object, krate))
}

pub(crate) fn read(directory: &Path, bytes: &[u8]) -> Option<String> {
    let path = directory.join(libc_abi_tools::content_sha256(bytes));
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= LIMIT as usize).then_some(text)
}

/// Preserve the real link's result. Relink only a successful, rejected artifact,
/// to a private disposable output while rustc's temporary inputs still exist.
pub(crate) fn capture(command: &Command) -> Option<()> {
    let directory = std::env::var_os(DIRECTORY)?;
    let baseline = std::env::var(BASELINE).ok()?.parse().ok()?;
    capture_in(command, Path::new(&directory), baseline)
}
pub(crate) fn capture_in(
    command: &Command,
    directory: &Path,
    baseline: crate::version::Version,
) -> Option<()> {
    let args: Vec<_> = command.get_args().collect();
    let outputs: Vec<_> = args
        .windows(2)
        .filter(|p| p[0] == "-o")
        .map(|p| p[1])
        .collect();
    if outputs.len() != 1 || args.iter().any(|s| s.to_string_lossy().starts_with('@')) {
        return None;
    }
    let bytes = crate::report::read_bytes(Path::new(outputs[0])).ok()?;
    let diagnostics = crate::symbols::assess(&bytes, Some(baseline), None);
    let symbols = diagnostics.rejected_symbols();
    if symbols.is_empty() {
        return None;
    }
    // Only the qualified GNU linker; LLD traces have different semantics.
    if !args.iter().any(|s| {
        s.to_str().is_some_and(|s| {
            s.starts_with("-fuse-ld=")
                && Path::new(&s[9..])
                    .file_name()
                    .is_some_and(|n| n == "ld.bfd")
        })
    }) {
        return None;
    }
    let scratch = Directory::new().ok()?;
    let mut relink = Command::new(command.get_program());
    for arg in args {
        if arg == outputs[0] {
            relink.arg(scratch.0.join("diagnostic-output"));
        } else {
            relink.arg(arg);
        }
    }
    for (key, value) in command.get_envs() {
        if let Some(value) = value {
            relink.env(key, value);
        } else {
            relink.env_remove(key);
        }
    }
    if let Some(cwd) = command.get_current_dir() {
        relink.current_dir(cwd);
    }
    for symbol in symbols {
        if symbol
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.$@".contains(&b))
        {
            relink
                .arg("-Xlinker")
                .arg(format!("--trace-symbol={symbol}"));
        }
    }
    let stdout = fs::File::create(scratch.0.join("stdout")).ok()?;
    let stderr = fs::File::create(scratch.0.join("stderr")).ok()?;
    let status = relink
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let mut trace = String::new();
    for name in ["stdout", "stderr"] {
        fs::File::open(scratch.0.join(name))
            .ok()?
            .take(LIMIT + 1)
            .read_to_string(&mut trace)
            .ok()?;
        if trace.len() > LIMIT as usize {
            return None;
        }
        trace.push('\n');
    }
    fs::write(
        Path::new(directory).join(libc_abi_tools::content_sha256(&bytes)),
        trace,
    )
    .ok()?;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conservative_reference_mapping() {
        let line = "/usr/bin/ld.bfd: /tmp/libnew_api-0123456789abcdef.rlib(new_api.code.rcgu.o): reference to memfd_create\n";
        assert_eq!(reference(line, "memfd_create").unwrap().1, "new_api");
        assert!(reference(
            &format!("{line}/usr/bin/ld.bfd: /tmp/other.o: reference to memfd_create\n"),
            "memfd_create"
        )
        .is_none());
        assert!(reference(
            "ld.lld: /tmp/x.o: reference to memfd_create",
            "memfd_create"
        )
        .is_none());
        assert!(reference(
            "/usr/bin/ld.bfd: /tmp/x.o: definition of memfd_create",
            "memfd_create"
        )
        .is_none());
        assert!(reference(
            "/usr/bin/ld.bfd: /tmp/space path.o: reference to memfd_create",
            "memfd_create"
        )
        .is_none());
        assert_eq!(
            reference(
                "ld.bfd: /tmp/not_cargo.o: reference to memfd_create",
                "memfd_create"
            )
            .unwrap()
            .1,
            "unknown"
        );
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn real_rust_dependency_reference_is_reported_in_text_and_json() {
        fn run(cmd: &mut Command) {
            let output = cmd.output().unwrap();
            assert!(
                output.status.success(),
                "{cmd:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let temp = Directory::new().unwrap();
        let root = &temp.0;
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"new_api_dep\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
        fs::write(root.join("src/lib.rs"), "#![no_std]\nextern \"C\" { fn memfd_create() -> i32; }\n#[no_mangle] pub extern \"C\" fn call_newer() -> i32 { unsafe { memfd_create() } }\n").unwrap();
        run(Command::new("cargo")
            .args(["build", "--offline", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTFLAGS")
            .env("CARGO_TARGET_DIR", root.join("target")));
        let archive = fs::read_dir(root.join("target/debug/deps"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|e| e == "rlib"))
            .unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e04");
        run(Command::new("clang")
            .args(["-shared", "-fPIC", "-nostdlib", "-Wl,-soname,libc.so.6"])
            .arg(format!(
                "-Wl,--version-script={}",
                fixtures.join("provider.map").display()
            ))
            .arg(fixtures.join("provider.c"))
            .arg("-o")
            .arg(root.join("provider.so")));
        fs::write(
            root.join("entry.c"),
            "extern int call_newer(void); int entry(void) { return call_newer(); }\n",
        )
        .unwrap();
        let output = root.join("artifact.so");
        let mut command = Command::new("clang");
        command
            .args([
                "-shared",
                "-fPIC",
                "-nostdlib",
                "-fuse-ld=/usr/bin/ld.bfd",
                "-Wl,--hash-style=both",
            ])
            .arg(root.join("entry.c"))
            .arg(&archive)
            .arg(root.join("provider.so"))
            .arg("-o")
            .arg(&output);
        run(&mut command);
        let bytes = fs::read(&output).unwrap();
        capture_in(&command, root, "2.17".parse().unwrap()).unwrap();
        assert_eq!(
            bytes,
            fs::read(&output).unwrap(),
            "diagnostic relink must preserve real output"
        );
        let trace = read(root, &bytes).unwrap();
        let mut diagnostics = crate::symbols::assess(&bytes, Some("2.17".parse().unwrap()), None);
        diagnostics.apply_trace(&trace);
        let json = diagnostics.json();
        assert!(
            json.contains("\"crate\":\"new_api_dep\""),
            "{trace}\n{json}"
        );
        assert!(json.contains(".rlib("), "{json}");
        assert!(json.contains("memfd_create"));
        assert!(diagnostics.text().contains("crate: new_api_dep"));
    }
}

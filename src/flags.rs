//! Resolve flags with Cargo itself, then keep the merged flags in Cargo's fingerprints.
use std::{
    env,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
pub(crate) const CAPTURE: &str = "CARGO_LIBC_FLAG_CAPTURE";
pub(crate) const QUERY: &str = "CARGO_LIBC_WRAPPER_QUERY";
pub(crate) const NEXT: &str = "CARGO_LIBC_NEXT_RUSTC_WRAPPER";
pub(crate) const WORKSPACE_GUARD: &str = "CARGO_LIBC_WORKSPACE_GUARD";
pub(crate) const NEXT_WORKSPACE: &str = "CARGO_LIBC_NEXT_RUSTC_WORKSPACE_WRAPPER";
const GUARD: &str = "CARGO_LIBC_REQUIRED_FLAGS";
const LIMIT: usize = 1024 * 1024;
static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
struct Probe(PathBuf);
impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn strings(args: &[OsString]) -> Result<Vec<String>, String> {
    args.iter()
        .map(|s| {
            s.to_str()
                .map(str::to_owned)
                .ok_or_else(|| "Rust flags must be UTF-8; remove the non-UTF-8 override".into())
        })
        .collect()
}
fn encode(args: &[String]) -> Result<String, String> {
    if args
        .iter()
        .any(|s| s.contains('\u{1f}') || s.contains('\0'))
    {
        return Err("Rust flags contain a reserved separator; remove that override".into());
    }
    Ok(args.join("\u{1f}"))
}
pub(crate) fn decode(s: &str) -> Vec<String> {
    if s.is_empty() {
        vec![]
    } else {
        s.split('\u{1f}').map(str::to_owned).collect()
    }
}

/// Internal Cargo compiler probe and saved-configuration guard. Never installs tools.
pub fn rustc(args: impl Iterator<Item = OsString>) -> Result<i32, String> {
    compiler(args, NEXT)
}
/// Workspace-only guard, selected by Cargo only for workspace members.
pub fn workspace_rustc(args: impl Iterator<Item = OsString>) -> Result<i32, String> {
    compiler(args, NEXT_WORKSPACE)
}
fn compiler(args: impl Iterator<Item = OsString>, next_key: &str) -> Result<i32, String> {
    let mut args: Vec<_> = args.collect();
    let workspace = next_key == NEXT
        && env::var_os(WORKSPACE_GUARD)
            .as_ref()
            .is_some_and(|guard| args.first() == Some(guard));
    if workspace {
        args.remove(0);
    }
    let (compiler, rest) = args
        .split_first()
        .ok_or("missing compiler in libc-rustc invocation")?;
    if let Some(record) = env::var_os(QUERY) {
        // Only our generated guards understand this private discovery protocol.
        // Cargo has applied [env] by this point, including previously saved chains.
        let saved = match env::var(next_key) {
            Ok(value) => value,
            Err(env::VarError::NotPresent) => String::new(),
            Err(_) => {
                return Err(format!(
                "{next_key} is not UTF-8; correct the saved wrapper path and regenerate settings"
            ))
            }
        };
        fs::write(record, saved).map_err(|e| e.to_string())?;
        return Ok(93);
    }
    let target = rest
        .iter()
        .any(|a| a == "--target" || a.to_string_lossy().starts_with("--target="));
    if let Some(path) = env::var_os(CAPTURE) {
        if target && rest.iter().any(|a| a == "--print=file-names") {
            let text = encode(&strings(rest)?)?;
            if text.len() > LIMIT {
                return Err("Cargo compiler probe exceeds 1 MiB".into());
            }
            fs::write(path, text).map_err(|e| format!("cannot record Cargo flags: {e}"))?;
            // Cargo first queries tuple flags to learn target cfg, then queries
            // again with matching cfg-table flags. Keep the last complete query.
        } else if target
            && rest
                .iter()
                .any(|a| a.to_string_lossy().starts_with("--emit"))
        {
            let text = encode(&strings(rest)?)?;
            if text.len() > LIMIT {
                return Err("Cargo compiler probe exceeds 1 MiB".into());
            }
            fs::write(Path::new(&path).with_extension("compile"), text)
                .map_err(|e| e.to_string())?;
            return Ok(93); // No probe crate is compiled.
        }
    } else if let Ok(required) = env::var(GUARD) {
        // Host probes, build scripts and proc macros have no --target. With no
        // explicit target, refuse managed flags on host compilation. Native build
        // dependencies without these flags must remain untouched.
        let compiling = rest
            .iter()
            .any(|a| a == "--emit" || a.to_string_lossy().starts_with("--emit="));
        if target {
            let actual = strings(rest)?;
            let required = decode(&required);
            if !contains_sequence(&actual, &required) {
                return Err("plain Cargo replaced cargo-libc's required target flags; unset RUSTFLAGS/CARGO_ENCODED_RUSTFLAGS and target rustflags overrides, then regenerate with `cargo libc env --format cargo` (or use `cargo libc build` to merge user flags)".into());
            }
            let mut user = remove_sequence(&actual, &required);
            if let Some(i) = user.iter().position(|a| a == "--target") {
                if user
                    .get(i + 1)
                    .is_some_and(|a| a == super::toolchain::TARGET)
                {
                    user.drain(i..i + 2);
                }
            }
            validate(
                &user,
                env::var_os("CARGO_LIBC_PROVIDER_DESCRIPTOR").is_some(),
            )?;
        } else if compiling && contains_sequence(&strings(rest)?, &decode(&required)) {
            return Err("saved cargo-libc configuration requires `cargo build --target x86_64-unknown-linux-gnu`".into());
        }
    } else {
        return Err("libc-rustc needs generated cargo-libc settings; regenerate with `cargo libc env --format cargo` or use `cargo libc build`".into());
    }
    // Discovery/flag probes bypass user wrappers. Normal saved builds retain
    // Cargo's global -> workspace -> rustc nesting, with each guard in its role.
    let next = if env::var_os(CAPTURE).is_none() {
        env::var_os(next_key).filter(|s| !s.is_empty())
    } else {
        None
    };
    let workspace_next = if workspace && env::var_os(CAPTURE).is_none() {
        env::var_os(NEXT_WORKSPACE).filter(|s| !s.is_empty())
    } else {
        None
    };
    let mut cmd = Command::new(
        next.as_ref()
            .or(workspace_next.as_ref())
            .unwrap_or(compiler),
    );
    if next.is_some() {
        if let Some(wrapper) = &workspace_next {
            cmd.arg(wrapper);
        }
    }
    if next.is_some() || workspace_next.is_some() {
        cmd.arg(compiler);
    }
    cmd.args(rest);
    let status = cmd.status().map_err(|e| {
        if let Some(wrapper) = next.as_ref().or(workspace_next.as_ref()) {
            let key = if next.is_some() { next_key } else { NEXT_WORKSPACE };
            format!("cannot run saved {key} wrapper {wrapper:?}: {e}; correct the original wrapper option and regenerate with `cargo libc env`")
        } else {
            format!("cannot run Rust compiler {compiler:?}: {e}")
        }
    })?;
    Ok(status.code().unwrap_or(1))
}
fn contains_sequence(args: &[String], required: &[String]) -> bool {
    !required.is_empty() && args.windows(required.len()).any(|w| w == required)
}
fn remove_sequence(args: &[String], required: &[String]) -> Vec<String> {
    let Some(i) = args.windows(required.len()).position(|w| w == required) else {
        return args.to_vec();
    };
    args[..i]
        .iter()
        .chain(&args[i + required.len()..])
        .cloned()
        .collect()
}

pub(crate) fn guard_variable(flags: &[String]) -> Result<(&'static str, String), String> {
    Ok((GUARD, encode(flags)?))
}

/// Cargo resolves environment, hierarchy, target and cfg tables. No TOML subset
/// is reimplemented here. The empty probe has no dependencies or build scripts.
#[doc(hidden)]
pub fn resolve(cargo: &OsString, wrapper: &Path) -> Result<Vec<String>, String> {
    resolve_for(cargo, wrapper, "check", &[])
}
/// Resolve with Cargo install's distinct discovery rules when applicable.
#[doc(hidden)]
pub fn resolve_for(
    cargo: &OsString,
    wrapper: &Path,
    subcommand: &str,
    args: &[OsString],
) -> Result<Vec<String>, String> {
    let mut install_path = None;
    if subcommand == "install" {
        for (i, arg) in args.iter().enumerate() {
            let text = arg.to_string_lossy();
            let path = if arg == "--path" {
                Some(
                    args.get(i + 1)
                        .ok_or("Cargo --path needs a directory")?
                        .clone(),
                )
            } else {
                text.strip_prefix("--path=").map(OsString::from)
            };
            if let Some(path) = path {
                if install_path.is_some() {
                    return Err("duplicate Cargo --path; select one installation source".into());
                }
                install_path =
                    Some(fs::canonicalize(&path).map_err(|e| {
                        format!("cannot read Cargo installation source {path:?}: {e}")
                    })?);
            }
        }
    }
    let dir = env::temp_dir().join(format!(
        "cargo-libc-flags-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).map_err(|e| format!("cannot create Cargo flag probe: {e}"))?;
    let probe = Probe(dir);
    fs::create_dir(probe.0.join("src")).map_err(|e| e.to_string())?;
    fs::write(
        probe.0.join("Cargo.toml"),
        "[package]\nname='cargo-libc-flag-probe'\nversion='0.0.0'\nedition='2021'\n[workspace]\n",
    )
    .map_err(|e| e.to_string())?;
    fs::write(probe.0.join("src/lib.rs"), "").map_err(|e| e.to_string())?;
    let original_cwd = env::current_dir().map_err(|e| e.to_string())?;
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|p| PathBuf::from(p).join(".cargo"))
        })
        .map(|p| {
            if p.is_absolute() {
                p
            } else {
                original_cwd.join(p)
            }
        });
    let discovery = if subcommand == "install" {
        if let Some(path) = install_path {
            Some(path)
        } else {
            // Registry/git installs ignore project configuration. A fresh empty
            // directory gives check the same home-only discovery, unless a
            // machine-wide ancestor config would contaminate that probe.
            for dir in probe.0.ancestors().skip(1) {
                for file in ["config", "config.toml"] {
                    let path = dir.join(".cargo").join(file);
                    if path.exists()
                        && !home.as_ref().is_some_and(|home| {
                            fs::canonicalize(home.join(file)).ok() == fs::canonicalize(&path).ok()
                        })
                    {
                        return Err(format!("cannot isolate Cargo install flags: {} is above the temporary probe; use `cargo libc install -- --path DIR` to select an explicit local configuration", path.display()));
                    }
                }
            }
            Some(probe.0.clone())
        }
    } else {
        None
    };
    let run = |empty: bool| -> Result<Vec<String>, String> {
        let record = probe.0.join(if empty { "empty" } else { "user" });
        let program = Path::new(cargo);
        let program = if program.is_relative() && program.components().count() > 1 {
            original_cwd.join(program).into_os_string()
        } else {
            cargo.clone()
        };
        let mut cmd = Command::new(program);
        if let Some(home) = &home {
            cmd.env("CARGO_HOME", home);
        }
        for key in ["RUSTC", "CARGO_BUILD_RUSTC"] {
            if let Some(value) = env::var_os(key) {
                let path = Path::new(&value);
                if path.is_relative() && path.components().count() > 1 {
                    cmd.env(key, original_cwd.join(path));
                }
            }
        }
        if let Some(cwd) = &discovery {
            cmd.current_dir(cwd);
        }
        cmd.args(["check", "--offline", "--manifest-path"])
            .arg(probe.0.join("Cargo.toml"))
            .args(["--target", super::toolchain::TARGET, "--target-dir"])
            .arg(
                probe
                    .0
                    .join(if empty { "target-empty" } else { "target-user" }),
            )
            .env("RUSTC_WRAPPER", wrapper)
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env(CAPTURE, &record)
            .env_remove(GUARD);
        if empty {
            cmd.env("CARGO_ENCODED_RUSTFLAGS", "");
        }
        let output = cmd
            .output()
            .map_err(|e| format!("cannot resolve flags with Cargo: {e}"))?;
        let file = fs::File::open(&record).map_err(|_| {
            format!(
                "Cargo could not resolve target flags (no compilation was attempted):\n{}",
                String::from_utf8_lossy(&output.stderr)
            )
        })?;
        let mut text = String::new();
        file.take((LIMIT + 1) as u64)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() > LIMIT {
            return Err("Cargo flag record exceeds 1 MiB".into());
        }
        if let Some(file) = empty
            .then(|| fs::File::open(record.with_extension("compile")).ok())
            .flatten()
        {
            let mut compiling = String::new();
            file.take((LIMIT + 1) as u64)
                .read_to_string(&mut compiling)
                .map_err(|e| e.to_string())?;
            if compiling.len() > LIMIT {
                return Err("Cargo compiler record exceeds 1 MiB".into());
            }
            let args = decode(&compiling);
            for (i, arg) in args.iter().enumerate() {
                if arg.starts_with("-Clinker=")
                    || (arg == "-C" && args.get(i + 1).is_some_and(|s| s.starts_with("linker=")))
                {
                    let value = if arg == "-C" { &args[i + 1] } else { arg };
                    return Err(format!("Cargo linker setting {value:?} conflicts with cargo-libc's managed target linker; remove CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER or target.x86_64-unknown-linux-gnu.linker from Cargo config, and select Clang with `cargo libc --cc PATH` instead"));
                }
            }
        }
        Ok(decode(&text))
    };
    extract(&run(true)?, &run(false)?)
}
pub(crate) fn extract(template: &[String], actual: &[String]) -> Result<Vec<String>, String> {
    let i = template
        .iter()
        .position(|s| s == "--print=file-names")
        .map(|i| i + 1)
        .ok_or("unrecognized Cargo flag probe; use a supported Cargo version")?;
    if template.get(i).is_none_or(|s| s != "--target") {
        return Err("Cargo replaced the empty flag probe; remove forced CARGO_ENCODED_RUSTFLAGS from [env] in Cargo configuration before using managed builds".into());
    }
    if actual.len() < template.len()
        || actual[..i] != template[..i]
        || actual[actual.len() - (template.len() - i)..] != template[i..]
    {
        return Err("Cargo's compiler probe layout changed; flags cannot be merged safely. Use a supported Cargo version and report this diagnostic".into());
    }
    Ok(actual[i..actual.len() - (template.len() - i)].to_vec())
}

pub(crate) fn validate(flags: &[String], non_pie: bool) -> Result<(), String> {
    let conflict = |flag: &str, why: &str| {
        Err(format!("Rust flag {flag:?} conflicts with cargo-libc: {why}; remove this flag and select the target/provider/tools through `cargo libc` options instead"))
    };
    let mut i = 0;
    while i < flags.len() {
        let flag = &flags[i];
        let mut option = flag.as_str();
        if matches!(option, "-C" | "--codegen" | "--cfg" | "-Z") {
            i += 1;
            option = flags.get(i).ok_or_else(|| {
                format!("Rust flag {flag:?} needs a value; supply it or remove the flag")
            })?;
        } else if let Some(s) = option
            .strip_prefix("-C")
            .or_else(|| option.strip_prefix("--codegen="))
            .or_else(|| option.strip_prefix("--cfg="))
        {
            option = s;
        }
        if flag == "--target"
            || flag.starts_with("--target=")
            || flag == "--sysroot"
            || flag.starts_with("--sysroot=")
        {
            return conflict(
                flag,
                "the Rust target and standard-library sysroot are controlled",
            );
        }
        if flag == "--cfg" || flag.starts_with("--cfg=") {
            if option
                .split('=')
                .next()
                .is_some_and(|name| name.trim() == "cargo_libc_profile")
            {
                return conflict(option, "the target/native-C profile identity is reserved");
            }
            i += 1;
            continue;
        }
        if flag == "-l" {
            if flags.get(i + 1).is_some_and(|s| {
                s.starts_with("static=") && glibc_library(s.trim_start_matches("static="))
            }) {
                return conflict(
                    flag,
                    "static glibc is unsupported; keep the selected dynamic libc",
                );
            }
        } else if flag.strip_prefix("-lstatic=").is_some_and(glibc_library) {
            return conflict(
                flag,
                "static glibc is unsupported; keep the selected dynamic libc",
            );
        }
        if option.starts_with("linker=")
            || option.starts_with("linker-flavor=")
            || option.starts_with("linker-features=")
        {
            return conflict(
                option,
                "the qualified Clang/GNU ld driver must remain selected",
            );
        }
        if let Some(cpu) = option.strip_prefix("target-cpu=") {
            if cpu != "x86-64" {
                return conflict(option, "the fixed CPU baseline is x86-64");
            }
        }
        if let Some(features) = option.strip_prefix("target-feature=") {
            if features.split(',').any(|f| {
                f == "+crt-static"
                    || (f.starts_with('+')
                        && !matches!(
                            f,
                            "+sse"
                                | "+sse2"
                                | "+fxsr"
                                | "+x87"
                                | "+mmx"
                                | "+cmov"
                                | "+cx8"
                                | "+64bit"
                        ))
                    || matches!(f, "-sse" | "-sse2" | "-fxsr")
            }) {
                return conflict(
                    option,
                    "static glibc and features outside the fixed x86-64 baseline are unsupported",
                );
            }
        }
        if non_pie
            && (option.starts_with("relocation-model=") && option != "relocation-model=static")
        {
            return conflict(option, "this provider uses non-PIE startup objects");
        }
        if option.starts_with("link-self-contained=") && option != "link-self-contained=no" {
            return conflict(
                option,
                "startup and runtime inputs must come from the selected provider",
            );
        }
        if let Some(link) = option
            .strip_prefix("link-arg=")
            .or_else(|| option.strip_prefix("link-args="))
        {
            for arg in link.split(|c: char| c.is_whitespace() || c == ',') {
                if [
                    "--sysroot",
                    "--dynamic-linker",
                    "--gcc-install-dir",
                    "--gcc-toolchain",
                ]
                .iter()
                .any(|key| {
                    arg == *key
                        || arg
                            .strip_prefix(key)
                            .is_some_and(|tail| tail.starts_with('='))
                }) || arg.starts_with("-fuse-ld")
                    || arg.starts_with("--ld-path")
                    || arg.starts_with("-o")
                    || arg.starts_with("--output")
                    || static_glibc(arg)
                    || arg.starts_with('@')
                    || arg.starts_with("-I")
                    || arg.starts_with("-T")
                    || matches!(
                        arg,
                        "-static"
                            | "--static"
                            | "-static-pie"
                            | "-nostdlib"
                            | "-nodefaultlibs"
                            | "-nostartfiles"
                            | "--no-dynamic-linker"
                            | "-Bstatic"
                    )
                    || (arg.starts_with("-B")
                        && !matches!(arg, "-Bdynamic" | "-Bsymbolic" | "-Bsymbolic-functions"))
                    || arg.starts_with("--entry")
                    || arg.starts_with("--script")
                    || arg.starts_with("--oformat")
                    || matches!(
                        arg,
                        "-I" | "-e"
                            | "-T"
                            | "-shared"
                            | "--shared"
                            | "-r"
                            | "--relocatable"
                            | "-static-libgcc"
                    )
                    || (non_pie && matches!(arg, "-pie" | "--pie" | "-fPIE" | "-fpie"))
                {
                    return conflict(
                        option,
                        "the loader, startup objects, output path, sysroot and dynamic-link policy are managed",
                    );
                }
            }
        }
        i += 1;
    }
    Ok(())
}

fn glibc_library(name: &str) -> bool {
    matches!(
        name,
        "c" | "m" | "pthread" | "dl" | "rt" | "resolv" | "util" | "nsl" | "anl"
    )
}
fn static_glibc(arg: &str) -> bool {
    Path::new(arg.trim_start_matches("-l:"))
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("lib"))
        .and_then(|s| s.strip_suffix(".a"))
        .is_some_and(glibc_library)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn conflicts_name_the_flag_reason_and_remedy() {
        for flag in [
            "-Clinker=cc",
            "--codegen=linker-flavor=ld",
            "-Clinker-features=+lld",
            "--target=aarch64-unknown-linux-gnu",
            "--sysroot=/tmp",
            "-Ctarget-cpu=native",
            "-Ctarget-cpu=x86-64-v2",
            "-Ctarget-feature=+avx",
            "-Ctarget-feature=+crt-static",
            "-Ctarget-feature=-sse2",
            "-Clink-self-contained=yes",
            "-Clink-arg=-static",
            "-Clink-args=-Wl,--dynamic-linker,/tmp/ld.so",
            "-Clink-arg=-Wl,-I,/tmp/ld.so",
            "-Clink-arg=--sysroot=/tmp",
            "-Clink-arg=--gcc-install-dir=/tmp",
            "-Clink-arg=-fuse-ld=lld",
            "-Clink-arg=-nostartfiles",
            "-Clink-arg=-B/tmp",
            "-Clink-arg=-Wl,-T,script.ld",
            "-Clink-arg=@link.rsp",
            "-Clink-arg=-Wl,-I/custom/loader",
            "-Clink-arg=-Tscript.ld",
            "-Clink-arg=--ld-path=/other/ld",
            "-Clink-arg=/sdk/lib/libc.a",
            "-Clink-arg=-l:libpthread.a",
            "-lstatic=c",
            "-Clink-arg=-oelsewhere",
            "--cfg=cargo_libc_profile=\"fake\"",
            "-Crelocation-model=pic",
            "-Clink-arg=-pie",
        ] {
            let error = validate(&args(&[flag]), true).expect_err(flag);
            assert!(error.contains("conflicts"), "{error}");
            assert!(error.contains("remove this flag"), "{error}");
            assert!(
                error.contains(&format!(
                    "{:?}",
                    flag.trim_start_matches("-C")
                        .trim_start_matches("--cfg=")
                        .trim_start_matches("--codegen=")
                )),
                "{error}"
            );
        }
        for pair in [
            ["-C", "linker=cc"],
            ["--codegen", "target-cpu=native"],
            ["--cfg", "cargo_libc_profile=\"x\""],
        ] {
            assert!(validate(&args(&pair), true).is_err());
        }
        assert!(validate(&args(&["--sysroot", "/tmp"]), false).is_err());
    }
    #[test]
    fn permitted_flags_keep_order_and_lower_baseline() {
        let permitted = args(&[
            "--cfg",
            "user_cfg",
            "--cfg=linker=\"cc\"",
            "--cfg=cargo_libc_profile_extra",
            "-C",
            "opt-level=2",
            "-Ctarget-cpu=x86-64",
            "-Ctarget-feature=-avx,+sse2,+mmx,-crt-static",
            "-Clink-arg=-Wl,--as-needed",
            "-Clink-arg=-Wl,-rpath,/app/lib",
            "-Clink-arg=-Wl,-rpath,/app/sysroot",
            "-Crelocation-model=static",
            "-Lnative=/app/lib",
        ]);
        assert!(validate(&permitted, true).is_ok());
        assert!(validate(&args(&["-Crelocation-model=pic", "-Clink-arg=-pie"]), false).is_ok());
        assert!(validate(&args(&["-C"]), false).is_err());
        assert!(encode(&args(&["one\u{1f}two"])).is_err());
        assert_eq!(decode(&encode(&permitted).unwrap()), permitted);
    }
    #[test]
    fn probe_extracts_only_one_insertion_and_refuses_layout_changes() {
        let empty = args(&[
            "-",
            "--crate-name",
            "___",
            "--print=file-names",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--print=cfg",
        ]);
        let mut actual = empty.clone();
        actual.splice(4..4, args(&["--cfg", "first", "--cfg", "second"]));
        assert_eq!(
            extract(&empty, &actual).unwrap(),
            args(&["--cfg", "first", "--cfg", "second"])
        );
        assert_eq!(extract(&empty, &empty).unwrap(), Vec::<String>::new());
        assert!(extract(&[], &[]).is_err());
        actual.push("unexpected".into());
        assert!(extract(&empty, &actual).is_err());
        assert!(extract(&actual, &actual).unwrap_err().contains("forced"));
    }
}

//! Acquisition guidance at failed probes; never performs installation.
use std::{env, fs, io, path::Path, process::Command};

pub(crate) fn missing(error: &io::Error, role: &str) -> String {
    if error.kind() != io::ErrorKind::NotFound {
        return String::new();
    }
    let next = match role {
        "Clang driver" => "Clang is required for target C compilation and linking. Next: `clang --version`; select its installed absolute path with `--cc /path/to/clang`.",
        "linker" => "A target linker is required (default: GNU binutils ld.bfd). Next: `ld.bfd --version`; select its installed absolute path with `--ld /path/to/ld.bfd`.",
        "host compiler" => "The host C/C++ compiler or its wrapper is missing. Next: `cc --version` (C) or `c++ --version` (C++); set CARGO_LIBC_HOST_CC or CARGO_LIBC_HOST_CXX to the installed compiler command.",
        "Rust compiler" => "The selected Rust compiler is missing. Next: `rustup show active-toolchain`; check RUSTC and the selected toolchain.",
        _ => return String::new(),
    };
    format!("\n{next} If it is not installed, choose your system's package/toolchain acquisition policy; cargo-libc does not install tools.")
}

pub(crate) fn launch(error: io::Error, command: &Command, role: &str) -> String {
    format!(
        "cannot run {:?}: {error}{}",
        command.get_program(),
        missing(&error, role)
    )
}

/// Probe the compiler Cargo will select, in the caller's current directory.
/// Do not parse Cargo/rustc error text or infer a target from the host triple.
pub(crate) fn rust_target() -> Result<(), String> {
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = Command::new(&rustc);
    cmd.args([
        "--print",
        "target-libdir",
        "--target",
        crate::toolchain::TARGET,
    ]);
    let output = cmd.output().map_err(|e| launch(e, &cmd, "Rust compiler"))?;
    if !output.status.success() {
        return Err(format!(
            "selected Rust compiler {:?} could not probe the target standard library: {}",
            rustc,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let directory = String::from_utf8(output.stdout)
        .map_err(|_| "Rust target library directory is not UTF-8")?;
    let directory = Path::new(directory.trim());
    let has_std = match fs::read_dir(directory) {
        Ok(entries) => entries.filter_map(Result::ok).any(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with("libstd-") && name.ends_with(".rlib")
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => {
            return Err(format!(
                "cannot inspect Rust target libraries {}: {e}",
                directory.display()
            ))
        }
    };
    if has_std {
        return Ok(());
    }
    // A standard rustup sysroot is .../<toolchain>/lib/rustlib/<target>/lib.
    // Only recommend a toolchain-specific install when that sysroot is actually
    // managed by rustup; custom RUSTC installations need their own policy.
    let rustup_home = env::var_os("RUSTUP_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| Path::new(&h).join(".rustup")));
    let toolchain = directory.ancestors().nth(4).and_then(|root| {
        let managed = rustup_home.as_ref()?.join("toolchains");
        (root.parent()? == managed)
            .then(|| root.file_name()?.to_str().map(str::to_owned))
            .flatten()
    });
    let next = match toolchain {
        Some(name) if name.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) => format!("Next: `rustup target add --toolchain {name} {}`.", crate::toolchain::TARGET),
        _ => format!("This compiler is not identified as rustup-managed. Next: `rustup show active-toolchain`; if you choose that rustup compiler, run `rustup target add {}` and unset RUSTC. Otherwise supply this target's standard library using your selected compiler's acquisition policy.", crate::toolchain::TARGET),
    };
    Err(format!("Rust standard-library target {} is missing for {:?} ({}). {next} No installation was attempted.", crate::toolchain::TARGET, rustc, directory.display()))
}

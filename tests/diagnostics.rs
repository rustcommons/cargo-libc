//! Failure-path tests run real CLI entry points with isolated tool probes.
#![cfg(all(unix, target_arch = "x86_64", target_os = "linux"))]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "cargo-libc-e13-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
    fn doctor(&self) -> Command {
        let lib = self.0.join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("libstd-fixture.rlib"), "").unwrap();
        let rustc = self.script("rustc", "printf '%s\\n' \"$FIXTURE_LIBDIR\"");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_cargo-libc"));
        cmd.arg("doctor")
            .env("RUSTC", rustc)
            .env("FIXTURE_LIBDIR", lib);
        cmd
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn error(output: Output, expected: &[&str]) {
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stderr).unwrap();
    for part in expected {
        assert!(text.contains(part), "missing {part}: {text}");
    }
}
#[test]
fn missing_selected_target_has_exact_toolchain_command_and_never_installs() {
    let f = Fixture::new();
    let target = f.0.join(
        "toolchains/1.90.0-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/lib",
    );
    let mut cmd = f.doctor();
    cmd.env("RUSTUP_HOME", &f.0)
        .env("FIXTURE_LIBDIR", &target)
        .args(["--provider", "missing", "--glibc", "2.17"]);
    error(cmd.output().unwrap(), &["Rust standard-library target", "rustup target add --toolchain 1.90.0-x86_64-unknown-linux-gnu x86_64-unknown-linux-gnu", "No installation was attempted"]);
    assert!(!target.exists());
}
#[test]
fn custom_compiler_does_not_recommend_install_for_an_unrelated_toolchain() {
    let f = Fixture::new();
    let mut cmd = f.doctor();
    cmd.env("FIXTURE_LIBDIR", f.0.join("custom/lib")).args([
        "--provider",
        "missing",
        "--glibc",
        "2.17",
    ]);
    error(
        cmd.output().unwrap(),
        &["not identified as rustup-managed", "unset RUSTC"],
    );
}
#[test]
fn missing_compiler_and_failed_probe_remain_distinct() {
    let f = Fixture::new();
    let mut cmd = f.doctor();
    cmd.env("RUSTC", f.0.join("missing"))
        .args(["--provider", "missing", "--glibc", "2.17"]);
    error(
        cmd.output().unwrap(),
        &[
            "selected Rust compiler is missing",
            "rustup show active-toolchain",
        ],
    );
    let mut cmd = f.doctor();
    cmd.env(
        "RUSTC",
        f.script("failed-rustc", "echo probe-failed >&2; exit 8"),
    )
    .args(["--provider", "missing", "--glibc", "2.17"]);
    error(cmd.output().unwrap(), &["could not probe", "probe-failed"]);
}
#[test]
fn missing_provider_names_selected_release_and_explicit_preparation() {
    let f = Fixture::new();
    error(
        f.doctor()
            .args(["--provider", "/missing-e13/provider.txt", "--glibc", "2.28"])
            .output()
            .unwrap(),
        &[
            "cannot read provider",
            "cargo libc provider path --glibc 2.28",
            "cargo libc provider prepare --glibc 2.28 --mode source",
        ],
    );
}
#[test]
fn missing_clang_and_linker_explain_selection_without_running_them() {
    let f = Fixture::new();
    let gcc = f.0.join("gcc");
    fs::create_dir(&gcc).unwrap();
    for (cc, ld, message, next) in [
        (
            "missing",
            "/bin/true",
            "Clang is required",
            "clang --version",
        ),
        (
            "/bin/true",
            "missing",
            "GNU binutils ld.bfd",
            "ld.bfd --version",
        ),
    ] {
        error(
            f.doctor()
                .args([
                    "--sysroot",
                    f.0.to_str().unwrap(),
                    "--gcc-runtime",
                    gcc.to_str().unwrap(),
                    "--cc",
                    cc,
                    "--ld",
                    ld,
                    "--glibc",
                    "2.17",
                ])
                .output()
                .unwrap(),
            &[message, next],
        );
    }
}
#[test]
fn host_wrappers_explain_missing_compiler_and_preserve_compiler_status() {
    for (bin, key) in [
        (env!("CARGO_BIN_EXE_libc-cc"), "CARGO_LIBC_HOST_CC"),
        (env!("CARGO_BIN_EXE_libc-cxx"), "CARGO_LIBC_HOST_CXX"),
    ] {
        error(
            Command::new(bin)
                .env_remove("CARGO_CFG_CARGO_LIBC_PROFILE")
                .env(key, "/missing-e13/compiler")
                .output()
                .unwrap(),
            &[
                "host C/C++ compiler or its wrapper is missing",
                "cc --version",
                key,
            ],
        );
        let output = Command::new(bin)
            .env_remove("CARGO_CFG_CARGO_LIBC_PROFILE")
            .env(key, "/bin/sh")
            .args(["-c", "exit 7"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(7));
        assert!(output.stderr.is_empty());
    }
}
#[test]
fn automatic_provider_failure_keeps_producer_evidence_and_binutils_guidance() {
    let f = Fixture::new();
    error(
        Command::new(env!("CARGO_BIN_EXE_cargo-libc"))
            .args(["doctor", "--target", "x86_64-unknown-linux-gnu.2.17"])
            .env(
                "RUSTC",
                f.script("rustc", "printf '%s\\n' \"$FIXTURE_LIBDIR\""),
            )
            .env("FIXTURE_LIBDIR", {
                let p = f.0.join("lib");
                fs::create_dir(&p).unwrap();
                fs::write(p.join("libstd-f.rlib"), "").unwrap();
                p
            })
            .env("CARGO_LIBC_PROVIDER_DIR", f.0.join("providers"))
            .env("CARGO_LIBC_PROVIDER_GCC", "/missing-e13/gcc")
            .output()
            .unwrap(),
        &[
            "cannot prepare",
            "gcc",
            "gcc --version",
            "ar --version",
            "as --version",
            "readelf --version",
            "ld.bfd --version",
            "No alternate mode",
        ],
    );
}

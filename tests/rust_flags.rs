//! Cargo resolves real environment/config sources; child processes isolate env/cwd.
use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = env::temp_dir().join(format!(
            "cargo-libc-f13-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("home")).unwrap();
        fs::create_dir_all(root.join("project/child/.cargo")).unwrap();
        fs::create_dir_all(root.join("project/.cargo")).unwrap();
        Self(root)
    }
    fn config(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    fn check(&self, vars: &[(&str, &str)], expected: &str) {
        let mut cmd = Command::new(env::current_exe().unwrap());
        cmd.args(["--exact", "probe_child", "--nocapture"])
            .current_dir(self.0.join("project/child"))
            .env("CARGO_HOME", self.0.join("home"))
            .env("F13_EXPECTED", expected);
        for key in [
            "RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
            "CARGO_LIBC_REQUIRED_FLAGS",
            "CARGO_LIBC_FLAG_CAPTURE",
            "RUSTC_WRAPPER",
            "RUSTC_WORKSPACE_WRAPPER",
        ] {
            cmd.env_remove(key);
        }
        for (k, v) in vars {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn probe_child() {
    let Ok(expected) = env::var("F13_EXPECTED") else {
        return;
    };
    let mode = env::var("F13_COMMAND").unwrap_or_else(|_| "check".into());
    let args = env::var_os("F13_INSTALL_PATH")
        .map(|p| vec!["--path".into(), p])
        .unwrap_or_default();
    let flags = cargo_libc::flags::resolve_for(
        &env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
        std::path::Path::new(env!("CARGO_BIN_EXE_libc-rustc")),
        &mode,
        &args,
    );
    if let Some(error) = expected.strip_prefix("ERROR:") {
        assert!(flags.unwrap_err().contains(error));
    } else {
        assert_eq!(flags.unwrap().join("\u{1f}"), expected);
    }
}
#[test]
fn cargo_sources_and_precedence() {
    let f = Fixture::new();
    f.config("home/config.toml", "[build]\nrustflags=['--cfg','home']\n");
    f.config(
        "project/.cargo/config.toml",
        "[build]\nrustflags=['--cfg','ancestor']\n",
    );
    f.config(
        "project/child/.cargo/config.toml",
        "[build]\nrustflags=['--cfg','local']\n",
    );
    f.check(
        &[],
        "--cfg\u{1f}home\u{1f}--cfg\u{1f}ancestor\u{1f}--cfg\u{1f}local",
    );
    f.check(&[("F13_COMMAND", "install")], "--cfg\u{1f}home");
    f.check(
        &[("F13_COMMAND", "install"), ("F13_INSTALL_PATH", "..")],
        "--cfg\u{1f}home\u{1f}--cfg\u{1f}ancestor",
    );
    // Cargo appends an array-valued config environment variable to config arrays.
    f.check(
        &[("CARGO_BUILD_RUSTFLAGS", "--cfg build_env")],
        "--cfg\u{1f}home\u{1f}--cfg\u{1f}ancestor\u{1f}--cfg\u{1f}local\u{1f}--cfg\u{1f}build_env",
    );
    f.config("project/child/.cargo/config.toml", "[build]\nrustflags=['--cfg','ignored']\n[target.x86_64-unknown-linux-gnu]\nrustflags=['--cfg','triple']\n[target.'cfg(target_os = \"linux\")']\nrustflags=['--cfg','cfg_table']\n");
    f.check(&[], "--cfg\u{1f}triple\u{1f}--cfg\u{1f}cfg_table");
    f.check(
        &[(
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
            "--cfg target_env",
        )],
        "--cfg\u{1f}triple\u{1f}--cfg\u{1f}target_env\u{1f}--cfg\u{1f}cfg_table",
    );
    f.check(
        &[("RUSTFLAGS", "--cfg global -C opt-level=1")],
        "--cfg\u{1f}global\u{1f}-C\u{1f}opt-level=1",
    );
    f.check(
        &[
            ("RUSTFLAGS", "ignored"),
            ("CARGO_ENCODED_RUSTFLAGS", "--cfg\u{1f}encoded with spaces"),
        ],
        "--cfg\u{1f}encoded with spaces",
    );
    f.check(&[("CARGO_ENCODED_RUSTFLAGS", "")], "");
    f.config("home/config.toml", "");
    f.config("project/.cargo/config.toml", "");
    f.config(
        "project/child/.cargo/config",
        "[build]\nrustflags='--cfg legacy'\n",
    );
    f.check(&[], "--cfg\u{1f}legacy");
    f.check(
        &[("CARGO_BUILD_RUSTFLAGS", "--cfg string_env")],
        "--cfg\u{1f}legacy\u{1f}--cfg\u{1f}string_env",
    );
}
#[test]
fn cargo_env_table_is_not_a_rustflags_configuration_source() {
    let f = Fixture::new();
    f.config(
        "project/child/.cargo/config.toml",
        "[env]\nCARGO_ENCODED_RUSTFLAGS={value='--cfg',force=true}\n",
    );
    f.check(&[], "");
}

#[test]
fn configured_target_linker_is_actionably_refused() {
    let f = Fixture::new();
    f.config(
        "project/child/.cargo/config.toml",
        "[target.x86_64-unknown-linux-gnu]\nlinker='cc'\n",
    );
    f.check(
        &[],
        "ERROR:remove CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER",
    );
    f.config("project/child/.cargo/config.toml", "");
    f.check(
        &[("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", "cc")],
        "ERROR:remove CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER",
    );
}

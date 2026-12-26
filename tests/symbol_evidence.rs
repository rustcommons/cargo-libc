//! Real linker-generated inputs; none is executed or loaded.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new(symbol: &str, optional: bool) -> Self {
        let root = std::env::temp_dir().join(format!(
            "cargo-libc-e04-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e04");
        let mut provider = Command::new("cc");
        provider
            .args([
                "-shared",
                "-fPIC",
                "-nostdlib",
                "-Wl,--hash-style=both",
                "-Wl,-soname,libc.so.6",
            ])
            .arg(format!(
                "-Wl,--version-script={}",
                input.join("provider.map").display()
            ))
            .arg(input.join("provider.c"))
            .arg("-o")
            .arg(root.join("provider.so"));
        compile(&mut provider);
        let mut importer = Command::new("cc");
        importer
            .args([
                "-shared",
                "-fPIC",
                "-nostdlib",
                "-Wl,--hash-style=both",
                "-Wl,--no-as-needed",
                "-Wl,-z,defs",
            ])
            .arg(format!("-DIMPORT_SYMBOL={symbol}"));
        if optional {
            importer.arg("-DOPTIONAL");
        }
        importer
            .arg(input.join("import.c"))
            .arg(root.join("provider.so"))
            .arg("-o")
            .arg(root.join("artifact.so"));
        compile(&mut importer);
        Self(root)
    }
    fn inspect(&self, baseline: Option<&str>, json: bool) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_cargo-libc"));
        cmd.arg("inspect").arg(self.0.join("artifact.so"));
        if let Some(baseline) = baseline {
            cmd.args(["--max-glibc", baseline]);
        }
        if json {
            cmd.arg("--json");
        }
        cmd.output().unwrap()
    }
    fn edit(&self, f: impl FnOnce(&mut [u8])) {
        let path = self.0.join("artifact.so");
        let mut bytes = fs::read(&path).unwrap();
        f(&mut bytes);
        fs::write(path, bytes).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn compile(cmd: &mut Command) {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn report(out: Output, code: i32, snippets: &[&str]) -> String {
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    for snippet in snippets {
        assert!(text.contains(snippet), "missing {snippet}: {text}");
    }
    text
}
#[test]
fn newer_symbol_reports_interface_library_evidence_and_unknown_origin() {
    let f = Fixture::new("memfd_create", false);
    report(
        f.inspect(Some("2.17"), true),
        2,
        &[
            "\"symbol\":\"memfd_create\"",
            "\"version\":\"GLIBC_2.27\"",
            "\"library\":\"libc.so.6\"",
            "version_above_baseline",
            "\"object\":\"unknown\"",
            "\"crate\":\"unknown\"",
            "snapshot_tsv_sha256",
            "libc-abi-tools bundled glibc-abilists",
            "\"baseline\":\"2.17\"",
            "\"direct_glibc_requirement_check\":\"fail\"",
            "\"enumeration_complete\":true",
        ],
    );
    report(
        f.inspect(Some("2.17"), false),
        2,
        &[
            "memfd_create",
            "GLIBC_2.27",
            "libc.so.6",
            "Provider evidence:",
            "originating object: unknown; crate: unknown",
            "Alternative:",
        ],
    );
    report(
        f.inspect(Some("2.28"), true),
        0,
        &[
            "\"glibc_symbol_check\":{\"schema_version\":1,\"status\":\"pass\"",
            "\"compared_imports\":1",
            "\"diagnostics\":[]",
        ],
    );
}
#[test]
fn absent_symbol_fails_even_when_its_version_node_is_old_enough() {
    let f = Fixture::new("cargo_libc_absent_fixture", false);
    report(
        f.inspect(Some("2.17"), true),
        2,
        &[
            "\"direct_glibc_requirement_check\":\"pass\"",
            "\"status\":\"fail\"",
            "cargo_libc_absent_fixture",
            "GLIBC_2.2.5",
            "symbol_version_absent_from_baseline",
        ],
    );
    report(
        f.inspect(Some("2.17"), false),
        2,
        &[
            "missing:",
            "cargo_libc_absent_fixture",
            "libc.so.6",
            "ABI list:",
        ],
    );
}
#[test]
fn optional_symbol_absence_is_not_a_mandatory_failure() {
    let f = Fixture::new("cargo_libc_absent_fixture", true);
    report(
        f.inspect(Some("2.17"), true),
        0,
        &[
            "\"required\":false",
            "\"status\":\"optional_absent\"",
            "\"version_need_weak\":false",
        ],
    );
}
#[test]
fn known_old_symbol_and_unrequested_baseline_preserve_success() {
    let f = Fixture::new("getpid", false);
    report(
        f.inspect(Some("2.17"), true),
        0,
        &["\"status\":\"pass\"", "\"diagnostics\":[]"],
    );
    report(
        f.inspect(None, true),
        0,
        &[
            "\"direct_glibc_requirement_check\":\"not_requested\"",
            "\"glibc_symbol_check\":{\"schema_version\":1,\"status\":\"not_requested\"",
        ],
    );
}
#[test]
fn stripped_section_headers_do_not_hide_symbol_requirements() {
    let f = Fixture::new("memfd_create", false);
    f.edit(|b| {
        b[40..48].fill(0);
        b[60..64].fill(0);
    });
    report(
        f.inspect(Some("2.17"), true),
        2,
        &[
            "memfd_create",
            "version_above_baseline",
            "\"enumeration_complete\":true",
        ],
    );
}
#[test]
fn unavailable_inventory_is_unknown_without_fabricating_symbol_absence() {
    let f = Fixture::new("memfd_create", false);
    f.edit(|b| {
        let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
        let phnum = u16::from_le_bytes(b[56..58].try_into().unwrap()) as usize;
        for i in 0..phnum {
            let ph = phoff + i * 56;
            if u32::from_le_bytes(b[ph..ph + 4].try_into().unwrap()) != 2 {
                continue;
            }
            let off = u64::from_le_bytes(b[ph + 8..ph + 16].try_into().unwrap()) as usize;
            let size = u64::from_le_bytes(b[ph + 32..ph + 40].try_into().unwrap()) as usize;
            for at in (off..off + size).step_by(16) {
                let tag = u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
                if tag == 4 || tag == 0x6fff_fef5 {
                    b[at..at + 8].copy_from_slice(&0x6000_0042u64.to_le_bytes());
                }
            }
        }
    });
    let text = report(
        f.inspect(Some("2.17"), true),
        2,
        &[
            "\"status\":\"unknown\"",
            "\"enumeration_complete\":false",
            "Symbol inventory unknown",
            "\"diagnostics\":[]",
            "\"direct_glibc_requirement_check\":\"fail\"",
        ],
    );
    assert!(!text.contains("symbol_version_absent_from_baseline"));
}

#[test]
fn version_level_weak_does_not_make_a_strong_absent_symbol_optional() {
    let f = Fixture::new("cargo_libc_absent_fixture", false);
    f.edit(|b| {
        let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
        let phnum = u16::from_le_bytes(b[56..58].try_into().unwrap()) as usize;
        let mut loads = vec![];
        let mut dynamic = None;
        for i in 0..phnum {
            let ph = phoff + i * 56;
            let kind = u32::from_le_bytes(b[ph..ph + 4].try_into().unwrap());
            let off = u64::from_le_bytes(b[ph + 8..ph + 16].try_into().unwrap()) as usize;
            let va = u64::from_le_bytes(b[ph + 16..ph + 24].try_into().unwrap()) as usize;
            let size = u64::from_le_bytes(b[ph + 32..ph + 40].try_into().unwrap()) as usize;
            if kind == 1 {
                loads.push((va, off, size));
            }
            if kind == 2 {
                dynamic = Some((off, size));
            }
        }
        let (off, size) = dynamic.unwrap();
        let at = (off..off + size)
            .step_by(16)
            .find(|&at| u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) == 0x6fff_fffe)
            .unwrap();
        let va = u64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap()) as usize;
        let (base, off, _) = loads
            .iter()
            .copied()
            .find(|&(base, _, size)| va >= base && va < base + size)
            .unwrap();
        let need = off + va - base;
        let aux = u32::from_le_bytes(b[need + 8..need + 12].try_into().unwrap()) as usize;
        b[need + aux + 4..need + aux + 6].copy_from_slice(&2_u16.to_le_bytes());
    });
    report(
        f.inspect(Some("2.17"), true),
        2,
        &[
            "\"direct_glibc_requirement_check\":\"pass\"",
            "\"required\":true",
            "\"version_need_weak\":true",
            "symbol_version_absent_from_baseline",
        ],
    );
}

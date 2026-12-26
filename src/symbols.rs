//! Direct symbol/version evidence from bundled public ABI lists, not a loader.
use crate::{elf, provider::Provider, report::quote_json as q, version::Version};
use libc_abi_tools::glibc::Snapshot;
use std::collections::{BTreeMap, BTreeSet};

const ALTERNATIVES: &[&str] = &[
    "Review the dependency or native object that imports the interface; build it against the selected baseline and inspect the result again.",
    "Review an older dependency release or an explicitly supported older API; do not replace symbol versions blindly.",
    "If deployment policy permits, explicitly raise the glibc baseline and update the target-system requirements.",
];

#[derive(Debug)]
pub(crate) struct Diagnostics {
    status: &'static str,
    baseline: String,
    evidence: String,
    selected_provider: String,
    enumeration_complete: bool,
    compared: usize,
    excluded: usize,
    detail: String,
    rows: Vec<Row>,
}
#[derive(Debug)]
struct Row {
    symbol: String,
    version: String,
    library: String,
    required: bool,
    version_weak: bool,
    status: &'static str,
    reason: &'static str,
    abilist: String,
    object: String,
    krate: String,
}
fn library(owner: &str) -> Option<&'static str> {
    match owner {
        "libc.so.6" => Some("c"),
        "libm.so.6" => Some("m"),
        "ld-linux-x86-64.so.2" => Some("ld"),
        "libresolv.so.2" => Some("resolv"),
        "libpthread.so.0" => Some("pthread"),
        "libdl.so.2" => Some("dl"),
        "librt.so.1" => Some("rt"),
        "libutil.so.1" => Some("util"),
        _ => None,
    }
}
impl Diagnostics {
    pub(crate) fn rejected_symbols(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.status == "missing")
            .flat_map(|r| [r.symbol.clone(), format!("{}@{}", r.symbol, r.version)])
            .collect()
    }
    pub(crate) fn apply_trace(&mut self, trace: &str) {
        for row in &mut self.rows {
            if let Some((object, krate)) =
                crate::origin::reference(trace, &format!("{}@{}", row.symbol, row.version))
            {
                row.object = object;
                row.krate = krate;
            }
        }
    }
    pub(crate) fn failed(&self) -> bool {
        self.status == "fail"
    }
    pub(crate) fn json(&self) -> String {
        let rows = self.rows.iter().map(|r| format!(
            "{{\"symbol\":{},\"version\":{},\"library\":{},\"required\":{},\"version_need_weak\":{},\"status\":{},\"reason\":{},\"abilist\":{},\"object\":{},\"crate\":{}}}",
            q(&r.symbol), q(&r.version), q(&r.library), r.required, r.version_weak, q(r.status), q(r.reason), q(&r.abilist), q(&r.object), q(&r.krate))).collect::<Vec<_>>().join(",");
        let alternatives = if self.rows.is_empty() {
            String::new()
        } else {
            ALTERNATIVES
                .iter()
                .map(|s| q(s))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(concat!("{{\"schema_version\":1,\"status\":{},\"baseline\":{},\"scope\":\"direct_recorded_glibc_symbol_version_pairs\",",
            "\"provider_evidence\":{},\"selected_provider\":{},\"enumeration_complete\":{},\"compared_imports\":{},\"excluded_imports\":{},",
            "\"detail\":{},\"diagnostics\":[{}],\"alternatives\":[{}],\"origin_evidence\":\"GNU ld reference trace when available; otherwise final ELF only\",",
            "\"transitive_dependencies_checked\":false,\"runtime_tested\":false}}"),
            q(self.status), q(&self.baseline), self.evidence, self.selected_provider, self.enumeration_complete, self.compared, self.excluded, q(&self.detail), rows, alternatives)
    }
    pub(crate) fn text(&self) -> String {
        let mut lines = vec![
            format!(
                "Direct glibc symbol check: {} (baseline {}; {} imports compared; {} excluded)",
                self.status, self.baseline, self.compared, self.excluded
            ),
            format!("  Provider evidence: {}", self.evidence),
            format!("  Selected provider: {}", self.selected_provider),
        ];
        if !self.detail.is_empty() {
            lines.push(format!("  {}", self.detail));
        }
        for r in &self.rows {
            lines.push(format!(
                "  {}: {}@{} in {} [{}; required={}; version-level WEAK={}]",
                r.status,
                q(&r.symbol),
                q(&r.version),
                q(&r.library),
                r.reason,
                r.required,
                r.version_weak
            ));
            lines.push(format!(
                "    ABI list: {}; originating object: {}; crate: {}",
                q(&r.abilist),
                r.object,
                r.krate
            ));
        }
        if !self.rows.is_empty() {
            lines.extend(ALTERNATIVES.iter().map(|s| format!("  Alternative: {s}")));
        }
        lines.push("  Scope: recorded public glibc symbol/version pairs only; unversioned and other-owner imports are not validated. No dependency traversal, runtime selection or runtime qualification.".into());
        lines.join("\n")
    }
}

pub(crate) fn assess(
    bytes: &[u8],
    ceiling: Option<Version>,
    provider: Option<&Provider>,
) -> Diagnostics {
    let mut result = Diagnostics {
        status: "not_requested",
        baseline: ceiling.map_or("none".into(), |v| v.to_string()),
        evidence: "null".into(),
        selected_provider: provider.map_or("null".into(), |p| {
            format!(
                "{{\"sysroot\":{},\"descriptor_sha256\":{},\"glibc\":{}}}",
                q(&p.sysroot.to_string_lossy()),
                q(&libc_abi_tools::content_sha256(p.descriptor.as_bytes())),
                q(&p.release.to_string())
            )
        }),
        enumeration_complete: false,
        compared: 0,
        excluded: 0,
        detail: String::new(),
        rows: vec![],
    };
    let Some(ceiling) = ceiling else {
        return result;
    };
    result.status = "unknown";
    let release = match ceiling
        .to_string()
        .parse::<libc_abi_tools::version::Version>()
    {
        Ok(v) => v,
        Err(e) => {
            result.detail = e;
            return result;
        }
    };
    let snapshot = match Snapshot::bundled(release) {
        Ok(s) => s,
        Err(e) => {
            result.detail = format!("Baseline ABI evidence unavailable: {e}");
            return result;
        }
    };
    result.evidence = format!("{{\"source\":\"libc-abi-tools bundled glibc-abilists\",\"target\":\"x86_64-unknown-linux-gnu\",\"release\":{},\"snapshot_tsv_sha256\":{},\"hash_scope\":\"Snapshot::to_tsv(None) UTF-8 bytes\"}}", q(&result.baseline), q(&libc_abi_tools::content_sha256(snapshot.to_tsv(None).as_bytes())));
    let imports = match elf::exact::inspect(bytes) {
        Ok(s) => s,
        Err(e) => {
            result.detail = format!("Symbol inventory unknown: {e}. Version-node checks remain separate; no symbol absence is inferred.");
            return result;
        }
    };
    result.enumeration_complete = true;
    let exports: BTreeMap<_, BTreeSet<_>> = snapshot
        .libraries
        .iter()
        .map(|(lib, symbols)| {
            (
                lib.as_str(),
                symbols
                    .iter()
                    .map(|s| (s.name.as_str(), s.version))
                    .collect(),
            )
        })
        .collect();
    let mut unknown = false;
    for s in imports.iter().filter(|s| !s.defined || s.owner.is_some()) {
        let (Some(owner), Some(version)) = (s.owner.as_deref(), s.version.as_deref()) else {
            result.excluded += 1;
            continue;
        };
        let Some(suffix) = version.strip_prefix("GLIBC_") else {
            result.excluded += 1;
            continue;
        };
        let short = library(owner);
        let parsed = suffix.parse::<libc_abi_tools::version::Version>();
        let supported = matches!(s.binding, 1 | 2 | 10)
            && matches!(s.kind, 0 | 1 | 2 | 6 | 10)
            && matches!(s.visibility, 0 | 3);
        let (status, reason) = match (short.and_then(|l| exports.get(l)), parsed) {
            (Some(entries), Ok(v)) if supported => {
                result.compared += 1;
                if entries.contains(&(s.name.as_str(), v)) {
                    continue;
                }
                (
                    if s.binding == 2 {
                        "optional_absent"
                    } else {
                        "missing"
                    },
                    if v > release {
                        "version_above_baseline"
                    } else {
                        "symbol_version_absent_from_baseline"
                    },
                )
            }
            _ => {
                unknown = true;
                (
                    "unknown",
                    "unsupported_owner_version_or_symbol_representation",
                )
            }
        };
        let abilist = short.map_or("unknown".into(), |l| {
            libc_abi_tools::glibc::abilist_path(release, l)
                .to_string_lossy()
                .into_owned()
        });
        result.rows.push(Row {
            symbol: s.name.clone(),
            version: version.into(),
            library: owner.into(),
            required: s.binding != 2,
            version_weak: s.version_weak,
            status,
            reason,
            abilist,
            object: "unknown".into(),
            krate: "unknown".into(),
        });
    }
    result.status = if result
        .rows
        .iter()
        .any(|r| r.required && r.status == "missing")
    {
        "fail"
    } else if unknown {
        "unknown"
    } else {
        "pass"
    };
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_provider_fingerprint_survives_unknown_inventory() {
        let directory = crate::origin::Directory::new().unwrap();
        let root = std::fs::canonicalize(&directory.0).unwrap();
        let sysroot = root.join("sdk");
        let descriptor = format!(
            "libc-abi-provider-v1\ntarget\tx86_64-unknown-linux-gnu\nglibc\t2.17\nsysroot\t{}\nstubs\t{}\ngcc-startup\t{}\ncompiler-runtime\t{}\n",
            sysroot.display(), root.join("stubs").display(), root.join("gcc").display(), root.join("runtime").display()
        );
        let provider = Provider::parse(&descriptor).unwrap();
        let result = assess(b"not ELF", Some("2.17".parse().unwrap()), Some(&provider));
        let json = result.json();
        assert!(json.contains(&format!("\"sysroot\":{}", q(&sysroot.to_string_lossy()))));
        assert!(json.contains(&libc_abi_tools::content_sha256(descriptor.as_bytes())));
        assert!(json.contains("\"status\":\"unknown\""));
        assert!(!result.failed());
    }
}

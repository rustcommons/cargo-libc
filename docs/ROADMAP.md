# Roadmap

## Approved F13 work (2026-12-27)

- [x] F13 only: document Cargo config/environment/flag precedence, merge permitted
  user flags in order, and reject conflicting managed linker/sysroot/target
  settings with actionable diagnostics. Cover every Cargo rustflags source,
  generated plain-Cargo config and host/target separation with real fixtures.
  Shipped in 0.9.0; see [precedence](USER-GUIDE.md#flag-precedence-090).
- [x] Owner requested the 0.9.0 release PR on 2026-12-27 after #62/#63 merged.
  Release preparation is recorded in [the notes](releases/v0.9.0.md); publication remains pending. The changed flag interface and newly accepted builds
  require a minor under RELEASING.md. Update the package source audit as needed.

**Stop after the F13 release.** E02, E01, E03, F25/E05, E06, E15, E16 and
batches 2–4 remain pending. Retain items and mission/name statuses are unchanged.
No new dependencies or producer scope. See the
[decision ledger](FEATURE-REVIEW.md#decision-ledger).


## Approved diagnostics work (2026-12-26)

- [x] E13: friendly missing-target/tool/provider diagnostics, exact next commands,
  no automatic installation, and tests for each diagnostic. Shipped in
  0.8.0 before E04.
- [x] E04: actionable symbol/version/library/provider evidence in human and JSON
  reports, object/crate provenance where determinable (otherwise unknown),
  reviewable alternatives and real fixtures. Shipped in 0.8.0 after E13.

Historical 2026-12-26 boundary: **Stop after E04.** Superseded only for F13
and its release by the 2026-12-27 decision above. Other scope remains pending,
including F13, E02, E01 and E03. Retain already implemented behavior.
If E04 needs unpublished libc-abi-tools data/API, stop and report before changing
the producer; authorization covers cargo-libc only.

E13 (#57) and E04 (#58) are shipped in 0.8.0; publication is pending the
owner-requested release PR and pipeline. The owner authorized this cargo-libc
release on 2026-12-26. The release PR updates the package audit and candidate
integration pins. No producer release or further F/E work is authorized.
See the [decision ledger](FEATURE-REVIEW.md#decision-ledger) and
[0.8.0 notes](releases/v0.8.0.md).

## Standard release pipeline (pilot)

cargo-libc adopted the Rust Commons
[standard release pipeline](https://github.com/rustcommons/.github/blob/main/docs/TRUSTED-PUBLISHING.md)
on 2026-11-21 as the pilot ([publishing setup](RELEASING.md#trusted-publishing)).
The PR dry run exercised `gate` and `build` with `publish=false`, and the gate
logic was checked against the existing `v0.7.1` tag. Deferred, not lost:

- **First tag run.** `attest`, `publish`, `github-release` and `verify` run only
  on a tag; their first real use is the next authorized release. Watch
  attestation signing and bundle naming, `gh attestation verify --bundle` under
  the job's read-only token, the docs.rs bounded wait and asset upload on
  re-runs, and record the outcome before other repositories copy the pipeline.
- **Spec clarification.** GitHub only exposes outputs of direct `needs`, so
  `attest`, `github-release` and `verify` also list `gate` to read
  `needs.gate.outputs.publish`. The dependency order is unchanged; the
  standard's `needs` table should say so for the other adoptions.
- **Package audit per release.** `check-release-package.py` encodes the exact
  delta from the previous official archive and must be updated in every release
  PR (the dry run then proves it). Deriving the baseline from the registry
  automatically is possible later.
- **Candidate-integration overlap.** `build` now runs the former `registry`
  mode and `verify` the `installed` mode. The manual workflow keeps its
  `source`, `package`, `portable`, `streams` and `consumer-clock` modes;
  retiring or sharing the duplicated `registry`/`installed` steps is a later
  cleanup.
- **Already-published versions.** 0.7.1 and earlier keep their existing
  hand-created releases without attachments; none is re-tagged or re-released.

## Tool dependency set 0.6.1

The [published 0.7.1 release](RELEASE-0.7.1.md) moves `kernel-abi-tools`,
`linux-abi-scan` and `linux-targets` to 0.6.1 together, with unchanged scan
data and behavior. Immutable cargo-libc 0.7.0 is unchanged.

## Provider-cache dependency adoption

The [published 0.7.0 release](RELEASE-0.7.0.md) delivers the
[qualified dependency update](evals/2026-11-08-provider-cache-adoption.md), requiring
libc-abi-tools 0.6.0. Installed managed/explicit/plain-Cargo/native-C refresh
checks and real registry installations passed with the recorded limits.
Immutable cargo-libc 0.6.0 is unchanged; no LLVM runtime replacement is included.

## Explicit target libgcc comparison

The [released 0.5.0 checker](TARGET-LIBGCC.md) implements explicit two-file static
comparison with only published libc-abi-tools 0.5.0 supplying the pure byte-hash API;
other tool/data locks are unchanged. [Release evidence](RELEASE-0.5.0.md) separates
the historical source proof, qualified C5 composite/candidate Windows controls
and the actual fresh published-registry installation. Official archive/index/VCS,
annotated tag, docs.rs and bounded installed checks verify the released source.
General runtime/dependency resolution, whole-process memory caps and GCC/LLVM
interoperability remain outside this feature.

Open work and adopted policy decisions. What cargo-libc does today is in the [user guide](USER-GUIDE.md), and
current release evidence is in the [release index](RELEASING.md#release-records).
[VALIDATION.md](../VALIDATION.md) retains historical results; the
[requirements index](REQUIREMENTS.md) maps confirmed constraints and gaps. Candidate features are
inventoried in the [feature review](FEATURE-REVIEW.md); listing one there is not
approval.

[cargo-libc 0.2.1](RELEASE-0.2.1.md) is published and its registry installation,
release tag and docs.rs documentation are verified.

[cargo-libc 0.2.2](RELEASE-0.2.2.md) is published. Registry-only release gates,
clean published installation, exact release tag and docs.rs are verified.

[cargo-libc 0.2.3](RELEASE-0.2.3.md) is published and verified: documentation-only
README correction, exact registry/package/native gates, docs.rs guide/banner
rendering, immutable tag and clean published locked installation.

[cargo-libc 0.2.4](RELEASE-0.2.4.md) is published and verified: version-neutral
README release navigation, archive/tag/docs.rs actual rendering and clean
published locked installation. [Release status and records](RELEASING.md#release-records)
are maintained independently of immutable package snapshots.

[cargo-libc 0.3.0](RELEASE-0.3.0.md) is published and verified: producer-owned
five-clock default, registry/native/consumer qualification, exact archive/tag,
actual docs.rs rendering and clean published locked installation. Strict Zig
unwinder equivalence and actual old-system qualification remain outside that evidence.

## Diagnostics release and deferred research

[Cargo-libc 0.4.0](RELEASE-0.4.0.md) is published and verified: exact source/tag
`aa2ea56`, official archive/index checksum and docs.rs actual rendering/navigation,
plus a separate fresh native Rust 1.90 registry locked installation and affected
installed workflows. Prepublication candidate evidence is retained separately.
No new host qualification or LLVM/runtime replacement is claimed; container
routing in the published-install packet uses a recording engine only.

The [deferred unwinder plan](UNWINDER-0.4.0-PLAN.md), whose filename retains its
original tentative version, has no assigned release. It proposes investigating removal
of libgcc_s from standalone executable dependency closure while preserving
panic=unwind and dynamic glibc. Compare selected GCC static archives with a
validated LLVM alternative before a runtime design decision. Static opt-in versus standalone-executable default is a pending user decision;
archive discovery/provenance/PIC, extension treatment and any producer API remain
undecided. Rust 1.90 rejects the probed self-contained unwind flag; located GCC
archives are not yet qualified. Existing clocks, host/target isolation and link state remain unchanged;
there is no implementation or flag commitment. Shared libraries/PyO3 need separate
regression and unwind treatment. No raw-data release or unrelated fix is assumed.

## Release policy adopted

- [x] [Release and versioning policy](RELEASING.md), adopted 2026-11-01.
  Cargo-libc versions remain independent of dependency versions.

## Maintainer decisions

- [ ] The [feature review](FEATURE-REVIEW.md): approve, defer, reject or ask for
  evidence on each item, starting with core delivery and plain Cargo, then native
  dependencies, Cargo conveniences and link modes, then platform expansion; record
  ownership, prerequisites, maintenance cost and acceptance evidence for approved
  items.
- [ ] The legal review, which gates `prebuilt` mode and `glibc-provider-binaries`.

Revisit the name before adopting general toolchain/SDK management or platform
packaging as a primary role.

## Deferred qualification and infrastructure

- [ ] **Tier 3 on real old systems.** As decided on 2026-11-01, these environments
  are unavailable and the maintainer cannot provide or run them. This work is
  deferred, not complete and not an ordinary-release blocker. Releases may ship
  with applicable automated gates passing and an explicit tier 3 coverage gap,
  under the [release policy](RELEASING.md#validation-and-deferred-qualification).
  Any new real-old-system compatibility claim still needs actual evidence.

  Potential qualification includes old distribution/kernel combinations,
  executables and Python extensions with native C dependencies, and relevant
  build hosts. Tier 1 scans, tier 2 simulation and containers on modern kernels
  do not supply that evidence. A full-VM approach is an investigation only; no
  new CI platform, user hardware, funding or delivery is committed.

## Providers and artifact checks

- [x] **Released 0.3.0 clock default:** producer-owned read-only RT overlay for
  the five libc clock defaults, retaining explicit versions, library order and
  caller linker state. [Release scope and gates](RELEASE-0.3.0.md): registry/native/consumer/package
  and published-install gates passed; immutable archive/tag verified.
  No clock option, unwinder change or raw ABI/source-data change is included.

- [ ] Resolve providers through an authenticated inventory (relocatable SDKs, or the
  `prebuilt` binaries after the legal review), with immutable package identity; the
  build fingerprint does not yet hash every provider file.
- [ ] Check every executable a workspace build produces, not only the one named with
  `--artifact`.
- [ ] Validate the dynamic-library closure and runtime search paths.
- [ ] Merge flags: managed cargo-libc commands refuse nonempty `RUSTFLAGS` and
  `CARGO_ENCODED_RUSTFLAGS`; with generated plain-Cargo configuration, Cargo
  overrides can replace the generated flags instead of combining with them.

## Later features

After the above:

- C++ dependencies (a target C++ runtime; `libc-cxx` refuses them now);
- pkg-config and host system libraries;
- finding imported providers regardless of the importing machine's GCC and binutils;
- distribution-specific providers (planned in
  [linux-abi-tools](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/ROADMAP.md#future-release-distribution-specific-providers),
  with [measured differences](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/DISTRIBUTION-DIFFERENCES.md));
- PIE executables (F31);
- other library outputs (F11: `staticlib`, `dylib` policy);
- build hosts other than Linux x86_64;
- other architectures (aarch64 first) and C libraries (musl), each once its baseline
  and static/dynamic linking behavior are defined.

## CLI consistency review

- [x] Complete duplicate value-option checks, including `--sysroot`,
  `--gcc-runtime`, `--cc`, `--ld`, `--artifact` and inspect's `--max-glibc`.
  The 0.6.0 parser rejects repeated identical or different values with
  argument-error status 1 before doing work. Repeated switches, defaults,
  delegated provider parsing and the existing `--` boundary are unchanged.
  [Migration and scope](USER-GUIDE.md#duplicate-value-options-060);
  CL-REQ-033. This changes accepted 0.5.0 CLI behavior and must ship in a
  minor release under the release policy; 0.6.0 is published.

## Presentation

- [ ] A raster social preview image for GitHub, if wanted; the README uses the SVG
  banner directly.

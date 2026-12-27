# Changelog

User-facing changes in `cargo-libc`. Versions follow the repository's
[release policy](docs/RELEASING.md), independently of producer/data packages.
Shipped-version dates below are original crates.io publication dates (UTC);
an explicitly marked candidate uses its preparation date. Notes reconstructed
on 2026-11-02 were not present in historical tags; see the
[history audit](docs/releases/HISTORY.md) for provenance and evidence gaps.
Historical GitHub Release backfill is complete for the eight tags through 0.3.0; see the
[completion evidence](docs/releases/HISTORY.md#completed-backfill).

## [Unreleased]

## [0.9.0] - 2026-12-27

### Changed

- F13: merge permitted user Rust flags from Cargo environment and hierarchical
  build/target configuration in Cargo's order. Refuse conflicting managed
  linker, sysroot, target, CPU/static and provider PIE settings with actionable
  diagnostics. Host build scripts/proc macros retain native settings.
- Saved plain-Cargo settings use the new sibling `libc-rustc` compiler guard;
  overrides that lose managed flags or add conflicting flags now fail. Regenerate
  saved settings and install all seven helpers together. Managed rustdoc's existing
  independent-override refusal remains. No new dependencies.
- Preserve configured compiler wrappers in generated settings: resolve/validate
  executable paths with Cargo, retain global/workspace nesting, and record the
  next wrappers instead of dropping them. Workspace guard identity changes with
  the chain, including host artifacts. Unsafe/unsupported chains refuse with
  guidance; an active compiler-wrapper environment override requires shell
  output so it cannot disable the saved Cargo guard.
- Keep every `env --format cargo` `[env]` value a string, preserving the existing
  environment-map contract for runners and other machine consumers. Private
  wrapper/guard entries no longer emit inline tables; no output schema migration
  or consumer-side coercion is needed.

### Documentation

- Record F13-only approval on 2026-12-27, its acceptance gate and subsequent
  release authorization; implementation ships in 0.9.0 and work stops after
  that release. Other feature decisions remain unchanged.

- Retry visibility of newly created GitHub draft releases for up to 60 seconds;
  distinguish missing drafts from found non-draft releases, preserving all
  metadata, asset and immutable published-release checks.

### Documentation

- Record verified 0.8.0 publication and recovery from GitHub draft-list visibility lag.

## [0.8.0] - 2026-12-26

Prepared 2026-12-26; published 2026-12-27. See [publication evidence](docs/RELEASE-0.8.0.md).

- Report direct glibc symbol/version incompatibilities with the library, bundled
  ABI-list/provider evidence, managed-build object/crate reference traces and reviewable next
  choices, in text and additive JSON. Inspect and post-build checks now fail on
  proven mandatory pairs absent from the selected baseline even when the version
  node is old enough. Unknown inventories and weak symbols remain separate;
  no code is rewritten and no runtime qualification is implied.

- Explain missing Rust standard-library targets, Clang/linker paths, host C/C++
  compilers and providers with next commands. Configured doctor and Cargo commands
  now check the selected Rust target before compiling; tools are never installed
  automatically. Provider failures retain producer evidence and GCC/binutils
  guidance; child compiler exit statuses are preserved.

### Documentation

- Record the 2026-12-26 approval of E13 then E04, the stop-after-E04 boundary,
  and conditional cargo-libc release authorization. Both changes are included in 0.8.0.

- Add a dated December 2026 glibc advisory assessment: five runtime-only
  verdicts, distribution update guidance without a program rebuild, and a
  revision-pinned OpenSSL lockfile check across four Rust Commons repositories.

- Explain how distribution glibc updates deliver runtime security fixes without
  rebuilding, which glibc files are embedded, and glibc-provider's weekly
  advisory checks for those files. Link the security guidance from the README.

### Repository

- Refresh the OSS-Fuzz Rust builder and both manylinux Python import images to
  their 2026-12-15 registry digests. Repository-only qualification maintenance.

- Rebase the release package audit (`scripts/check-release-package.py`) onto the published 0.7.1 crate, with explicit lock-only moves for libc-abi-tools 0.6.1 and glibc-provider-sources 0.1.2. Any other lock or manifest difference still fails.
- Re-pin `dtolnay/rust-toolchain` to the current heads of its per-version branches. The maintainer regenerated them, which left the old pins without branch history, and zizmor reported them as impostor commits. The installed toolchain versions are unchanged.
- Refresh the root and fuzz lockfiles (glibc-provider-sources 0.1.2, whose license expression is unchanged; transitive fuzz-tool updates), move the version-scoped license exception to glibc-provider-sources 0.1.2, and align the release candidate check with the locked libc-abi-tools 0.6.1 and glibc-provider-sources 0.1.2. No product behavior change.
- Disable cross-run cache access in manual candidate integration so source
  candidates cannot write cache entries consumed by trusted runs. Record the
  per-alert CodeQL triage, including mode-exclusive false-positive paths.
- Accept release signatures from a non-expiring signing subkey when an older
  sibling subkey has expired. Apply signing-time expiry checks only to
  `EXPKEYSIG`; retain verification of older signatures made before expiry.
- Sign release checksums with the pinned Rust Commons OpenPGP key before
  publishing, attach `SHA256SUMS.asc`, and verify the signature and asset
  checksums after publication. Create GitHub Releases as drafts, check each
  asset's name, size and digest, and never replace an existing asset. Refuse
  revoked signing keys while retaining signatures made before a subkey expired;
  use the runner's rustup in the publish job before accessing signing secrets.
- Use the unified `actions/attest` action for release provenance, preserving
  the subject files, bundle collection and workflow signer verification.
- Nothing compiles in the release pipeline's publish job: it re-archives each
  crate with `cargo package --no-verify`, compares it with the attested file,
  and only then obtains the crates.io token for one upload-only
  `cargo publish --no-verify` step. Pull requests from forks skip the release
  dry run. No crate or behavior change.
- Fix the release gate's CI lookup: it now reads every CI run for the tagged
  commit and checks their conclusions, because GitHub's `status=success` filter
  can miss a successful run and would have refused a valid release.
- Adopt the Rust Commons standard release pipeline (pilot): `Trusted publishing`
  now gates on an annotated tag, green CI on `main` and a dated changelog entry
  with release notes; builds, audits and qualifies the package; signs SLSA
  provenance; publishes after owner approval; creates the GitHub Release from
  the committed notes with the `.crate`, SBOM, `SHA256SUMS` and provenance
  bundle attached; and verifies crates.io, attestations, docs.rs and a clean
  install. See [publishing setup](docs/RELEASING.md#trusted-publishing). No
  crate or behavior change.

## [0.7.1] - 2026-11-21

**Published 2026-11-21.** [Notes](docs/releases/v0.7.1.md) and
[qualification record](docs/RELEASE-0.7.1.md).

### Changed

- Update `kernel-abi-tools`, `linux-abi-scan` and `linux-targets` from 0.3 to
  0.6.1 together; they share one data model, so they move as a set. Their
  published `linux-abi-scan`/`linux-targets` sources and the kernel ABI data are
  byte-identical to 0.3.3; `kernel-abi-tools` only replaces a panic on a
  malformed embedded table row with an error, returning the same results for
  the bundled data. `inspect`, `build`, `test` and `run` scan results are
  unchanged. `libc-abi-tools` stays 0.6.0, so provider caches are unaffected.

### Repository

- Fuzz cargo-libc's own parsers (versions/targets, command line, provider
  descriptors, SDK headers, Cargo JSON, ELF symbol versions, linker syntax) with
  cargo-fuzz and ClusterFuzzLite; see [FUZZING.md](docs/FUZZING.md). The fuzz
  entry points compile only under `--cfg fuzzing`, never in installed binaries.
- Add maintainer security gates (zizmor, RustSec/license/source checks),
  hash/digest-pinned CI installs, explicit runner images, monthly dependency
  version updates and Scorecard reporting. Crates now publish only through
  owner-approved Trusted Publishing.

## [0.7.0] - 2026-11-08

**Published 2026-11-08.** [Notes](docs/releases/v0.7.0.md) and
[qualification record](docs/RELEASE-0.7.0.md).

### Fixed

- Require `libc-abi-tools 0.6.0` for immutable provider generations. Forced
  preparation retains paths already returned to builds; new automatic selections
  use the new generation and Cargo fingerprint. Old explicit descriptors and
  saved settings keep their original generation. Other dependency locks, glibc
  inputs, tool floors, clock policy and the system unwinder are unchanged.
  [Adoption and limits](docs/evals/2026-11-08-provider-cache-adoption.md).
  Shipped in 0.7.0; immutable cargo-libc 0.6.0 still uses the older producer.

## [0.6.0] - 2026-11-07

**Published 2026-11-07.** [Notes](docs/releases/v0.6.0.md) and
[qualification record](docs/RELEASE-0.6.0.md).

### Changed

- Reject duplicate `--sysroot`, `--gcc-runtime`, `--cc`, `--ld`, `--artifact`
  and inspect `--max-glibc` values, including identical repeats, before doing
  work. Previously the last value won. Invalid arguments exit 1 with a stderr
  diagnostic and no stdout report. Scripts must select one value instead of
  appending an override. Repeated switches and Cargo argument forwarding are
  unchanged. This stricter CLI contract requires a minor release. See the
  [migration guidance](docs/USER-GUIDE.md#duplicate-value-options-060).

## [0.5.0] - 2026-11-03

**Published 2026-11-03.** [Release evidence](docs/RELEASE-0.5.0.md) records exact
source/tag/official archive, docs.rs and a separate successful fresh registry
installation. Prepublication composite/refusal/resume evidence remains separately
identified, with memory/runtime/platform limits preserved.

### Added

- `inspect --target-libgcc FILE`: explicit read-only comparison of recorded
  libgcc-owned mandatory version nodes and exact function symbol/version pairs
  against the supplied x86-64 runtime ELF. Optional JSON evidence separates
  match, missing and unresolved results, input identities and the runtime's own
  direct GLIBC assessment. A match does not establish loader selection, runtime
  authenticity, transitive/plugin closure or safety to run.

### Upgrade and limits

- The minor version covers the new inspect option/report/status contract;
  ordinary inspect without the option preserves existing output and exits.
  No new GCC-floor flag, runtime selector, linker policy or unwinder is included.
- Only the root producer minimum becomes libc-abi-tools 0.5.0 following
  verified publication. Other tool/data locks and MSRV/native floors stay unchanged.
  The producer version participates in provider-cache identity; upgrading from
  0.4.x can prepare fresh providers. No automatic cache import/offline migration
  is promised; source mode needs host GCC, and container preparation has host-tool
  plus engine/image prerequisites.
- Bounded reads retain both input buffers; per-file/parser bounds are not a
  whole-process memory cap. [Release notes](docs/releases/v0.5.0.md) and the
  [checker contract](docs/TARGET-LIBGCC.md) give exact limits and known gaps.

## [0.4.0] - 2026-11-03

**Published 2026-11-03.** [Release evidence](docs/RELEASE-0.4.0.md) records exact
source/tag/archive, docs.rs and separate fresh registry-install verification,
alongside prepublication candidate evidence and preserved coverage limits.

### Changed

- Doctor/build diagnostics separate tool ABI provenance, bounded host observations,
  selected glibc inputs and execution scope. Unknown is not an unsupported distro;
  no install-time warning, distro rejection or new host qualification is added.
- Local execution now refuses a confirmed missing ELF PT_INTERP with status 2
  before launch. In 0.3.0, a direct run that passed existing checks and reached a
  failed OS launch returned helper error 1. Update scripts that distinguish these
  statuses. Container execution does not require the host's GNU loader.

### Documentation

- Explain deployment glibc/libgcc prerequisites, symbol-version versus package
  versions, and capability/qualification limits. Container provider preparation
  still requires host GCC/binutils/startup files; container execution supplies
  userland but shares the host kernel.
- Include maintained release-documentation guidance and records added since 0.3.0.
  The historically named [unwinder plan](docs/UNWINDER-0.4.0-PLAN.md) is deferred,
  unassigned future research, not this release. System unwinder, five-clock
  policy, dependencies, MSRV and native-tool floors are unchanged.

[Release notes](docs/releases/v0.4.0.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.4.0). Existing historical records below are unchanged.

## [0.3.0] - 2026-11-02

### Changed

- Ordinary references to all five overlapping clocks prefer libc GLIBC_2.17; preserve explicit legacy references, real RT APIs and library order/state. Read-only producer overlays, effective named-input validation and profile fingerprints require regenerated saved configuration. Root libc-abi-tools minimum becomes 0.4.0; unwinder policy is unchanged.

[Release notes](docs/releases/v0.3.0.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.3.0)

## [0.2.4] - 2026-11-01

### Documentation

- Make packaged README release navigation version-neutral. Runtime code and dependency payloads remain unchanged from 0.2.3.

[Release notes](docs/releases/v0.2.4.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.2.4)

## [0.2.3] - 2026-11-01

### Documentation

- Fix packaged README guide/banner URLs for docs.rs and add maintained trace links. Adopt docs-only glibc inputs 0.1.2/0.1.1 in the lock without changing ABI/source payloads or runtime behavior. The pinned old “Current release” label is corrected in 0.2.4.

[Release notes](docs/releases/v0.2.3.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.2.3)

## [0.2.2] - 2026-11-01

### Fixed

- Keep program stdout clean by sending owned wrapper diagnostics/dry-run descriptions to stderr; preserve final error/refusal/child statuses. Adopt scanner/kernel 0.3.3 large/malformed ELF and container stdin/env/status corrections. Provider version-keyed caches may need fresh preparation.

[Release notes](docs/releases/v0.2.2.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.2.2)

## [0.2.1] - 2026-10-31

### Fixed

- Handle closed stdout without panics or suppression of later failures; forward test/run arguments after Cargo’s second separator. Include plain-Cargo too-new-symbol checks and SLES-container integration; require provider 0.3.2 fixes.

[Release notes](docs/releases/v0.2.1.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.2.1)

## [0.2.0] - 2026-10-14

### Changed

- Restrict the public Rust API to documented executable entry points. Former public internals become crate-private; the CLI workflow is unchanged.

[Release notes](docs/releases/v0.2.0.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.2.0)

## [0.1.1] - 2026-10-13

### Added

- Support provider-backed shared libraries/Python extensions: keep Rust position-independent and omit executable startup inputs for shared links; document maturin/PyO3.

[Release notes](docs/releases/v0.1.1.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.1.1)

## [0.1.0] - 2026-10-13

### Added

- First crates.io release: managed glibc 2.17–2.44 builds on x86-64 Linux, provider/sysroot selection, ELF inspection, Cargo workflow, target C wrappers and kernel simulation with native host tools preserved.

[Release notes](docs/releases/v0.1.0.md) · [Source tag](https://github.com/rustcommons/cargo-libc/tree/v0.1.0)

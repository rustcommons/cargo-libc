# cargo-libc user guide

Maintained guide for cargo-libc, including Unreleased F13 changes. The latest published release is 0.8.0 (2026-12-27). See the [requirements index](REQUIREMENTS.md)
and [release notes](releases/v0.8.0.md) for scope and verification limits.

cargo-libc builds Rust programs on a current x86_64 Linux machine for older glibc
releases. You choose the oldest glibc your users have, and cargo-libc links against
exactly what that glibc release defines. It then checks the result, and can run
your tests under a simulation of the target's kernel.

- [Install](#install)
- [Host capabilities and execution routes](#host-capabilities-and-execution-routes)
- [Quick start](#quick-start)
- [Deployment runtime prerequisites](#deployment-runtime-prerequisites)
- [Choosing a target](#choosing-a-target)
- [Providers](#providers)
- [Clock linking](#clock-linking)
- [Commands](#commands)
- [C dependencies](#c-dependencies)
- [Testing tiers](#testing-tiers)
- [Flag precedence](#flag-precedence-unreleased)
- [Plain Cargo and CI](#plain-cargo-and-ci)
- [Python extensions (maturin)](#python-extensions-maturin)
- [Troubleshooting](#troubleshooting)
- [Limits](#limits)
- [Security updates](#security-updates)
- [How the build is controlled](#how-the-build-is-controlled)
- [Reference](#reference)

### Missing targets, tools and providers (0.8.0)

Before configured `doctor` and Cargo build/check/test/run commands, cargo-libc
probes `RUSTC` (or `rustc` on PATH) for the x86_64 Linux standard library.
A missing target reports the selected compiler and library directory. For a
rustup-managed directory it gives the exact `rustup target add --toolchain NAME
x86_64-unknown-linux-gnu` command. For a custom compiler it asks you to choose
that compiler's acquisition policy, rather than install into an unrelated
rustup toolchain. Runner-only `doctor` does not need this target. Cargo compiler
configuration should agree with RUSTC; the probe does not read Cargo config files.

Missing Clang or linker paths explain their role and give `clang --version` or
`ld.bfd --version`, followed by the `--cc`/`--ld` path selection. Host C/C++
wrapper launch failures point to `cc --version`/`c++ --version` and
`CARGO_LIBC_HOST_CC`/`CARGO_LIBC_HOST_CXX`. Ordinary child compiler failures keep
their exit status and stderr; cargo-libc does not reinterpret compiler errors.

An unreadable provider descriptor reports its path and the selected glibc
release, with explicit `provider path` and `provider prepare` commands.
Automatic-provider failures retain the producer's evidence and give GCC and
binutils verification commands (including `ar`, `as`, `readelf` and `ld.bfd`).
Use your chosen distribution/toolchain policy to acquire missing packages.
Diagnostics never install tools, prepare an alternate mode, or execute the
suggested commands. Existing explicitly selected provider preparation still runs.

E13 and E04 shipped in 0.8.0. F13 is implemented in Unreleased; its release
is the only subsequently approved scope. Work stops after that release. See the
[decision ledger](FEATURE-REVIEW.md#decision-ledger).

### Duplicate value options (0.6.0)

Release 0.6.0 rejects repeated value options owned by cargo-libc,
even when their values are identical. This completes the existing duplicate
checks by covering `--sysroot`, `--gcc-runtime`, `--cc`, `--ld`, `--artifact`
and inspect's `--max-glibc`. Released 0.5.0 silently keeps the last value for
these six options. Invalid arguments return **1**, with an error on stderr and
no report on stdout, before provider preparation, compiler execution or ELF reads.

For example, `cargo libc inspect app --max-glibc 2.17 --max-glibc 2.22`
now reports `duplicate --max-glibc`. Scripts that append overrides must instead
choose one value before invoking cargo-libc. Repeating a value to reaffirm it is
also an error. The compiler/linker defaults stay unchanged when omitted.

Repeated switches such as `--json`, `--strict`, `--scan`, `--verbose` and
`--dry-run` remain idempotent where supported. The `--` boundary retains its
existing meaning: Cargo commands forward the remaining arguments unchanged
before their existing Cargo-argument validation; inspect treats them as literal
file operands. `cargo libc provider ...` still delegates parsing to
libc-abi-tools; this change does not alter that parser or helper environment
variables. Existing conflicts between different selection options are unchanged.

## Install

On the build machine, you need:

- **An x86_64 Linux build machine.**
- **Rust 1.90 or later.** CI uses 1.99.
- **Clang that supports `--gcc-install-dir`**, as the link driver. The default is
  `/usr/bin/clang`; choose another with `--cc`. Clang 18, 21 and 24 were tested.
- **GNU binutils**, with `ld.bfd` as the linker. Choose another linker with `--ld`.
- **GCC**, which builds the glibc provider and supplies `crtbegin.o`/`crtend.o`.
  The producer records qualification for GCC 11 through 16; see its
  [source-mode GCC qualification](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/USING-PROVIDERS.md#choosing-a-mode).
  This is not a qualification of every host/tool combination.
- **CMake**, only if a dependency builds C with it.
- **podman or docker**, only for container-mode providers or the container
  test runner.

Install it from crates.io:

```sh
cargo install cargo-libc --locked
cargo libc --help
```

This installs `cargo-libc` and its helpers `libc-linker`, `libc-runner`, `libc-cc`
and `libc-cxx` (published 0.8.0); Unreleased also installs
`libc-rustc` and `libc-rustc-workspace`. Keep
them together in one directory, because cargo-libc finds its helpers next to itself.

Release 0.5.0 adds an explicit two-file
[`inspect --target-libgcc` comparison](TARGET-LIBGCC.md), including exact
symbol/version requirements, exits 0/2/3 and limits. Released 0.4.0 does not
include this option; ordinary inspection still does not validate GCC availability.

## Host capabilities and execution routes

The additional capability messages and PT_INTERP preflight described here are
released 0.4.0 changes; immutable published 0.3.0 retains its original diagnostics.
A confirmed missing interpreter now refuses with status 2; a 0.3.0 direct run
that passed existing checks and reached failed OS launch returned helper error 1.
See [0.4.0 upgrade guidance](releases/v0.4.0.md#upgrade).

Managed builds retain the Linux + x86_64 gate. This gate does not check
`target_env=gnu`, certify a distro, or establish that a GNU target can run locally.
A tool built for musl, or a statically linked tool, does not identify the running
OS's libc. Conversely, a glibc-built tool is not a deployment-runtime certificate.
Non-glibc build hosts remain **unqualified**: no musl-host build or execution
matrix is claimed. Inspection, help and version do not probe host compilers,
providers, container engines or local GNU runtime availability.

Doctor distinguishes tool build ABI (provenance), bounded `/proc/self/maps`
observations (mapped names, not verified libc identity/version), selected target
inputs, and the execution route. Static tools, unreadable maps and conflicting
observations remain unknown. Unknown host evidence does not itself reject a build.
Existing selected compiler, linker, startup/header and provider checks still apply;
failures name the tool or input operation. There is no source/container fallback.
Host build scripts and procedural macros still use their own host toolchain.

For build-input checks, use the normal build selection with doctor, for example
`cargo libc doctor --glibc 2.22 --provider /path/to/provider.toml`. This can prepare
a provider when automatic preparation is selected. The existing runner-only form,
`cargo libc doctor --kernel 3.10 --runner local`, skips target input preparation.
The local runner probe executes `/bin/sh` under seccomp; it does not prove GNU
loader availability. A successful input or runner probe covers its named operation,
not application dependency closure, GCC ABI availability or safety to run.

Both **source and container provider preparation** currently require an x86_64
Linux host and host GCC/binutils/startup files. Container preparation takes host
GCC startup files too; an engine/image alone is insufficient. Source preparation
uses GCC, recorded headers and selected GCC `include`/`include-fixed` directories
under `-nostdinc`, followed by object verification. Named GCC 11–16 qualification
is not qualification of non-glibc hosts. Explicit providers and full sysroots use
the selected SDK files and Clang/linker probes instead of automatic preparation;
SDK contents do not install a runtime on the build host.

For **local execution**, libc-runner checks the validated ELF's absolute PT_INTERP
path before launch. A reliably missing interpreter refuses execution with status 2
and a route-specific explanation. An unreadable or ambiguous path is unknown and
execution is attempted with a warning. A present file is only an observation:
matching glibc, matching-architecture libgcc_s.so.1 and other runtime dependencies
remain necessary ([deployment checks](#deployment-runtime-prerequisites)). A GNU
loader inside a sysroot does not make that absolute path available locally.

For **container execution**, the image supplies userland and the target loader;
no local GNU loader check is applied. Selected engine/image/runtime failures still
apply. Containers share the host kernel; kernel simulation and available syscalls
are bounded, and image checks do not certify application dependencies or old-system
behavior. Container execution is separate from container provider preparation and
does not install a host loader. Tier 3 qualification remains deferred.

## Quick start

Build your project for glibc 2.17, the oldest supported release and the upstream
glibc version used by RHEL and CentOS 7. Replace `myapp` with your executable name:

```sh
cargo libc build --target x86_64-unknown-linux-gnu.2.17 \
  --artifact target/x86_64-unknown-linux-gnu/release/myapp -- --release
```

On first use for a release this prints
`glibc 2.17 provider (source mode, prepared)`: cargo-libc compiled and verified the
glibc 2.17 provider, which is cached; preparation time depends on the host.
Then it builds and prints a report for the executable named by `--artifact`. A passing report says
**the executable requires no `GLIBC_*` version newer than 2.17**.

Arguments before `--` are cargo-libc's; everything after `--` goes to Cargo. Cargo
always builds for the ordinary `x86_64-unknown-linux-gnu` target, so outputs are
under `target/x86_64-unknown-linux-gnu/`.

Check any binary at any time:

```sh
cargo libc inspect target/x86_64-unknown-linux-gnu/release/myapp --max-glibc 2.17
```

Run the tests on your machine, with the kernel limited to what RHEL 7 has:

```sh
cargo libc test --distro rhel-7 --runner local
```

## Deployment runtime prerequisites

cargo-libc selects the requested glibc **link-time interface** and reports the
finished binary’s direct version requirements. When you deploy that binary, it
uses the target OS’s real shared libraries. Normal GNU/Linux deployments need
compatible **glibc and matching-architecture `libgcc_s.so.1`**, plus any other
libraries the application uses. Your distro supplies these as ordinary runtime
packages; cargo-libc manages its provider build inputs for you. The GCC compiler,
Clang, Rust and cargo-libc build tools are **not required just to run the finished
application**. GCC's [low-level runtime](https://gcc.gnu.org/onlinedocs/gccint/Libgcc.html)
provides exception/unwind and compiler-support routines; it is distinct from the
C++ `libstdc++` runtime.

### Runtime names and versions

The `.1` in `libgcc_s.so.1` identifies the ELF SONAME/ABI family: it does **not**
mean GCC 1, package version 1 or a complete ABI inventory. The installed package
version, compiler build provenance and exported `GCC_*` symbol-version labels
are different identifiers. GCC's [ABI/versioning history](https://gcc.gnu.org/onlinedocs/libstdc++/manual/abi.html)
shows the same SONAME across compiler releases and cumulative version labels;
`GCC_4.2.0` was introduced with GCC 4.2. That history is not a universal package
version rule for vendor builds/backports or every architecture.
For the full upstream version table and scoped architecture evidence, see the
maintained [GCC runtime ABI history](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/GCC-RUNTIME.md#upstream-namespace-history-and-x86-evidence).

GCC runtime packages are maintained and updated separately from glibc; there is
no one-to-one GCC-runtime/glibc/distro-version mapping. For a dated example,
[SUSE's SLES 12 SP5 Google image package changes, 2025-01-03](https://publiccloudimagechangeinfo.suse.com/google/sles-12-sp5-v20250103-x86-64/package_version_changes.html)
list `libgcc_s1` version `13.3.0+git8781`. This describes that image, **not every
SLES 12 SP5 installation** or a required deployment compiler version.

On a SUSE target, ordinary-user, read-only package queries are:

```sh
rpm -q libgcc_s1
rpm -ql libgcc_s1
```

These [RPM queries](https://rpm.org/docs/4.20.x/man/rpm.8) need no installation or
`sudo`; they show the installed package label and file list. They do not prove
which file the application loader selects or that it exports every required ABI.
Use the target distro's supported runtime package. Copying a build-host library
is not equivalent: that file may itself require a newer glibc or other libraries.

### Check the actual executable and target runtime

Read the final executable's architecture, interpreter, direct NEEDED libraries,
RPATH/RUNPATH, version needs and undefined dynamic symbols without executing it:

```sh
readelf --wide --file-header --program-headers --dynamic ./myapp
readelf --wide --version-info --dyn-syms ./myapp
```

Then inspect the **real runtime selected on the target**, using its actual path
(or a copy for read-only inspection):

```sh
readelf --wide --file-header --dynamic /path/to/target/libgcc_s.so.1
readelf --wide --version-info --dyn-syms /path/to/target/libgcc_s.so.1
```

Compare each required **symbol name + GNU version + supplying library** with a
defined target export, not just the largest `GCC_*` label or a version-node name.
Check ELF class/machine, the target loader's search paths/cache, RPATH/RUNPATH and
`LD_LIBRARY_PATH`; a compatible file somewhere on disk may not be selected.
Check the runtime's own NEEDED/version requirements and relevant transitive or
runtime-loaded libraries too. A glibc ceiling does not cap `GCC_*` requirements
or guarantee that libgcc is installed. Static inspection is separate from actual
target workload testing; do not run host `ldd` on foreign/untrusted executables.

**Provider implementation note:** generated providers model GCC 4.8.5’s link
interface ([producer source](https://github.com/rustcommons/linux-abi-tools/blob/b5eb64899fa5e5eed2c33c7ad3e42e5df945cadc/src/libgcc.rs)),
with 138 recorded definitions and version nodes through `GCC_4.8.0`. These link-only
functions trap; they are build inputs rather than real runtime implementations.
Ordinary users do not manage or copy these files for deployment. This describes
generated providers, not full sysroots, which use their supplied link inputs; it
is not an exact deployment compiler/package requirement. See the maintained
[provider guide](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/USING-PROVIDERS.md).

`cargo libc inspect --max-glibc` checks `GLIBC_*` requirements. Text/JSON list
NEEDED names and per-library versions including `GCC_*`, but do not enforce a GCC
floor, match target symbol exports or resolve dependency closure. JSON explicitly
reports `transitive_dependencies_checked: false` and `runtime_tested: false`.
The optional scanner’s glibc-version check skips `GCC_*`/`GLIBCXX_*`;
`--strict` and `--verbose` do not enable GCC validation. Local runner host-glibc
checks likewise do not validate GCC versions; the actual loader can still reject a missing/incompatible runtime.

### Bounded application example

The saved [Aero comparison](RELEASE-0.3.0.md#exact-consumer-comparison), run
`41378111334` on 2026-11-02, records **twelve** libgcc-owned unwind imports, with
maximum label `GCC_4.2.0` and maximum GLIBC requirement 2.18:

| Required GCC version label | Saved Aero imports from libgcc_s.so.1 |
| --- | --- |
| `GCC_3.0` | Ten `_Unwind_*` imports; exact names in the linked evidence below. |
| `GCC_3.3` | `_Unwind_Backtrace` |
| `GCC_4.2.0` | `_Unwind_GetIPInfo` |

These are symbol-version requirements, not package or compiler versions. The
[exact symbol/version pairs and inspection evidence](evals/2026-11-03-libgcc-deployment.md)
apply only to those binaries; they are not a universal cargo-libc guarantee or a
recommendation to install GCC 4.2. Builds, native dependencies and full-sysroot
choices can produce different requirements. No actual old-SLES qualification is
implied by the modern-host comparison.

For comparison, [cargo-zigbuild 0.23.4's filter](https://docs.rs/crate/cargo-zigbuild/0.23.4/source/src/zig/linker_args.rs)
rewrites `-lgcc_s` to `-lunwind`, and [Zig constructs its bundled target unwind runtime](https://codeberg.org/ziglang/zig/src/tag/0.17.0/src/libs/libunwind.zig).
This explains how that toolchain can link using its own runtime instead of a
separately supplied target GCC runtime; it is a mechanism-based explanation,
not a quotation of maintainer intent or a universal safety/libgcc-absence claim.
It does not change cargo-libc's current deployment prerequisites.

## Choosing a target

Name the release with a suffix, `--target x86_64-unknown-linux-gnu.2.28`, or with
`--glibc 2.28`. Releases 2.17 through 2.44 are supported. Choose the **oldest glibc
your users run** to avoid requiring newer glibc symbols. This does not establish
compatibility with every system using that release or a later one: dependencies,
kernel behavior and CPU requirements still need [target testing](#testing-tiers).

Or name a distribution. `--distro ID` sets the glibc release and the kernel floor
together:

| `--distro` | glibc | Kernel |
| --- | --- | --- |
| `rhel-7`, `centos-7` | 2.17 | 3.10 |
| `rhel-8` | 2.28 | 4.18 |
| `rhel-9` | 2.34 | 5.14 |
| `sles-12-sp5` | 2.22 | 4.12 |
| `sles-15-sp1` | 2.26 | 4.12 |

[linux-targets](https://github.com/rustcommons/linux-abi-tools/blob/main/crates/linux-targets/data/distros.tsv)
lists all the presets, including Debian, Ubuntu and Amazon Linux. `--distro` cannot
be combined with `--glibc`, a versioned `--target`, or `--kernel`.

Things to know:

- **2.34 is a step.** From 2.34, glibc's `crt1.o` references
  `__libc_start_main@GLIBC_2.34`, so every executable built for 2.34 or later needs
  glibc 2.34. If any of your users are below 2.34, target their release.
- **Common functions get new versions.** For example, `expf`/`powf` (2.27) and
  `exp`/`log`/`pow` (2.29) have newer defaults, so an older target gets the older
  versions automatically.
- **A program cannot use what its release lacks.** Calling, say, `memfd_create`
  (2.27) while targeting 2.17 fails at link time. That is the point: the error
  appears on your machine, not your users'.
- **Distributions patch glibc.** cargo-libc targets upstream GNU releases.
  [DISTRIBUTION-DIFFERENCES](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/DISTRIBUTION-DIFFERENCES.md)
  measures how CentOS 7's 2.17 differs.

## Providers

The **provider** for a release supplies everything needed to link for it:

- that release's headers and startup objects;
- link-only stubs of glibc's libraries;
- a `libgcc_s` stub.

cargo-libc prepares it for the selected release and input hash, then reuses a
matching cache entry. The hash includes the provider tool version: updating the
locked `libc-abi-tools` version can require fresh preparation. Old version-keyed
entries are not silently reused. Source mode uses embedded inputs but still needs
host GCC/native tools; container preparation may need source downloads and image
access. See [0.2.2 cache refresh](RELEASE-0.2.2.md#provider-cache-refresh).

Cargo-libc 0.7.0 and later require `libc-abi-tools 0.6.0`; immutable
cargo-libc 0.6.0 does not include it. Preparation writes complete immutable
generations and atomically selects one. `prepare --force` retains old returned
paths, so in-flight builds, explicit descriptors and saved plain-Cargo settings
can keep using their generation. A new automatic selection uses the current
generation; its paths enter Cargo's fingerprint and can cause rebuilding.
To switch saved settings, regenerate them with `cargo libc env`; a saved file
does not follow future cache selections automatically. Use returned paths rather
than constructing cache directories from input hashes.

Retained generations cost disk until explicit removal. Stop builds and other
cache operations before `provider remove` or manual deletion. No automatic GC,
reader leases, crash-durable transaction, distributed-filesystem or authenticated
cache guarantee is added. Host GCC startup files outside the generation remain
independently managed. New version keys still require fresh preparation; imported
old entries are not an automatic offline migration. See the
[adoption evidence](evals/2026-11-08-provider-cache-adoption.md) and producer
[cache contract](https://github.com/rustcommons/linux-abi-tools/blob/v0.6.0/docs/USING-PROVIDERS.md#cache-concurrency).

| Mode | How | When |
| --- | --- | --- |
| `source` (default) | Compiles glibc's startup sources, which are built into cargo-libc, with your GCC, then verifies every object against the qualified build. Offline, seconds. | Almost always. |
| `container` | Runs the same pinned container build CI qualifies (podman or docker; network; minutes). | When source mode refuses your GCC. |
| `prebuilt` | — | Not available yet (legal review). |

Choose a mode with `--provider-mode container` or `CARGO_LIBC_PROVIDER_MODE`, and
the GCC with `CARGO_LIBC_PROVIDER_GCC`. A refused provider is never replaced by
another mode behind your back.

Manage the cache (`$CARGO_LIBC_PROVIDER_DIR`, else `$CARGO_HOME/libc-providers`,
else `~/.cargo/libc-providers`) with
`cargo libc provider prepare|list|path|verify|export|import|remove`. The full
guide covers when to choose each mode and how to use providers on offline and
air-gapped machines:
[Using glibc providers](https://github.com/rustcommons/linux-abi-tools/blob/main/docs/USING-PROVIDERS.md).

**Your own sysroot or provider.** `--provider FILE` uses a provider descriptor you
prepared ([PROVIDER-CONTRACT](PROVIDER-CONTRACT.md)). `--sysroot DIR` with
`--gcc-runtime DIR` and `--glibc` uses a complete development sysroot from a target
system instead: its headers, startup files, `libc.so`, `libc_nonshared.a`, loader
and GCC runtime. With a sysroot, the selected release is a ceiling that the build is
checked against, not something cargo-libc enforces at link time. Prefer providers.

Provider descriptors and build inputs are trusted local configuration, not
authenticated SDKs. Only use trusted container images: the container runner
forwards `CARGO*` and `RUST*` environment variables, which can include registry
credentials. Do not expose secrets through test output or untrusted images.

## Clock linking

Starting with 0.3.0, ordinary references to `clock_gettime`,
`clock_getres`, `clock_settime`, `clock_nanosleep` and `clock_getcpuclockid`
select libc's GLIBC_2.17 defaults. There is no clock flag or opt-out. This changes
the older 2.17–2.29 profiles where putting librt first selected its older defaults.
Explicit legacy symbol versions remain available, and actual RT APIs such as
`timer_create` keep their selected target definitions. The profile does not add
`-lrt` or force a librt dependency on later glibc releases. It affects new target
links, not the behavior of `inspect` on an already-built artifact.

The producer validates the selected target libc/librt and caches a read-only RT
copy with just those five aliases made nondefault. Target links search this
overlay first. Original provider/sysroot files, symbol names and code stay
unchanged. The helper does not reorder libraries, groups or linker state, change
the unwinder/libgcc_s policy, or force as-needed. For example, `--no-as-needed`
can retain librt in DT_NEEDED while clocks' version-needed owner is libc.

Automatic source/container providers and explicit v1 providers use their selected
stub paths. Full sysroots require actual target ELFs discovered with the chosen
Clang/GCC configuration and contained in that sysroot; an escaping symlink or
unresolved library is an error, with no host fallback. A direct RT ELF argument
whose canonical path matches the originally selected librt is replaced with the
overlay at the same position, including `-Wl` and `-Xlinker` forwarding. A
different RT DSO is refused even if its filename resembles the selected one.
Other valid target DSOs may omit SONAME, and unrelated caller paths retain their
OS-string spelling. Named inputs (`-lfoo`, exact-name and supported forwarded or
separate forms) are checked against the completed Clang link command, including
provider/GCC search paths, implicit C libraries and static/dynamic push/pop state.
Ordinary provable ELF/archive dependencies stay usable. A named input found only
through an unverified linker-built-in fallback is refused; supply its target
ELF/archive path or an explicit search directory instead of guessing a host path.

Opaque linker-input scripts are detected by format, not extension, including
scripts selected through `-l`. Bounded standard libc/libm/GCC wrapper forms using
`INPUT`, `GROUP`, `AS_NEEDED` and the target `OUTPUT_FORMAT` are checked without
rewriting them; their selected leaves must not introduce an unprofiled RT DSO.
This preserves normal full-sysroot C/Rust links. Unknown script commands and
response files remain unsupported and refuse rather than bypass the policy.
The classifier is bounded to 64 MiB per ELF input and does not certify the full
runtime dependency closure.
GNU section-placement flags (`-Ttext`, `-Tdata`, `-Tbss`, `-Ttext-segment`)
retain their assigned or separate operands; they are not treated as scripts.
This does not extend static-runtime support or make link stubs usable at runtime.

The overlay supplies `librt.so` and `librt.so.1` with cache metadata. It does not
add a runtime search path or install a replacement into the target system: the output
retains the target's ordinary SONAME/version requirements. Source providers still
require the target system's real runtime libraries when the program runs.
Container preparation and container execution are different operations; using a
container runner does not rebuild or change the selected link profile.

Regenerate saved shell/TOML configuration with `cargo libc env` after upgrading.
Its private derived paths and content identity belong to the selected target,
not user policy switches. The profile ID and both original library hashes enter
Cargo's fingerprint so the upgrade relinks in an existing target directory;
other SDK files are not thereby fully content-hashed. The derived cache is keyed
by that policy and the actual libc/RT bytes, separately from provider preparation.
A changed, missing or mismatched exported identity is an error; regenerate the
configuration instead of editing its private fields. Existing provider caches
still have their version-keyed preparation behavior described above. No automatic
old-cache import or offline migration is promised. See the
[0.3.0 release record](RELEASE-0.3.0.md) for exact tested refs, publication evidence
and coverage limits.

## Commands

The Cargo commands (`build`, `check`, `clippy`, `doc`, `rustc`, `test`, `run` and
`install`) and `env` take a versioned `--target`, `--glibc`, or `--distro`.
Optional build settings include `--provider-mode`, `--provider`, `--sysroot` with
`--gcc-runtime`, `--cc` and `--ld`. `inspect`, `provider` and `doctor` have the
selection rules described below.

For Cargo commands, arguments after `--` go to Cargo. A few are refused because
cargo-libc controls them: `--target`, `--config`, `--message-format`, and
`+toolchain`. `--dry-run` probes the build inputs and prints the Cargo command
without building; it can still prepare a provider. Use separate option values
(`--glibc 2.17`, not `--glibc=2.17`). `cargo libc --help` lists the options, and
`cargo libc --version` prints the installed version.

### build

```sh
cargo libc build --target x86_64-unknown-linux-gnu.2.28 --kernel 4.18 \
  --artifact target/x86_64-unknown-linux-gnu/release/myapp -- --release --bin myapp
```

`--artifact` names the executable to check. It must be one this Cargo invocation
built or found fresh, so a stale file cannot pass. The check covers:

- the executable's `GLIBC_*` requirements;
- its loader;
- that no runtime search path points into the build sysroot.

`--distro` or `--kernel` adds the tier 1 scan. `--strict` makes scan warnings fail.

### check, clippy, doc, rustc

```sh
cargo libc check  --target x86_64-unknown-linux-gnu.2.17 -- --workspace --all-targets
cargo libc clippy --target x86_64-unknown-linux-gnu.2.17 -- --all-targets -- -D warnings
cargo libc doc    --target x86_64-unknown-linux-gnu.2.17 -- --no-deps
cargo libc rustc  --target x86_64-unknown-linux-gnu.2.17 -- --bin myapp -- -C opt-level=1
```

These commands run the Cargo command with the same target settings as `build`, so
Cargo's cache is shared with later builds. `clippy` and `rustc` pass arguments after
their own second `--` to clippy or rustc. Arguments there that name a target,
linker, link arguments or relocation model are refused. Nothing is checked:
`check`, `clippy` and `doc` do not link, and for `rustc` you run `inspect` on what
it built.

### test, run

```sh
cargo libc test --distro rhel-8 --runner local -- --release
cargo libc test --distro sles-12-sp5 --runner container -- --release -- --nocapture
cargo libc run  --target x86_64-unknown-linux-gnu.2.17 --kernel 3.10 -- --bin myapp -- ARGS
```

As with Cargo, arguments after a second `--` go to the test harness or the program.

Cargo runs every target binary through `libc-runner`: unit and integration tests,
doctests, and `cargo run`'s program. For each binary it:

1. refuses it if it needs a newer glibc than the target;
2. on your machine's own glibc (no runner, or `--runner local`), refuses it if your
   machine's libraries lack a version it needs. This happens when the target is
   newer than your machine, for example a 2.41 target on a 2.39 host. Use an older
   target, or `--runner container` with a newer image;
3. runs it under the kernel simulation, when `--distro` or `--kernel` is given.

| Runner | Chosen by | Userland | Needs |
| --- | --- | --- | --- |
| `local` | `--runner local`, or `--kernel` without an image | Your machine's | Linux; no root |
| `container` | `--runner container`, `--image IMAGE`, or a `--distro` preset | The image's | podman or docker, with crun 1.28 or later (`KERNEL_ABI_ENGINE_ARGS="--runtime /path/to/crun"`) |

`--runner` and `--image` require a kernel floor (`--distro` or `--kernel`).
Without a floor, binaries run on the host after the glibc checks. See
[doctor](#provider-doctor) to check runner availability and build inputs.

### install

```sh
cargo libc install --target x86_64-unknown-linux-gnu.2.17 --kernel 3.10 -- ripgrep --locked
```

`cargo install` with the target settings. Every executable it built gets the
`build` check, and the scan with `--distro`/`--kernel`. Cargo installs before the
check runs, so a failing executable is already installed: the command exits with
2, and you should remove it.

### inspect

```sh
cargo libc inspect ./myapp --max-glibc 2.22
cargo libc inspect ./myapp --distro sles-12-sp5 --strict --json
```

`inspect` reads any x86_64 ELF file directly, without running tools. It reports:

- the interpreter;
- `DT_NEEDED`, RPATH and RUNPATH;
- version requirements per library;
- whether any `GLIBC_*` requirement exceeds `--max-glibc`;
- direct glibc symbol/version [baseline evidence](#symbol-evidence-080)
  when a baseline is selected.

`--distro`/`--kernel`/`--scan` add the tier 1 scan, and `--json` produces
machine-readable output. `--strict` also fails on scan warnings; `--verbose`
includes informational scan findings. `--scan` enables scanning without a kernel
floor, using `--max-glibc` if supplied.

`GLIBCXX_*`, `CXXABI_*` and `GCC_*` requirements are listed, but they are not glibc
and are not checked against the ceiling. No target GCC symbol availability or
dependency closure is validated; see [deployment checks](#deployment-runtime-prerequisites).

### Symbol evidence (0.8.0)

With `--max-glibc` (or a glibc floor selected by `--distro`), `inspect` also
compares recorded public glibc symbol/version pairs against that exact release's
bundled ABI lists. Post-build verification uses the same check. An incompatible
pair reports the symbol, version, recorded library owner and ABI-list path, with
the baseline release and a SHA-256 of the canonical snapshot TSV as evidence.
For example, `memfd_create@GLIBC_2.27` from `libc.so.6` fails a 2.17 baseline.
A symbol absent from the baseline also fails even if its version node is old
enough. A weak symbol's absence is optional; a weak version node does not make
a strong symbol optional. Existing version-node checks remain separate.

For managed `cargo libc build`, a successful link whose artifact has rejected
symbol pairs gets a second, diagnostic-only GNU ld.bfd link while rustc's inputs
still exist. It uses `--trace-symbol` and a disposable output, preserving the
real artifact and link result. The trace is associated with that artifact's
SHA-256 for this invocation, then removed after verification. Reports name an
originating object/archive member when the trace has exactly one referring
input. Cargo-style `lib<crate>-<16-hex-hash>.rlib(member.o)` and
`<crate>-<16-hex-hash>.<cgu>.rcgu.o` names additionally supply the crate name;
this is a filename mapping, not authenticated package identity.

`inspect` has no link step and keeps both origins `unknown`. Fresh Cargo outputs
that were not relinked, response-file command lines, non-ld.bfd linkers, failed
diagnostic relinks, whitespace/ambiguous paths, multiple referring objects or
unrecognized filenames also retain `unknown` for the unavailable evidence.
The diagnostic relink is best effort and does not replace the real link's result.
LLD remains unqualified. Post-build reports additionally fingerprint the selected
provider descriptor and identify its sysroot and release. `inspect` has no
selected provider, so that field is null. ABI-list evidence is not proof of
which runtime library the loader will select.

Review the dependency/native object introducing the interface, build it against
the selected baseline, consider a supported older API or dependency release,
or explicitly raise the baseline if deployment policy permits. No code or
symbol versions are rewritten automatically.

JSON adds `glibc_symbol_check` with `schema_version: 1`, preserving existing
fields and types. Its `status` is `not_requested`, `pass`, `fail` or `unknown`;
`diagnostics` identifies rejected, optional-absent or unsupported pairs, and
`alternatives` contains review suggestions. `provider_evidence` records the
bundled snapshot source, target, release and `snapshot_tsv_sha256` (SHA-256 of
`Snapshot::to_tsv(None)` UTF-8 bytes). Each diagnostic has `symbol`, `version`,
`library`, `required`, `version_need_weak`, `reason`, `abilist`, `object` and
`crate`. Schema version 1 is retained: origin fields now contain traced values
when available and otherwise retain `unknown`. Consumers should tolerate added JSON fields. A newly proven missing
mandatory pair now returns **2** even when `direct_glibc_requirement_check`
(the pre-existing version-node result) is `pass`. This is a new refusal under
the release policy and is the reason for the 0.8.0 minor version bump.

An unsupported or incomplete symbol inventory reports `unknown`, never inferred
absence or a successful comparison. It does not by itself change the exit
status: independently validated version-node failures still return 2. Without
a baseline the symbol check is `not_requested`. Unversioned imports, libraries
outside the eight tracked public glibc libraries, transitive dependencies,
plugins and runtime behavior are not validated. This remains tier 1 inspection,
not runtime qualification.

### env

`env` prints shell exports (`--format sh`, the default) or Cargo configuration
(`--format cargo`). See [Plain Cargo and CI](#plain-cargo-and-ci) for both workflows.
It accepts `--kernel`, `--runner` and `--image` to configure `libc-runner` too.

### provider, doctor

`cargo libc provider ...` manages the provider cache ([Providers](#providers)).
`cargo libc doctor` probes build inputs and reports the compiler, linker, header
version and startup files:

```sh
cargo libc doctor --glibc 2.17
cargo libc doctor --distro rhel-7 --runner local
cargo libc doctor --distro rhel-7 --provider-mode source --runner local
```

The first command prepares or reuses the automatic provider and checks its build
inputs. The second checks runners only. With `--distro` or `--kernel`, add an
explicit `--provider-mode`, `--provider`, or `--sysroot` with `--gcc-runtime` to
check build inputs as well, as in the third command. With `--kernel` rather than
`--distro`, also select glibc with `--glibc` or a versioned `--target`. A runner
check starts processes under the filters and may pull a container image; it exits
with 2 if the selected runner is unusable.

## C dependencies

C compiled by build scripts through the [`cc`](https://crates.io/crates/cc) crate,
or by CMake through the [`cmake`](https://crates.io/crates/cmake) crate, is built
for the target automatically:

- **It sees the target's headers.** Under `_GNU_SOURCE`, glibc 2.38's headers turn
  `strtol` into `__isoc23_strtol@GLIBC_2.38`. Built for 2.17, the same code keeps
  `strtol@GLIBC_2.2.5`.
- **It links against the target.** CMake's configure checks, such as
  `check_function_exists(memfd_create)`, find only what the target release defines.
- **Host code stays native.** Build scripts and procedural macros run on your
  machine, so their C code keeps your compiler (`HOST_CC`, else `CC`, else `cc`).
- **Your flags still apply.** `CFLAGS` and the flags a build script sets pass
  through; cargo-libc's target settings come after them.

The limits:

- **C only.** C++ for the target is refused, because providers have no target C++
  runtime. A CMake project must declare `project(NAME C)`.
- **No static linking.** `-static` is refused, because there is no static glibc.
- **No host libraries.** pkg-config and libraries installed on your machine are not
  configured for the target. Their headers and glibc needs are your machine's, so
  build such dependencies from source with `cc` or CMake instead.
- **Two variables are reserved.** cargo-libc sets `CC_x86_64-unknown-linux-gnu`
  and `CXX_x86_64-unknown-linux-gnu`, and refuses to run if you set them.

## Testing tiers

cargo-libc offers three levels of evidence. Each is stronger than the one before.

1. **Tier 1, the scan** (`build`/`inspect` with `--distro` or `--kernel`). This is
   **the least reliable tier.** It reads the binary:
   - exactly: `GLIBC_*` requirements, `DT_RELR`, and imported syscall wrappers
     such as `statx` and `getrandom`;
   - heuristically: constant `syscall()` numbers and `madvise` advice.

   It cannot see syscalls inside glibc, values computed at run time, `dlopen`, or
   whether a fallback works. Rust's standard library, for example, tries `statx`
   and falls back on old kernels, so a `statx` finding is normal. Warnings fail
   only with `--strict`.
2. **Tier 2, simulation** (`test`/`run` with `--distro` or `--kernel`). This
   catches what your tests execute: a syscall the target kernel lacks returns
   `ENOSYS`, and unknown `madvise` advice returns `EINVAL`. It simulates only
   syscall availability and `madvise`. The local runner keeps your machine's
   libraries.
3. **Tier 3, a real target.** Run the program on a real system at your minimums,
   such as a RHEL 7 VM. Only this tier supplies real old-system qualification;
   cargo-libc does not do it for you. These environments are currently unavailable
   to the project. This deferred coverage gap does not block ordinary cargo-libc
   releases under the [release policy](RELEASING.md#validation-and-deferred-qualification).

Cargo command setup diagnostics go to stderr, including the human command and
probe lines printed by `--dry-run`. For `run` and `test`, stdout is
reserved for Cargo and the executed program/test harness, so redirecting program
JSON does not include cargo-libc's setup lines. Child exit statuses are preserved;
child output and errors retain the child's own handling. Explicit output commands
such as `inspect`, `env`, `doctor` and `provider` retain their stdout output.

## Plain Cargo and CI

`cargo libc env` prints the settings so that plain Cargo builds the same way. This
is useful in CI scripts or for tools that call Cargo themselves. The versioned
suffix in `x86_64-unknown-linux-gnu.2.17` is **cargo-libc syntax**, not a stock
Cargo target. Plain Cargo uses the unsuffixed `x86_64-unknown-linux-gnu` target
together with the exported settings or generated configuration.

Choose one of the following methods. Shell exports can be scoped to a subshell
so they do not affect later cargo-libc commands:

```sh
(
  eval "$(cargo libc env --target x86_64-unknown-linux-gnu.2.17 --kernel 3.10)"
  cargo build --target x86_64-unknown-linux-gnu --release
  cargo test  --target x86_64-unknown-linux-gnu        # through libc-runner
)
cargo libc inspect target/x86_64-unknown-linux-gnu/release/myapp --max-glibc 2.17
```

Alternatively, from a shell without those exports, write a Cargo configuration
file:

```sh
cargo libc env --target x86_64-unknown-linux-gnu.2.17 --format cargo > glibc-2.17.toml
cargo build --target x86_64-unknown-linux-gnu --config glibc-2.17.toml --release
cargo libc inspect target/x86_64-unknown-linux-gnu/release/myapp --max-glibc 2.17
```

The settings are:

- the target's rustflags: the linker helper, the provider's paths, and a
  configuration cfg;
- rustdoc flags;
- the `libc-runner` test runner;
- the C compiler wrappers.

The target configuration also carries the derived clock profile's private paths
and content identity. Both formats apply the same five-function linking default;
do not copy only selected exports from an older configuration. Regenerate the
whole output after updating the tool, provider or selected libc/RT inputs.

Things to keep in mind:

- **Always pass `--target x86_64-unknown-linux-gnu`.** Without it, build scripts
  and procedural macros would get the target settings too.
- **Saved settings refuse missing or conflicting managed flags.** `libc-rustc`
  guards compiler calls; `RUSTFLAGS`/`CARGO_ENCODED_RUSTFLAGS` replacement fails
  with guidance to unset the override or use `cargo libc build` for merging.
  Add permitted flags to the target table instead. Generated settings reserve
  both compiler-wrapper settings and preserve existing user-wrapper chains; do
  not replace or disable the guards.
  Regenerate old saved settings to get this protection.
- **Plain Cargo does not run cargo-libc's post-build inspection.** The provider
  still constrains linking, but inspect each output separately. Add `--kernel` or
  `--distro` to `inspect` for a tier 1 scan.
- **The output is for this machine.** It holds absolute paths, so regenerate it
  on each machine or CI runner and after updating cargo-libc or a provider; do
  not commit generated configuration as portable project settings. `--format sh`
  refuses paths that contain whitespace; use `--format cargo` for those paths.
- **Start with a clean target environment when switching formats.** Previously
  exported target settings can take priority over a Cargo configuration file.
  Regenerate the complete chosen format in a fresh shell rather than mixing old
  private fields with a new file.

A GitHub Actions job on `ubuntu-24.04`, which has GCC, Clang and binutils:

```yaml
- run: cargo install cargo-libc --locked
- run: cargo libc build --target x86_64-unknown-linux-gnu.2.17 --kernel 3.10
         --artifact target/x86_64-unknown-linux-gnu/release/myapp -- --release --locked
- run: cargo libc test --target x86_64-unknown-linux-gnu.2.17 --kernel 3.10 --runner local -- --locked
```

## Python extensions (maturin)

A Rust extension module for Python, such as one built with
[PyO3](https://pyo3.rs) and [maturin](https://www.maturin.rs), is a shared library
that Python loads. cargo-libc 0.1.1 or later links it for an older glibc the same way
as an executable. Build and test the wheel for the target systems you support.
maturin calls Cargo itself, so this uses [`cargo libc env`](#plain-cargo-and-ci).

### How it works

- **The extension's glibc requirements come from the provider.** It links against
  the stubs of the release you choose, so the extension requires no `GLIBC_*`
  version newer than that release.
- **libpython is not linked.** maturin builds PyO3 as an extension module, and
  Python supplies its own symbols when it loads the extension. The provider needs
  nothing from Python.
- **The wheel tag is maturin's.** `--compatibility manylinux_2_NN` makes maturin
  audit the extension against that [manylinux](https://github.com/pypa/manylinux)
  policy and tag the wheel with it. pip uses that tag when selecting wheels;
  it is not evidence that the wheel works on every matching system. Python ABI, architecture, dependent libraries
  and actual runtime behavior still need checks. The audit checks allowed library
  dependencies against the selected policy.
- **Python's version is separate.** The wheel needs a CPython its tag accepts, for
  example 3.10 or later for an `abi3-py310` wheel. Old distributions often ship an
  older Python, so the target machine may need a newer CPython installed alongside.

### Steps

1. Install cargo-libc and maturin on an x86_64 Linux build machine with Clang, GCC
   and binutils (see [Install](#install)). A Python 3 interpreter that can build
   your extension must be on `PATH`. For an `abi3` extension any supported version
   works.
2. Set the target settings in the shell, for the oldest glibc you support:

   ```sh
   eval "$(cargo libc env --target x86_64-unknown-linux-gnu.2.17)"
   ```

3. Build the wheel, from the directory with `pyproject.toml`:

   ```sh
   maturin build --release --target x86_64-unknown-linux-gnu \
     --compatibility manylinux_2_17 --out dist
   ```

   - **`--target x86_64-unknown-linux-gnu` is required.** Without it, build
     scripts (PyO3's among them) and procedural macros would be built with the target
     settings too.
   - **Use `--compatibility manylinux_2_NN` with the same release.** For glibc 2.17
     the wheel is tagged `manylinux_2_17_x86_64.manylinux2014_x86_64`. maturin knows
     policies only up to a release (glibc 2.42 for maturin 1.15). For a newer target,
     pass `--auditwheel skip` as well, and rely on step 4.
   - **Do not add `--zig`.** It is maturin's own way of targeting an older glibc,
     and the settings from step 2 already do that.
4. Check the extension inside the wheel:

   ```sh
   python3 -m zipfile -e dist/*.whl dist/check
   cargo libc inspect dist/check/PACKAGE/*.so --max-glibc 2.17
   cargo libc inspect dist/check/PACKAGE/*.so --distro centos-7    # tier 1 scan
   ```

5. Test on the old glibc. The manylinux images are old distributions with every
   supported CPython under `/opt/python`. `quay.io/pypa/manylinux2014_x86_64` is
   CentOS 7 with glibc 2.17, and `quay.io/pypa/manylinux_2_28_x86_64` is AlmaLinux 8
   with glibc 2.28:

   ```sh
   podman run --rm -v "$PWD:/src:ro" quay.io/pypa/manylinux2014_x86_64 bash -c '
     /opt/python/cp310-cp310/bin/python -m venv /v && . /v/bin/activate
     pip install /src/dist/*.whl pytest && cd /src && python -m pytest tests'
   ```

   Make sure the tests import the installed wheel, not your source tree. If your
   pytest configuration adds the source directory to `sys.path`, override that, for
   example with `-o pythonpath=`, or copy only the tests.
6. Optionally, simulate the target kernel too (tier 2). `kernel-seccomp` from
   [kernel-abi-tools](https://crates.io/crates/kernel-abi-tools) runs any command
   under the target kernel's syscall table. Build it for glibc 2.17 so it runs inside
   the image, and run the tests under it there. Run `cargo libc install` in a fresh
   shell without the exports from step 2:

   ```sh
   cargo libc install --target x86_64-unknown-linux-gnu.2.17 -- kernel-abi-tools --locked --root ks
   # inside the container, with ks/bin mounted at /ks:
   /ks/kernel-seccomp run --distro centos-7 --runner local -- python -m pytest tests
   ```

The container shares your machine's kernel. Both steps 5 and 6 are evidence, not
real old-system qualification: that requires a real target system,
[tier 3](#testing-tiers). This deferred gap does not block ordinary releases under
the [release policy](RELEASING.md#validation-and-deferred-qualification).

### Things to know

- **Building from source on the target bypasses all of this.** If pip builds the
  sdist on the target, it uses that machine's toolchain. Publish wheels.
- **The source tree's own `.so` can hide problems.** `maturin develop` and editable
  installs build for your machine, not the target.
- **C dependencies work as described in [C dependencies](#c-dependencies)**,
  including the C-only and no-host-libraries limits.
- **Extensions that link libpython are not supported.** Build PyO3 as an extension
  module, which maturin does by default.

## Troubleshooting

| Message | Cause and fix |
| --- | --- |
| `Rust flag ... conflicts with cargo-libc` | Remove the named override; choose the target/provider and `--cc`/`--ld` through cargo-libc options. See [flag precedence](#flag-precedence-unreleased). |
| `RUSTDOCFLAGS is already set` (or `CARGO_ENCODED_RUSTDOCFLAGS`) | Unset the rustdoc override for managed `test`/`doc`. |
| `CC_x86_64-unknown-linux-gnu is already set` | Unset it. Your `CC`/`HOST_CC` stays in use for host code. |
| `undefined reference to 'memfd_create'` (or another function) | The function is newer than your target. Raise the target, or avoid the function, for example by calling it through `libc::syscall`. |
| `GCC N built objects that differ from the qualified container build ... use --mode container` | Your GCC builds a startup object differently from the qualified build; the details file it names lists the differences. In cargo-libc, use `--provider-mode container`, or set `CARGO_LIBC_PROVIDER_GCC` to a GCC from 11 to 16. |
| `the host's libraries lack libc.so.6 GLIBC_2.41` from `test`/`run` | The target is newer than your machine. Use an older target, or `--runner container` with an image that has that glibc. |
| `--cc must be a Clang driver supporting --gcc-install-dir` | Install a newer Clang and pass `--cc /usr/bin/clang-NN`. |
| `C++ for the target is not supported yet` | A build script compiles C++ for the target. Only C is supported. |
| `was not reported as an executable by this Cargo invocation` | `--artifact` names a file this build did not produce. Check the path, profile and `--target-dir`. |
| Container runner: `statx` blocked while starting | The runtime calls syscalls the old kernel lacks. Use crun 1.28 or later via `KERNEL_ABI_ENGINE_ARGS`. |

`cargo libc doctor` with the same options shows which compiler, linker, headers and
startup files are being used.

## Limits

- **Platform.** It targets x86_64 Linux and glibc 2.17–2.44, and builds dynamically
  linked executables and shared libraries (`cdylib`), such as Python extensions. It has no other architectures and no other C libraries yet.
- **What is checked.** Checks cover the executable or library itself, not the
  shared libraries it loads, `dlopen`, C++ runtime versions, or CPU instructions.
- **Dependencies.** C dependencies are supported, but C++, pkg-config and host
  system libraries are not.
- **Release status.** This is an early release (0.2). It does not replace testing on a
  real target (tier 3).

## Security updates

See the [December 2026 glibc advisory assessment](security/2026-12-glibc-advisories.md)
for dated verdicts, user actions and the bounded OpenSSL dependency check.

Programs built with cargo-libc are dynamically linked; static glibc linking is
refused. They use the target system's glibc at run time. Security fixes in that
shared glibc arrive by updating the distribution's glibc packages, without
rebuilding the program.

The only glibc code embedded in the program comes from the startup objects and
`libc_nonshared.a` (plus the separate `libpthread_nonshared.a` for glibc releases
before 2.28). These embedded parts do not change when the target system's glibc
is updated.

[glibc-provider](https://github.com/rustcommons/glibc-provider) runs a weekly
check of glibc's official security advisories against exactly those embedded
files and will announce any advisory that affects them. Such a fix may require
updated build inputs and a rebuild. This check does not cover other dependencies
or extend cargo-libc's [compatibility checks and limits](#limits).

## How the build is controlled

cargo-libc always runs Cargo with an explicit `--target x86_64-unknown-linux-gnu`
and the target's flags in `CARGO_ENCODED_RUSTFLAGS`. Those flags apply to target
code only, so build scripts and procedural macros are built and linked natively.
The target linker is set with `-C linker=libc-linker` in those flags rather than
`CARGO_TARGET_*_LINKER`: on same-triple builds, Cargo can apply that setting to
host artifacts too.

The `libc-linker` helper runs the Clang driver with rustc's arguments.

- **With a provider,** it links executables with `-nostdlib -no-pie` and supplies the
  inputs explicitly:
  - the provider's `crt1.o` and `crti.o`, and GCC's `crtbegin.o`;
  - rustc's objects and libraries;
  - the provider's stubs (`-L`) and `libgcc_s` stub;
  - the nonshared archives, `crtend.o` and `crtn.o`;
  - `--dynamic-linker=/lib64/ld-linux-x86-64.so.2`.

  A shared library (a `cdylib`, such as a Python extension) gets the same inputs
  without `crt1.o` and the loader, and with `crtbeginS.o`/`crtendS.o`.
- **With `--sysroot`,** it adds:

  ```text
  --target=x86_64-unknown-linux-gnu
  --sysroot=<target filesystem>
  --gcc-install-dir=<target GCC runtime directory>
  --rtlib=libgcc
  -fuse-ld=<host linker executable>
  ```

The target flags also do four things:

- select the GCC-style linker interface;
- disable Rust's automatic LLD;
- choose the baseline `x86-64` CPU;
- carry a configuration cfg that changes Cargo's fingerprints when the selection
  changes.

That cfg is not an integrity check, so **changing a provider or sysroot in place
needs a clean build or a new `--target-dir`.**

cargo-libc merges resolved user Rust flags as described below. It still refuses
nonempty `RUSTDOCFLAGS`/`CARGO_ENCODED_RUSTDOCFLAGS` for `test`/`doc`, and the
target's `CC`/`CXX`. Managed `test`/`doc` supply the merged target Rust flags to
rustdoc as well; independent rustdoc-flag merging is outside F13.
It also refuses Cargo arguments that change the target, configuration or message
format. Ambient C include and library search variables are removed from Clang's
environment. That is hygiene, not a sandbox: build scripts and explicit link
arguments can still add files.

## Flag precedence (Unreleased)

Managed `build`, `check`, `clippy`, `doc`, `rustc`, `install`, `test` and `run`
ask Cargo to resolve the user's target flags, validate them, and append the
managed flags. User order is preserved. The complete list is passed through
`CARGO_ENCODED_RUSTFLAGS`, so Cargo fingerprints both user flags and the provider
identity. Nothing is installed automatically.

Cargo selects the first applicable source in this table; lower rows are not
additional flag lists. This follows the [Cargo configuration reference](https://doc.rust-lang.org/cargo/reference/config.html#buildrustflags).

| Priority | Source | Resolution |
| --- | --- | --- |
| 1 | `CARGO_ENCODED_RUSTFLAGS` | Unit-separator-delimited arguments; even an empty value wins. Spaces inside an argument are preserved. |
| 2 | `RUSTFLAGS` | Whitespace-separated arguments; shell quoting inside the value does not group arguments. |
| 3 | Matching `target.<triple>.rustflags` and `target.'cfg(...)'.rustflags` | Cargo combines tuple and matching cfg flags. `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS` participates in the tuple entry. |
| 4 | `build.rustflags` | Fallback when there are no matching target flags; `CARGO_BUILD_RUSTFLAGS` participates here. |

Except for `install`, Cargo reads `.cargo/config.toml` in the invocation directory and its ancestors,
then `CARGO_HOME` (normally `~/.cargo`). Closer settings take precedence. Arrays
concatenate with closer items later; array-valued config environment entries
append after file entries rather than discarding them. Rustflag config
environment values also append to file strings. Between files, closer strings
replace lower-priority strings; mixing strings with arrays can be a Cargo
configuration error. Legacy `.cargo/config` wins over `config.toml` when both exist. Invoking
Cargo at a workspace root does not read member-directory configs. Cargo itself
performs TOML, cfg matching and merging; cargo-libc does not maintain a partial
TOML parser. `[env] RUSTFLAGS` is a child-process environment setting, not another
Cargo flag-resolution source.

[Install discovery](https://doc.rust-lang.org/cargo/commands/cargo-install.html#configuration-discovery)
starts at the source directory for `--path`, and at `CARGO_HOME` alone for registry
or Git installs. The resolver follows that distinction; registry/Git probes refuse
if an ancestor `.cargo` config above their temporary directory would contaminate
home-only discovery, with guidance to select a local `--path` source instead.

The resolver uses an empty, dependency-free temporary crate from the same working
directory, offline, with the selected Cargo/compiler configuration. It queries
compiler target information but intercepts compilation of that probe. It verifies
the query layout before extracting flags; an unfamiliar Cargo layout fails with
a diagnostic instead of guessing. Configured compiler wrappers remain active in
the real build; they are trusted tools and must not secretly replace the checked
flags. The probes temporarily bypass those wrappers and do not run project build
scripts. Non-UTF-8 flag arguments and reserved separators are refused.

Permitted examples include `--cfg app_feature`, `-C opt-level=2`, lint controls,
`-L native=...` and `-C link-arg=-Wl,--as-needed`. The fixed CPU remains `x86-64`;
feature reductions outside its mandatory SSE/SSE2/FXSR features and `-crt-static`
are allowed. Enabling features outside that baseline, changing the compiler
sysroot/target/linker (including target linker config/environment), static glibc, replacing startup/default inputs or the
loader, opaque link response files/scripts, and overriding the private profile cfg are refused. Explicit PIE or
non-static relocation settings are also refused for non-PIE providers; full
sysroots retain their existing relocation behavior. The diagnostic names the
flag and explains which cargo-libc option to use instead. Flags passed after
`cargo libc rustc ... -- ... --` or `clippy` use the same conflict checks.

An explicit `--target` keeps both user and managed flags off host build scripts
and proc macros, even on a same-triple host. Build-script *environment* cfgs still
describe the target, as Cargo normally does. This preserves F12.

Generated plain-Cargo settings use Cargo's target-flag merging, plus `libc-rustc`
compiler guards. The `--format cargo` TOML `[env]` table retains string values for
every entry, including the private guard/wrapper entries. Consumers may use that
table as a string environment map; plain Cargo also needs the generated target
and build tables. Cargo's ordinary environment precedence applies: existing shell
values win over these string entries. Use a fresh shell when changing formats;
do not mix old private exports with a new saved configuration.

A higher-priority global override that loses the managed list,
or an additive conflicting target flag, fails before target compilation. Both
compiler-wrapper settings are reserved by saved configuration. Existing wrappers
are detected through Cargo (environment overrides `build.rustc-wrapper` /
`build.rustc-workspace-wrapper` in its config chain), resolved to installed
absolute executable paths, and saved as `CARGO_LIBC_NEXT_RUSTC_WRAPPER` and
`CARGO_LIBC_NEXT_RUSTC_WORKSPACE_WRAPPER`. The outer guard checks flags, then
user general wrapper → user workspace wrapper → compiler preserves Cargo's
nesting. Cargo selects the workspace part only for workspace members. Non-workspace
dependencies never receive the user's workspace wrapper. Managed commands keep
Cargo's original wrappers active in the real build after the flag probe.

Wrapper discovery makes controlled, failed Cargo `-vV` queries with a missing
probe compiler, one wrapper at a time. User wrappers can run for those version
queries, but no source compilation or build scripts run. Only an exact bounded
Cargo command header is accepted; unfamiliar layouts, missing/non-executable or
recursive wrappers, and ambiguous executable/argument settings refuse generation
with the wrapper option and a repair command. Use a script for wrapper arguments.

A separate `libc-rustc-workspace` helper keeps the roles unambiguous. A retained
copy in `CARGO_HOME/libc-rustc-guards` identifies the recorded chain and helper
content, so changing workspace wrappers also invalidates cached host build
scripts/proc macros. Keep that cache while saved settings use it; regenerate if
it is cleared. Copies are checked against their exact chain and executable;
they are cache artifacts of installed helpers, not downloaded tools.

An environment `RUSTC_WRAPPER` / `RUSTC_WORKSPACE_WRAPPER` override (even empty),
or their `CARGO_BUILD_*` counterparts, overrides a TOML guard. The guard must
remain outside user caches, and its workspace identity must stay visible to
Cargo. `--format cargo` refuses that case; use
`cargo libc env --format sh` to record the user's wrapper and export the guards
automatically. Configured wrappers in the Cargo config chain work with TOML
output. Regenerate when changing wrappers, rather than replacing the generated
guards or editing the private next-wrapper variables. Plain Cargo has no
post-build verification: continue to inspect its output separately. Managed
commands accept user flags from the table; do not mix their configuration with
an already generated managed target table.

## Reference

**Exit codes.**

- **`build`:** Cargo's exit code if Cargo fails, 2 if the check or scan fails,
  and 1 for configuration errors.
- **`install`:** the same as `build`, for every executable it built.
- **`inspect`:** 0 if it passed, 2 if the check or scan failed, and 1 for input
  errors.
- **`check`, `clippy`, `doc`, `rustc`, `test`, `run`:** Cargo's numeric exit code
  when it starts; configuration/start/output errors exit 1.
- **`libc-runner`:** refuses with 2 when the selected glibc ceiling or known host
  library versions cannot satisfy the binary. Child numeric statuses are retained;
  signal termination is not a promise of shell-style `128 + signal` propagation.
- **`doctor`:** 2 when the runner `test`/`run` would choose is unusable.

Owned output ignores only BrokenPipe at write/flush boundaries and continues the
operation; later failures retain their status. Genuine output errors remain
failures. Final error reporting is best effort and does not panic if stderr is
closed or full. See [stream/status evidence](RELEASE-0.2.2.md).

**Environment variables.**

| Variable | Meaning |
| --- | --- |
| `CARGO_LIBC_PROVIDER_DIR` | Provider cache (default `$CARGO_HOME/libc-providers`) |
| `CARGO_LIBC_PROVIDER_MODE` | Provider mode: `source` or `container` |
| `CARGO_LIBC_PROVIDER_GCC` | GCC for source mode and the startup files |
| `CONTAINER_ENGINE` | Container engine for the container runner |
| `KERNEL_ABI_ENGINE_ARGS`, `KERNEL_ABI_RUN_ARGS` | Extra container engine / run arguments |

cargo-libc sets other `CARGO_LIBC_*` variables for its helpers; you do not set them.

**More detail:**

- [how builds are controlled](#how-the-build-is-controlled);
- [Cargo workflows](CARGO-WORKFLOWS.md);
- [the provider contract](PROVIDER-CONTRACT.md);
- [what was validated](../VALIDATION.md).

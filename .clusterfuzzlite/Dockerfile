# OSS-Fuzz Rust builder, pinned by digest (latest on 2026-12-15). It provides
# cargo-fuzz and the fuzzing toolchain nightly-2025-09-05 (RUSTUP_TOOLCHAIN);
# build.sh fails if that changes. The shipped crate's MSRV stays 1.90.
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:556a4635245ff76819ef848bb2247bc8e79d4c0310bf78627f8fe4af6d39da37
COPY . $SRC/cargo-libc
WORKDIR $SRC/cargo-libc
COPY .clusterfuzzlite/build.sh $SRC/

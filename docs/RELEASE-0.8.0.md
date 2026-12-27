# cargo-libc 0.8.0 publication record

Verified 2026-12-27. Source/tag `v0.8.0` identifies
`a1c51f457a613187c2307fe91eca7fcfffa5c038`. Published through
[Trusted Publishing run 51990668199](https://github.com/rustcommons/cargo-libc/actions/runs/51990668199),
attempt 2. The public [GitHub Release](https://github.com/rustcommons/cargo-libc/releases/tag/v0.8.0)
was published at 2026-12-27 01:03:58 UTC with five assets: crate, CycloneDX SBOM,
provenance JSONL, SHA256SUMS and SHA256SUMS.asc. The earlier
[release notes](releases/v0.8.0.md) describe preparation state at the immutable
release source; this record supplies the completed publication state.

## Verified identities and installation

`verify-published-crate.py` verified API, sparse index and downloaded archive,
non-yanked 0.8.0 and clean package VCS identity at the exact release commit.
Crate SHA-256:
`bec7bf7f4849a436f3ceac62f927d1fbf93ad3751259b427e9b0338487df37bb`.
The downloaded release crate matches SHA256SUMS. The production signing verifier
checked both manifest entries and SHA256SUMS.asc using primary fingerprint
`B281C3010A76A11737B4D066C7396F6EA7647CC6` and signing subkey
`248DFD639B75D1EFF2A87289D7C7DE7BBCCF35EC` (good signature).

[docs.rs](https://docs.rs/cargo-libc/0.8.0/cargo_libc/) returned HTTP 200 for the
versioned API page. A new install root from
`cargo install cargo-libc --version 0.8.0 --locked` produced all five helpers;
`cargo-libc --version` reports 0.8.0. The installed binary passed 36 static
libgcc comparison fixtures and the provider stdout/closed-reader/error checks.
This local evidence does not claim a rerun of the full installed native matrix;
the release pipeline's successful Verify publication job retains its own scope.
No old-system runtime qualification is implied.

## Draft visibility incident and recovery

[Attempt 1 GitHub release job](https://github.com/rustcommons/cargo-libc/actions/runs/51990668199/job/160891127791)
failed with `ValueError: new release is not a draft` at
`scripts/create-github-release.py:79`. The owner observed that
`gh release create --draft` had succeeded: the new release was draft=true with
zero assets. The immediate paginated releases-list lookup had not yet exposed
that draft, returning None; the script conflated missing visibility with a
found non-draft release. This was a read-after-write visibility race, not an
incorrectly published release.

The owner used the documented **Re-run failed jobs** recovery, without changing
the tag or replacing assets. [Attempt 2 GitHub release](https://github.com/rustcommons/cargo-libc/actions/runs/51990668199/job/160891633360)
found the existing draft, uploaded and checked all five assets, and published.
[Verify publication](https://github.com/rustcommons/cargo-libc/actions/runs/51990668199/job/160891766987)
also passed. Follow-up retry fixes belong to separate PRs and do not change
this immutable published package. Publication-record work performs no tag,
release mutation, upload or merge.

## Versions and limits

libc-abi-tools remains 0.6.1 and glibc-provider-sources remains 0.1.2; no producer
release is part of 0.8.0 closeout. Candidate integration already pins its
published-install gate to 0.8.0, so no further version advance is required.
E13/E04 scope and tier 1, transitive-library, plugin and unknown-origin limits
remain those in the [user guide](USER-GUIDE.md).

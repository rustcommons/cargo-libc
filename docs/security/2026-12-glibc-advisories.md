# December 2026 glibc advisory assessment

Assessed 2026-12-26. None of the five advisories below affects the glibc code
embedded in programs built with cargo-libc. Their fixes belong in the target
system's distribution glibc packages; these advisories require no program rebuild.
This does not mean an unpatched target runtime is safe.

## Evidence and verdicts

The reviewed [glibc-provider baseline][baseline] on main, merged in
[PR #27](https://github.com/rustcommons/glibc-provider/pull/27), records official
glibc snapshot `0d6b48e799156de3c700aa651932cbd4ea4742a8`, checked 2026-12-26.
All five records have verdict `runtime-only` and no embedded-input matches.
The version labels below reproduce its vulnerable-commit annotations; they are
not distribution package versions or complete affected-version intervals.
Upstream branch fixes such as `2.44-98` are not present in the 2.44 tarball;
consult the baseline's full fix/backport list and your distribution's notice.

- **CVE-2026-136270 — [GLIBC-SA-2026-0033][sa33].** `OUTPUT_CHARSET`
  is not sanitized for secure execution (including setuid programs), permitting
  local privilege escalation. Upstream describes glibc 2.2–2.44; the baseline's
  vulnerable label is `glibc-2.1.9000-385`. The affected area is runtime `ld.so`
  environment sanitization and `libc.so` gettext charset selection (see the
  [official fix][output-fix]). **Verdict: runtime-only; no embedded code affected.**
- **CVE-2026-146837 — [GLIBC-SA-2026-0035][sa35].** `catopen` can load
  message catalogs outside trusted paths through `LANG` directory traversal.
  Upstream describes glibc 2.0 and later; vulnerable label `1.09-573`.
  This is `libc.so` message-catalog code (`catgets/`). **Verdict: runtime-only;
  no embedded code affected.** The baseline explicitly records a manual scope
  review: the advisory has no fix tags at this snapshot. This verdict is not
  an automated fix-file comparison or proof that a distribution has shipped a fix.
- **CVE-2026-146838 — [GLIBC-SA-2026-0036][sa36].** `wcrtomb`/`wcsrtombs`
  can overflow buffers sized using the incorrect CP1255 `MB_CUR_MAX`.
  Upstream describes glibc 2.0–2.44; vulnerable label `1.93-178`.
  This concerns runtime `libc.so` multibyte conversion and locale data, not
  startup/nonshared inputs. **Verdict: runtime-only; no embedded code affected.**
- **CVE-2026-145112 — [GLIBC-SA-2026-0034][sa34].** `regcomp`/`regexec`
  can double-free after allocation failure. Upstream describes glibc 2.3 onwards;
  vulnerable label `2.2.4-1065`. This is regex code in runtime `libc.so`.
  Upstream's CVSS assessment reports availability impact only (C:N/I:N/A:L).
  **Verdict: runtime-only; no embedded code affected.**
- **CVE-2026-84243 — [GLIBC-SA-2026-0025][sa25].** `LANGUAGE` directory
  traversal can make gettext load untrusted message catalogs. Upstream describes
  glibc 2.0 and later; vulnerable label `1.09-261`. This is message-catalog/locale
  handling in runtime `libc.so`, outside the startup/nonshared inputs.
  **Verdict: runtime-only; no embedded code affected.** This baseline does contain
  an official GLIBC-SA record; its public date is 2014-07-11, so inclusion here
  does not imply first disclosure in December 2026.

## Embedded code and user action

cargo-libc uses dynamic glibc and refuses static glibc linking. The embedded glibc
code comes only from startup objects (`crt1.o`, `crti.o`, `crtn.o`) and
`libc_nonshared.a`, plus `libpthread_nonshared.a` before glibc 2.28; shared-library
builds omit `crt1.o`. None of the affected runtime areas above is among those
inputs. See [link inputs and limits](../USER-GUIDE.md#how-the-build-is-controlled).

Update the distribution's glibc packages on every target system, following its
security notices and process restart/reboot guidance. No rebuild of cargo-libc
programs is needed for these advisories. Check distribution fix availability,
especially for catopen, rather than assuming the upstream release number proves
that a backport is installed.

## OpenSSL

The [2026-12-01 OpenSSL advisories][openssl] list fixes in OpenSSL 4.1.1,
4.0.4 and 3.5.10. They do not apply to the Rust Commons Linux compatibility
crates' locked dependency graphs: none contains an OpenSSL dependency.
On 2026-12-26, we parsed every package name in each root `Cargo.lock` from main
at these exact revisions, finding no name containing `openssl` (case-insensitive),
including `openssl-sys` or `openssl-src`:

- [cargo-libc Cargo.lock](https://github.com/rustcommons/cargo-libc/blob/3e7a812c3e0e00573b2323b6b5df2558a1987b42/Cargo.lock): 7 packages.
- [linux-abi-tools Cargo.lock](https://github.com/rustcommons/linux-abi-tools/blob/d567cd378d412e471b692af36d495fe500e1f2d8/Cargo.lock): 7 packages.
- [glibc-provider Cargo.lock](https://github.com/rustcommons/glibc-provider/blob/f2237e8073b24db4e377694b1cb5b06a6d23b2bf/Cargo.lock): 2 packages.
- [glibc-abilists Cargo.lock](https://github.com/rustcommons/glibc-abilists/blob/ff03672b72db7f353eaaddd36ed60f5394d808a9/Cargo.lock): 2 packages.

This is lockfile evidence, not a native-link audit of every external tool or
user application. Applications and system tools that independently use OpenSSL
still need their own updates; cargo-libc does not remove those dependencies.

## Monitoring and limits

[glibc-provider's weekly check][monitoring] compares official glibc advisories
with the recorded embedded inputs, and opens or updates a tracking issue for
new or changed records. The [baseline][baseline] retains the full advisory data;
it is not duplicated here.

This dated assessment covers only the five glibc advisories above and the cited
OpenSSL advisories. It is not an audit of every dependency, an exploitability
guarantee, or runtime qualification. Existing [cargo-libc limits][limits] apply.

[baseline]: https://github.com/rustcommons/glibc-provider/blob/f2237e8073b24db4e377694b1cb5b06a6d23b2bf/qualification/glibc-advisories.json
[monitoring]: https://github.com/rustcommons/glibc-provider/blob/main/docs/MAINTAINING.md#glibc-security-advisories
[openssl]: https://openssl-library.org/news/secadv/20261201.txt
[limits]: ../USER-GUIDE.md#limits
[sa25]: https://sourceware.org/git/?p=glibc.git&a=blob_plain&f=advisories/GLIBC-SA-2026-0025&hb=0d6b48e799156de3c700aa651932cbd4ea4742a8
[sa33]: https://sourceware.org/git/?p=glibc.git&a=blob_plain&f=advisories/GLIBC-SA-2026-0033&hb=0d6b48e799156de3c700aa651932cbd4ea4742a8
[sa34]: https://sourceware.org/git/?p=glibc.git&a=blob_plain&f=advisories/GLIBC-SA-2026-0034&hb=0d6b48e799156de3c700aa651932cbd4ea4742a8
[sa35]: https://sourceware.org/git/?p=glibc.git&a=blob_plain&f=advisories/GLIBC-SA-2026-0035&hb=0d6b48e799156de3c700aa651932cbd4ea4742a8
[sa36]: https://sourceware.org/git/?p=glibc.git&a=blob_plain&f=advisories/GLIBC-SA-2026-0036&hb=0d6b48e799156de3c700aa651932cbd4ea4742a8
[output-fix]: https://sourceware.org/git/?p=glibc.git&a=commitdiff&h=360590d3b2339f1418e82806c334a3dffc7313e7

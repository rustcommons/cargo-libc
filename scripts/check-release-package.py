#!/usr/bin/env python3
"""Audit the next cargo-libc package against the official 0.7.1 crate, without overrides."""
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tomllib
import urllib.request

package, evidence = map(Path, sys.argv[1:3])
evidence.mkdir(parents=True, exist_ok=True)
BASE_VERSION = '0.7.1'
BASE_SHA = 'c6e51758ceec7a6484ed8132fe0f52bb2a448d68b352db3a22c272380fcadcc3'
BASE_LEN = 86919
BASE_FILES = 29
BASE_COMMIT = '15d27d50d7be9b5d7e2822e47b493147fb382c3a'
# Manifest dependency requirement changes since 0.7.1: (before, after, locked checksum).
MOVED = {}
# Lock-only moves since 0.7.1 (manifest requirements unchanged): (before, after, checksum).
LOCK_MOVED = {
    'libc-abi-tools': ('0.6.0', '0.6.1', '3888bf197d59766f38d3f60b58ff568551655c1d1cf3a6e0c5562a2390c75447'),
    'glibc-provider-sources': ('0.1.1', '0.1.2', '9b4d1df86e7b877bcf4a6b77832466d590dd489aa2ac5a72fec51ad48edec450'),
}
# Exact packaged source delta since 0.7.1, including E13/E04 diagnostics and F13.
ADDED = {'src/diagnostic.rs', 'src/symbols.rs', 'src/origin.rs', 'src/flags.rs', 'src/bin/libc-rustc.rs', 'src/bin/libc-rustc-workspace.rs', 'src/wrappers.rs'}
SOURCE_CHANGED = {'README.md', 'src/cc.rs', 'src/cli.rs', 'src/lib.rs', 'src/toolchain.rs', 'src/report.rs', 'src/elf/exact.rs', 'src/fuzzing.rs'}
REGISTRY = 'registry+https://github.com/rust-lang/crates.io-index'


def git(*args):
    return subprocess.check_output(['git', *args])


def sha(data):
    return hashlib.sha256(data).hexdigest()


def get(url):
    with urllib.request.urlopen(url, timeout=60) as response:
        return response.read()


def payload(data, prefix):
    result = {}
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        for member in archive:
            assert member.name.startswith(prefix + '/'), member.name
            assert member.isdir() or member.isfile(), member.name
            if member.isfile():
                name = member.name[len(prefix) + 1:]
                assert name and '..' not in Path(name).parts and name not in result, name
                result[name] = archive.extractfile(member).read()
    return result



version = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
baseline = get(f'https://static.crates.io/crates/cargo-libc/cargo-libc-{BASE_VERSION}.crate')
assert sha(baseline) == BASE_SHA and len(baseline) == BASE_LEN
registry = json.loads(get(f'https://crates.io/api/v1/crates/cargo-libc/{BASE_VERSION}'))['version']
assert registry['checksum'] == BASE_SHA and registry['yanked'] is False
(evidence / f'official-cargo-libc-{BASE_VERSION}.crate').write_bytes(baseline)
old = payload(baseline, f'cargo-libc-{BASE_VERSION}')
candidate = package.read_bytes()
new = payload(candidate, 'cargo-libc-' + version)
assert len(old) == BASE_FILES and len(new) == BASE_FILES + len(ADDED) and new.keys() - old.keys() == ADDED, sorted(new.keys() ^ old.keys())
assert not old.keys() - new.keys()
assert json.loads(old['.cargo_vcs_info.json'])['git']['sha1'] == BASE_COMMIT
head = git('rev-parse', 'HEAD').decode().strip()
assert not git('status', '--porcelain'), 'package must come from a clean checkout'
vcs = json.loads(new['.cargo_vcs_info.json'])
assert vcs['git']['sha1'] == head and not vcs['git'].get('dirty', False)
assert vcs.get('path_in_vcs', '') == ''
changed = sorted(name for name in old if old[name] != new[name])
assert set(changed) <= {'Cargo.toml', 'Cargo.toml.orig', 'Cargo.lock', '.cargo_vcs_info.json'} | SOURCE_CHANGED, changed
for name, data in new.items():
    if name not in ['Cargo.toml', '.cargo_vcs_info.json']:
        source = 'Cargo.toml' if name == 'Cargo.toml.orig' else name
        assert Path(source).read_bytes() == data, name
for name in ['Cargo.toml.orig', 'Cargo.toml']:
    previous = tomllib.loads(old[name].decode())
    current = tomllib.loads(new[name].decode())
    previous['package']['version'] = version
    for crate, (before, after, _) in MOVED.items():
        dep = previous['dependencies'][crate]
        if isinstance(dep, str):
            assert dep == before, (crate, dep)
            previous['dependencies'][crate] = after
        else:
            assert dep['version'] == before, (crate, dep)
            dep['version'] = after
    # F13 adds only the compiler probe / saved-config guard helpers.
    previous['bin'].append({'name': 'libc-rustc', 'path': 'src/bin/libc-rustc.rs'})
    previous['bin'].append({'name': 'libc-rustc-workspace', 'path': 'src/bin/libc-rustc-workspace.rs'})
    # 0.7.1 already declares the cargo-fuzz cfg lint; it must be unchanged.
    assert previous.get('lints') == current.get('lints'), name
    assert previous == current, name
    assert not current.get('patch') and not current.get('replace')
for dep in current['dependencies'].values():
    assert not any(k in dep for k in ['path', 'git', 'registry']), dep
previous = tomllib.loads(old['Cargo.lock'].decode())
current = tomllib.loads(new['Cargo.lock'].decode())
next(p for p in previous['package'] if p['name'] == 'cargo-libc')['version'] = version
for crate, (before, after, checksum) in {**MOVED, **LOCK_MOVED}.items():
    entry = next(p for p in previous['package'] if p['name'] == crate)
    assert entry['version'] == before, (crate, entry['version'])
    entry['version'] = after
    entry['checksum'] = checksum
assert previous == current, 'unrelated lock entries must remain unchanged'
for dep in current['package']:
    if dep['name'] != 'cargo-libc':
        assert dep['source'] == REGISTRY
        published = json.loads(get(f"https://crates.io/api/v1/crates/{dep['name']}/{dep['version']}"))['version']
        assert published['checksum'] == dep['checksum'] and not published['yanked']
        archive = get(f"https://static.crates.io/crates/{dep['name']}/{dep['name']}-{dep['version']}.crate")
        assert sha(archive) == dep['checksum'], dep['name']
record = dict(audit_passed=True, baseline_version=BASE_VERSION, baseline_sha256=BASE_SHA,
              candidate_version=version, candidate_commit=head, sha256=sha(candidate),
              bytes=len(candidate), files=len(new), added_from_official=sorted(ADDED), changed_from_official=changed,
              packaged_sources_match_checkout=True, legal_files_unchanged=True, registry_checksums_verified=True,
              unrelated_dependencies_unchanged=True)
(evidence / 'package-payload-comparison.json').write_text(json.dumps(record, indent=2) + '\n')
(evidence / 'package-files.txt').write_text('\n'.join(sorted(new)) + '\n')
print(json.dumps(record, indent=2))

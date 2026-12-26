#!/usr/bin/env python3
"""Run the real package audit, then require rejection of unreviewed payloads.

Usage: python3 scripts/test-release-package-audit.py CANDIDATE.crate EVIDENCE_DIR
Run from a clean repository checkout; uses the audit's pinned official baseline.
"""
import io
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

package, evidence = map(Path, sys.argv[1:3])
audit = Path(__file__).with_name('check-release-package.py').resolve()
subprocess.run([sys.executable, str(audit), str(package), str(evidence / 'positive')], check=True)


def altered(destination, changed=None, added=None):
    with tarfile.open(fileobj=io.BytesIO(package.read_bytes())) as original:
        with tarfile.open(destination, 'w:gz') as output:
            root = None
            for member in original:
                root = member.name.split('/')[0]
                data = original.extractfile(member).read() if member.isfile() else None
                if data is not None and member.name == root + '/' + str(changed):
                    data += b'\n// unreviewed mutation for negative audit test\n'
                    member.size = len(data)
                output.addfile(member, io.BytesIO(data) if data is not None else None)
            if added:
                data = b'// unreviewed additional source\n'
                member = tarfile.TarInfo(root + '/' + added)
                member.size = len(data)
                output.addfile(member, io.BytesIO(data))


with tempfile.TemporaryDirectory(prefix='cargo-libc-package-audit-') as temporary:
    for name, changed, added, assertion in [
        ('extra-source', None, 'src/unreviewed-audit-test.rs', 'new.keys() - old.keys() == ADDED'),
        ('unlisted-change', 'src/version.rs', None, 'SOURCE_CHANGED'),
        ('allowlisted-payload-mismatch', 'src/cc.rs', None, 'Path(source).read_bytes() == data'),
    ]:
        candidate = Path(temporary) / (name + '.crate')
        altered(candidate, changed, added)
        result = subprocess.run(
            [sys.executable, str(audit), str(candidate), str(evidence / name)],
            capture_output=True, text=True,
        )
        assert result.returncode != 0, f'{name}: audit accepted an unreviewed payload'
        assert 'AssertionError' in result.stderr and assertion in result.stderr, result.stderr
        (evidence / name / 'expected-failure.txt').write_text(result.stderr)
        print(f'PASS: {name} rejected by {assertion}')

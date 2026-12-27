#!/usr/bin/env python3
"""Real F13 Cargo host/target, fingerprint and saved-config regression fixture.
Usage: check-rust-flags.py BIN_DIR CLANG [GLIBC]
"""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

bins = Path(sys.argv[1]).resolve()
cc = str(Path(sys.argv[2]).resolve())
release = sys.argv[3] if len(sys.argv) > 3 else '2.17'
repo = Path(__file__).resolve().parents[1]
triple = 'x86_64-unknown-linux-gnu'
env = {k: v for k, v in os.environ.items() if k not in (
    'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS',
    'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS', 'RUSTC_WRAPPER',
    'RUSTC_WORKSPACE_WRAPPER', 'CARGO_LIBC_REQUIRED_FLAGS')}
env['PATH'] = str(bins) + os.pathsep + env['PATH']


def run(args, cwd, extra=None, error=None):
    result = subprocess.run([str(a) for a in args], cwd=cwd,
                            env=env | (extra or {}), capture_output=True, text=True)
    text = result.stdout + result.stderr
    if error:
        assert result.returncode and error in text, text
    else:
        assert result.returncode == 0, text
    return result.stdout


with tempfile.TemporaryDirectory(prefix='cargo-libc-f13-real-') as temporary:
    root = Path(temporary)
    shutil.copytree(repo / 'tests/fixtures/f13', root / 'app')
    app = root / 'app'
    artifact = root / 'target' / triple / 'debug/f13-fixture'
    selection = ['--target', triple + '.' + release, '--cc', cc]
    build = [bins / 'cargo-libc', 'build', *selection, '--artifact', artifact,
             '--', '--target-dir', root / 'target', '--offline']
    # Target env vars on the build script describe its target, but its compiled
    # code and the proc macro must not receive either user's or managed cfgs.
    run(build, app, {'RUSTFLAGS': '--cfg f13_user'})
    assert 'second=false' in run([artifact], app)
    run(build, app, {'CARGO_ENCODED_RUSTFLAGS': '--cfg\x1ff13_user\x1f--cfg\x1ff13_second'})
    assert 'second=true' in run([artifact], app), 'Cargo incorrectly reused a fresh target'
    (app / '.cargo').mkdir()
    config = app / '.cargo/config.toml'
    config.write_text('[build]\nrustflags=["--cfg","f13_user"]\n')
    run(build, app)
    assert 'second=false' in run([artifact], app)
    run([bins / 'cargo-libc', 'install', *selection, '--', '--path', app,
         '--root', root / 'installed', '--target-dir', root / 'install-target', '--offline', '--debug'], root)
    assert 'second=false' in run([root / 'installed/bin/f13-fixture'], root)
    for flag in ['-Clinker=cc', '-Clink-arg=-static', '-Ctarget-feature=+avx']:
        run(build, app, {'RUSTFLAGS': flag}, error='remove this flag')
    # Generate in a clean configuration context, then append permitted user cfgs.
    config.unlink()
    saved = run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app)
    config.write_text(saved + '\n[target.\'cfg(all())\']\nrustflags=["--cfg","f13_user"]\n')
    plain = ['cargo', 'build', '--target', triple, '--offline', '--target-dir', root / 'plain']
    run(plain, app)
    for override in ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS']:
        run(plain, app, {override: '--cfg=f13_user'}, error='replaced cargo-libc')
    # Cached unmanaged workspace binaries must not evade the guard.
    warm = root / 'warm'
    (warm / 'src').mkdir(parents=True)
    (warm / 'Cargo.toml').write_text("[package]\nname='f13-warm'\nversion='0.0.0'\nedition='2021'\n[workspace]\n")
    (warm / 'src/main.rs').write_text('fn main() {}\n')
    warm_build = ['cargo', 'build', '--target', triple, '--offline']
    run(warm_build, warm)
    (warm / '.cargo').mkdir()
    (warm / '.cargo/config.toml').write_text(saved)
    run(warm_build, warm, {'RUSTFLAGS': '--cfg=f13_user'}, error='replaced cargo-libc')
    # Matching target flags are additive, but conflicting additions must refuse.
    run(plain, app, {'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS': '-Clinker=cc'}, error='conflicts with cargo-libc')
    config.write_text(saved + '\n[target.\'cfg(all())\']\nrustflags=["-Clink-arg=-static"]\n')
    run(plain, app, error='conflicts with cargo-libc')
    config.unlink()
    shell = root / 'saved.sh'
    shell.write_text(run([bins / 'cargo-libc', 'env', *selection], app))
    shell_cmd = ['bash', '-c', 'set -e; . "$1"; shift; export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS --cfg f13_user"; exec "$@"', 'f13', shell, *plain]
    run(shell_cmd, app)
    run(shell_cmd, app, {'RUSTFLAGS': '--cfg=f13_user'}, error='replaced cargo-libc')
print('F13: user flags, host separation, fingerprints, and plain-Cargo guards passed')

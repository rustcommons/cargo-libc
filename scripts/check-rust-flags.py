#!/usr/bin/env python3
"""Real F13 Cargo host/target, fingerprint and saved-config regression fixture.
Usage: check-rust-flags.py BIN_DIR CLANG [GLIBC]
"""
import os
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

bins = Path(sys.argv[1]).resolve()
cc = str(Path(sys.argv[2]).resolve())
release = sys.argv[3] if len(sys.argv) > 3 else '2.17'
repo = Path(__file__).resolve().parents[1]
triple = 'x86_64-unknown-linux-gnu'
env = {k: v for k, v in os.environ.items() if k not in (
    'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS',
    'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS', 'RUSTC_WRAPPER',
    'RUSTC_WORKSPACE_WRAPPER', 'CARGO_LIBC_REQUIRED_FLAGS',
    'CARGO_LIBC_NEXT_RUSTC_WRAPPER', 'CARGO_LIBC_NEXT_RUSTC_WORKSPACE_WRAPPER', 'CARGO_LIBC_WORKSPACE_GUARD')}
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
    # This is a public string-map contract, also consumed outside Cargo by
    # check-run-streams.py and check-clock-profile.py. Do not flatten/coerce dicts.
    exported = tomllib.loads(saved)['env']
    assert exported and all(isinstance(value, str) for value in exported.values()), exported
    flattened = env | exported
    direct = subprocess.run([str(bins / 'libc-runner'), str(artifact)], cwd=app,
                            env=flattened, capture_output=True, text=True)
    assert direct.returncode == 0 and 'target=true' in direct.stdout, direct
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

    # Sccache-like wrappers record argv then delegate unchanged. The external
    # dependency is explicitly outside the workspace, unlike the proc macro.
    global_wrapper = root / 'fake global wrapper.py'
    workspace_wrapper = root / 'fake workspace wrapper.py'
    log = root / 'wrappers.jsonl'
    for role, path in [('global', global_wrapper), ('workspace', workspace_wrapper)]:
        path.write_text('#!/usr/bin/env python3\nimport os,sys,json\n'
                        'fd=os.open(os.environ["F13_WRAPPER_LOG"],os.O_WRONLY|os.O_CREAT|os.O_APPEND,0o600)\n'
                        f'os.write(fd,(json.dumps([{role!r},*sys.argv[1:]])+"\\n").encode())\n'
                        'os.close(fd)\nos.execvp(sys.argv[1],sys.argv[1:])\n')
        path.chmod(0o755)
    wrappers_env = {'F13_WRAPPER_LOG': str(log), 'RUSTC_WRAPPER': str(global_wrapper),
                    'RUSTC_WORKSPACE_WRAPPER': str(workspace_wrapper)}

    def calls():
        return [json.loads(line) for line in log.read_text().splitlines()]

    def assert_chains(external=True):
        for name in ['f13_fixture', 'f13_external']:
            relevant = [c for c in calls() if '--crate-name' in c and c[c.index('--crate-name') + 1] == name]
            assert len([c for c in relevant if c[0] == 'global']) == (external or name != 'f13_external'), relevant
            assert len([c for c in relevant if c[0] == 'workspace']) == (name != 'f13_external'), relevant
            if name == 'f13_fixture':
                outer = next(c for c in relevant if c[0] == 'global')
                inner = next(c for c in relevant if c[0] == 'workspace')
                assert Path(outer[1]).name.endswith('workspace wrapper.py'), outer
                assert Path(inner[1]).name.startswith('rustc'), inner

    # Managed probing must not lose either user wrapper in the real compilation.
    log.write_text('')
    managed = [str(a).replace(str(root / 'target'), str(root / 'managed-wrappers')) for a in build]
    run(managed, app, wrappers_env | {'RUSTFLAGS': '--cfg f13_user'})
    assert_chains()
    assert not any('cargo_libc_flag_probe' in c for c in calls()), calls()
    # Cargo resolves configured paths (including spaces) and wrapper env priority.
    config.write_text('[build]\nrustc-wrapper=' + json.dumps(str(global_wrapper)) +
                      '\nrustc-workspace-wrapper=' + json.dumps('./../fake workspace wrapper.py') + '\n')
    chained = run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app,
                  {'F13_WRAPPER_LOG': str(log)})
    assert str(global_wrapper) in chained and str(workspace_wrapper) in chained, chained
    config.write_text(chained + '\n[target.\'cfg(all())\']\nrustflags=["--cfg","f13_user"]\n')
    log.write_text('')
    run([root / 'plain-wrappers' if a == root / 'plain' else a for a in plain], app, {'F13_WRAPPER_LOG': str(log)})
    assert_chains()
    # Regenerating a guarded file retains its saved chains without recursion.
    regenerated = run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app,
                      {'F13_WRAPPER_LOG': str(log)})
    assert str(global_wrapper) in regenerated and str(workspace_wrapper) in regenerated, regenerated
    # A changed workspace wrapper must invalidate host workspace artifacts too.
    alternate = root / 'alternate workspace wrapper.py'
    shutil.copy(workspace_wrapper, alternate)
    config.write_text('[build]\nrustc-wrapper=' + json.dumps(str(global_wrapper)) +
                      '\nrustc-workspace-wrapper=' + json.dumps(str(alternate)) + '\n')
    changed = run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app,
                  {'F13_WRAPPER_LOG': str(log)})
    assert tomllib.loads(changed)['build']['rustc-workspace-wrapper'] != tomllib.loads(chained)['build']['rustc-workspace-wrapper']
    config.write_text(changed + '\n[target.\'cfg(all())\']\nrustflags=["--cfg","f13_user"]\n')
    log.write_text('')
    run([root / 'plain-wrappers' if a == root / 'plain' else a for a in plain], app, {'F13_WRAPPER_LOG': str(log)})
    assert_chains(external=False)
    assert any(c[0] == 'workspace' and '--crate-name' in c and c[c.index('--crate-name') + 1] == 'f13_macros' for c in calls()), calls()
    config.unlink()
    # Environment wrapper overrides must use shell output to keep the guards
    # outside caches and preserve Cargo's workspace artifact identity.
    run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app,
        {'RUSTC_WRAPPER': str(global_wrapper), 'F13_WRAPPER_LOG': str(log)}, error='use `cargo libc env --format sh`')
    # An active workspace-wrapper env overrides a TOML guard's Cargo identity.
    # Shell exports can replace that variable while recording/retaining its value.
    run([bins / 'cargo-libc', 'env', *selection, '--format', 'cargo'], app,
        wrappers_env, error='use `cargo libc env --format sh`')
    shell.write_text(run([bins / 'cargo-libc', 'env', *selection], app, wrappers_env))
    log.write_text('')
    run([root / 'plain-shell-wrappers' if a == root / 'plain' else a for a in shell_cmd], app, wrappers_env)
    assert_chains()
    run([bins / 'cargo-libc', 'env', *selection], app,
        {'RUSTC_WRAPPER': str(root / 'missing-wrapper')}, error='select one installed executable')
print('F13: user flags, host separation, fingerprints, and plain-Cargo guards passed')

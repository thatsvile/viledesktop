#!/usr/bin/env python3
"""Install one complete desktop suite without replacing user configuration."""
import argparse
import hashlib
import fcntl
import json
import os
from pathlib import Path
import platform
import pwd
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BINS = ('vile', 'viledaemon', 'vilebar', 'vilecolors', 'vilefolders', 'vilewall', 'vileshot', 'vilefox')

def file_sha256(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

def verify_bundle(source):
    manifest = source / 'SHA256SUMS'
    expected = {}
    for line in manifest.read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        name = name.lstrip('*')
        if '/' in name or name in ('.', '..'):
            raise ValueError('Invalid checksum entry: ' + name)
        expected[name] = digest
    for name in (*BINS, 'VERSION', 'BUILT_AT'):
        p = source / name
        if not p.is_file() or p.is_symlink():
            raise ValueError('Missing regular bundle file: ' + str(p))
        if name not in expected or file_sha256(p) != expected[name]:
            raise ValueError('Checksum mismatch: ' + name)
        if name in BINS and not os.access(p, os.X_OK):
            raise ValueError('Binary is not executable: ' + name)
    version = (source / 'VERSION').read_text().strip()
    if not version:
        raise ValueError('Empty bundle VERSION')
    return version

def install_binaries(source, dest):
    # Preflight the whole suite before changing any installed executable.
    for name in BINS:
        if not (source / name).is_file() or not os.access(source / name, os.X_OK):
            raise ValueError('Missing executable: ' + str(source / name))
    dest.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.viledesktop-stage-', dir=dest) as stage_dir:
        stage = Path(stage_dir)
        for name in BINS:
            shutil.copyfile(source / name, stage / name)
            (stage / name).chmod(0o755)
        changed = []
        try:
            for name in BINS:
                target = dest / name
                backup = stage / (name + '.previous')
                if target.exists() or target.is_symlink():
                    if target.is_dir() and not target.is_symlink():
                        raise ValueError('Refusing to replace directory: ' + str(target))
                    os.replace(target, backup)
                changed.append((target, backup))
                os.replace(stage / name, target)
        except Exception:
            for target, backup in reversed(changed):
                target.unlink(missing_ok=True)
                if backup.exists() or backup.is_symlink():
                    os.replace(backup, target)
            raise

def atomic_text(path, value, mode=0o600):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temp = tempfile.mkstemp(prefix='.' + path.name, dir=path.parent)
    try:
        os.fchmod(fd, mode)
        with os.fdopen(fd, 'w') as f:
            f.write(value)
        os.replace(temp, path)
    finally:
        Path(temp).unlink(missing_ok=True)

def source_version():
    digest = hashlib.sha256()
    files = [ROOT / 'install.sh']
    for directory in ('viledesktop', 'scripts'):
        files.extend((ROOT / directory).rglob('*'))
    for p in sorted(files):
        relative = p.relative_to(ROOT)
        if p.is_file() and not {'target', '.git', '__pycache__'}.intersection(relative.parts):
            digest.update(str(relative).encode() + b'\0' + p.read_bytes() + b'\0')
    return digest.hexdigest()[:16]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--user', help='Existing target account; requires root if different from the current user')
    parser.add_argument('--mode', choices=('binaries', 'source'), default='binaries')
    parser.add_argument('--skip-dependencies', action='store_true', help='Caller already provisioned the runtime/build dependencies')
    parser.add_argument('--defer-user-setup', action='store_true', help='Install binaries now; caller runs vilefox install after applying its dotfiles')
    parser.add_argument('--repo-url', help='Future vile --update source; defaults to this checkout\'s origin if configured')
    parser.add_argument('--branch', default='main')
    args = parser.parse_args()
    if args.branch.startswith('-') or not args.branch or (args.repo_url and args.repo_url.startswith('-')):
        parser.error('Invalid repository URL or branch')
    if args.user:
        try:
            account = pwd.getpwnam(args.user)
        except KeyError:
            parser.error('Unknown target account: ' + args.user)
        if account.pw_uid != os.geteuid():
            if os.geteuid() != 0:
                parser.error('--user for a different account requires root')
            if not args.skip_dependencies:
                subprocess.run(['bash', str(ROOT / 'scripts/install-dependencies.sh'), 'source' if args.mode == 'source' else 'runtime'], check=True)
            forwarded = ['--mode', args.mode, '--branch', args.branch, '--skip-dependencies']
            if args.defer_user_setup:
                forwarded += ['--defer-user-setup']
            if args.repo_url:
                forwarded += ['--repo-url', args.repo_url]
            subprocess.run(['runuser', '-u', account.pw_name, '--', 'env', 'HOME=' + account.pw_dir,
                            'USER=' + account.pw_name, 'LOGNAME=' + account.pw_name,
                            'XDG_CONFIG_HOME=' + account.pw_dir + '/.config',
                            'XDG_CACHE_HOME=' + account.pw_dir + '/.cache',
                            str(ROOT / 'install.sh'), *forwarded], check=True)
            return
    if os.geteuid() == 0:
        parser.error('Select an ordinary account with --user; the desktop is never installed into root\'s home')
    if not args.skip_dependencies:
        subprocess.run(['sudo', 'bash', str(ROOT / 'scripts/install-dependencies.sh'), 'source' if args.mode == 'source' else 'runtime'], check=True)
    arch = {'amd64': 'x86_64', 'arm64': 'aarch64'}.get(platform.machine(), platform.machine())
    if arch not in ('x86_64', 'aarch64'):
        parser.error('Unsupported architecture: ' + arch)
    if args.mode == 'binaries':
        source = ROOT / 'dist' / arch
        version = verify_bundle(source)
    else:
        if shutil.which('rustup'):
            subprocess.run(['rustup', 'toolchain', 'install', 'stable', '--profile', 'minimal'], check=True)
            build = ['rustup', 'run', 'stable', 'cargo']
        else:
            build = ['cargo']
        subprocess.run([*build, 'build', '--locked', '--release', '--workspace'], cwd=ROOT / 'viledesktop', check=True)
        source = ROOT / 'viledesktop/target/release'
        version = source_version()
    home = Path.home()
    config = Path(os.environ.get('XDG_CONFIG_HOME', home / '.config')) / 'vile'
    cache = Path(os.environ.get('XDG_CACHE_HOME', home / '.cache')) / 'vile/src'
    cache.mkdir(parents=True, exist_ok=True)
    with (cache / 'viledesktop-update.lock').open('a') as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ValueError('Another viledesktop installation/update is already running for this account')
        install_binaries(source, home / '.local/bin')
        repo_url = args.repo_url
        if not repo_url:
            origin = subprocess.run(['git', '-C', str(ROOT), 'remote', 'get-url', 'origin'], capture_output=True, text=True)
            if origin.returncode == 0:
                repo_url = origin.stdout.strip()
        if repo_url:
            atomic_text(config / 'update-source.json', json.dumps({'repository': repo_url, 'branch': args.branch}, indent=2) + '\n')
        if not args.defer_user_setup:
            subprocess.run([str(home / '.local/bin/vilefox'), 'install'], check=True)
        # Stamp only after binaries and requested browser registration succeeded.
        atomic_text(cache / 'viledesktop.installed', version + '\n')
        print('Installed viledesktop ' + version + ' into ' + str(home / '.local/bin'))
        if not repo_url:
            print('Update URL is not configured yet. Set origin before installing, or pass --repo-url once it is available.')

if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print('viledesktop install failed: ' + str(error), file=sys.stderr)
        sys.exit(1)

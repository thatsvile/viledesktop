#!/usr/bin/env python3
"""Build a complete, checksummed bundle, including from an uncommitted checkout."""
import argparse
from datetime import datetime, timezone
from pathlib import Path
import platform
import shutil
import subprocess
from install import BINS, ROOT, atomic_text, file_sha256, source_version

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--skip-build', action='store_true', help='Package already built release executables')
    args = parser.parse_args()
    if not args.skip_build:
        subprocess.run(['cargo', 'build', '--locked', '--release', '--workspace'], cwd=ROOT / 'viledesktop', check=True)
    arch = platform.machine()
    out = ROOT / 'dist' / arch
    out.mkdir(parents=True, exist_ok=True)
    built = ROOT / 'viledesktop/target/release'
    for name in BINS:
        src = built / name
        if not src.is_file():
            raise SystemExit('Missing release binary: ' + str(src))
    for name in BINS:
        shutil.copy2(built / name, out / name)
        (out / name).chmod(0o755)
    atomic_text(out / 'VERSION', source_version() + '\n', mode=0o644)
    atomic_text(out / 'BUILT_AT', datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ') + '\n', mode=0o644)
    sums = ''.join(file_sha256(out / name) + '  ' + name + '\n'
                   for name in (*BINS, 'VERSION', 'BUILT_AT'))
    atomic_text(out / 'SHA256SUMS', sums, mode=0o644)
    print(out)

if __name__ == '__main__':
    main()

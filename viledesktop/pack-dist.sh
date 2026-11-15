#!/bin/sh
# Build and package release binaries; works before the repository's first commit.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
exec python3 "$root/scripts/pack-dist.py" "$@"

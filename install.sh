#!/bin/sh
# Desktop-suite installation only; no dotfiles, GPU drivers, or distro branding.
set -eu
repo=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec python3 "$repo/scripts/install.py" "$@"

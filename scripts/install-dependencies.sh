#!/bin/bash
# Invoke separately as root, or let install.sh request sudo for this step alone.
set -euo pipefail
[[ $EUID == 0 ]] || { echo 'Run dependency installation as root.' >&2; exit 1; }
mode=${1:-runtime}
[[ $mode == runtime || $mode == source ]] || exit 2
source /etc/os-release
[[ ${VERSION_CODENAME:-} == trixie && ( ${ID:-} == debian || " ${ID_LIKE:-} " == *' debian '* ) ]] \
    || { echo 'Dependency installation currently supports Debian 13 Trixie and its derivatives.' >&2; exit 1; }
root=$(cd -- "$(dirname -- "$0")/.." && pwd)
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends ca-certificates curl gnupg
# The same Dux Labs niri repository used by the existing VileOS installer.
# Existing installations keep their configured niri source.
if ! dpkg-query -W -f='${Status}' niri 2>/dev/null | grep -qx 'install ok installed'; then
    install -d -m 0755 /etc/apt/keyrings
    key=$(mktemp)
    trap 'rm -f "$key"' EXIT
    curl -fsSL https://download.opensuse.org/repositories/home:duxlabs-dev:dux-repo/Debian_13/Release.key -o "$key"
    gpg --dearmor --yes -o /etc/apt/keyrings/home-duxlabs-dev-dux-repo.gpg "$key"
    printf '%s\n' 'deb [signed-by=/etc/apt/keyrings/home-duxlabs-dev-dux-repo.gpg] https://download.opensuse.org/repositories/home:/duxlabs-dev:/dux-repo/Debian_13/ /' > /etc/apt/sources.list.d/home-duxlabs-dev-dux-repo.list
    apt-get update
fi
mapfile -t packages < <(sed '/^[[:space:]]*#/d; /^[[:space:]]*$/d' "$root/scripts/runtime-packages.txt")
if [[ $mode == source ]]; then
    mapfile -t build_packages < <(sed '/^[[:space:]]*#/d; /^[[:space:]]*$/d' "$root/scripts/build-packages.txt")
    packages+=("${build_packages[@]}")
    if ! command -v cargo >/dev/null 2>&1 && ! command -v rustup >/dev/null 2>&1; then
        packages+=(rustup)
    fi
fi
apt-get install -y --no-install-recommends "${packages[@]}"

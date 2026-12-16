# Vile desktop suite

Standalone source, bundled binaries, dependency installation, and updating for the Vile desktop suite on niri. This repository installs software. VileOS remains responsible for its dotfiles, initial palette, wallpaper, fonts, themes, GPU drivers, kernel, display-manager setup, and OS branding.

The suite includes `vile`, `viledaemon`, `vilebar`, `vilecolors`, `vilefolders`, `vilewall`, `vileshot`, and `vilefox`. The original Rust workspace layout is retained under `viledesktop/`; amd64 binaries are under `dist/x86_64/`. The signed Vilefox extension and its other browser resources are embedded in the Vilefox executable.

## Compositor selection

Set `"wm": "vilewm"` in `~/.config/vile/config.json` to use VileWM's workspace
socket for VileBar. The default is `"niri"`. Restart viledaemon after changing
the setting. VileWall and VileBar use Wayland layer shell in either mode.
In VileWM mode, viledaemon restores the saved wallpaper when it starts.

## Vilebar text size

Set `"font_size": 20` in each desired entry of `bars` in
`~/.config/vile/config.json`, then restart Vilebar. The size is in logical
pixels and follows display scaling. Changing `height` or `margin_vertical`
keeps this size fixed. Vilebar centers the line and clips it if it exceeds
the space between the margins. For a 20px line with 4px margins, allow at
least 28px of height. Omit `font_size` or set it to zero for automatic sizing.

## Install

On Debian 13 Trixie, from a readable checkout, with Python 3 available:

```sh
./install.sh
```

The installer requests sudo for its APT dependency step, then installs the suite into the invoking user's `~/.local/bin`. It installs native libraries, audio/clipboard/screenshot tools, portals, foot, and niri. If niri is not already installed, it configures the same signed Dux Labs repository used by the existing VileOS setup. Package installation uses `--no-install-recommends`. It does not install a display manager, choose a GPU stack, change the account's shell, or apply distro configuration.

For an existing account when running as root:

```sh
./install.sh --user alice
```

Only dependency installation runs as root; binaries, browser-host registration, cache, and update configuration are installed under the selected user's identity. Root must select a non-root user explicitly.

Useful options:

- `--mode source`: install native build dependencies and build the locked workspace instead of using bundled binaries. An existing working Cargo toolchain is used; if neither Cargo nor rustup exists, the dependency step installs rustup. With rustup available, the installer provisions/runs its stable toolchain without changing the user's default toolchain.
- `--skip-dependencies`: the caller has already installed the required packages. Updates that need newly added dependencies should not use this flag until those dependencies are provisioned.
- `--defer-user-setup`: install binaries and their version stamp, but defer `vilefox install` until the caller has applied its dotfiles. This is the integration point for VileOS.
- `--repo-url URL --branch main`: configure where `vile --update` obtains future versions. If omitted, installation uses this checkout's `origin` when one exists. No URL is guessed, and there is no fallback to the old dotfiles repository.

The bundled installer verifies every binary and the version metadata against `SHA256SUMS` before installation. All programs are staged before replacement; filesystem errors during replacement roll back the changed programs. Updates preserve user configs and wallpapers. Existing processes keep running their current executable until restarted, as before. Checksums detect corruption; the configured Git repository is the trusted source of the software.

## VileOS integration

See [docs/VILEOS-INTEGRATION.md](docs/VILEOS-INTEGRATION.md). The ISO has **not** been switched to this repository yet. Its existing installation path remains unchanged until the new repository URL is supplied and integration is tested.

## Updates

The user command stays:

```sh
vile --update
```

`~/.config/vile/config.json` retains its existing `update_mode` (`binaries` or `source`). Repository configuration is separate, so palette/config rewrites cannot drop it:

```json
{
  "repository": "YOUR_ACTUAL_REPOSITORY_URL",
  "branch": "main"
}
```

Save that as `~/.config/vile/update-source.json`. The updater also accepts `/etc/viledesktop/update-source.json` as a system default for future users. `VILEDESKTOP_REPO_URL` and `VILEDESKTOP_REPO_BRANCH` override those settings for a command. The cached checkout is `~/.cache/vile/src/viledesktop`.

Both update modes use this repository's installer. New-version updates install dependencies by default, requesting sudo when necessary. `VILEDESKTOP_SKIP_DEPENDENCIES=1` is available for a caller that already handled dependencies, including the future APT integration. Never invoke nested APT operations from an APT transaction hook.

The APT hook and VileOS release-upgrade restrictions are deferred to the ISO integration step; they have not been installed on this machine or added to the current ISO.

## Build and refresh bundled binaries

```sh
# If native build dependencies are not installed:
sudo bash scripts/install-dependencies.sh source
# Use an appropriate current Rust toolchain, then:
./viledesktop/pack-dist.sh
```

The packer builds the locked workspace, copies all release binaries, and refreshes `VERSION`, `BUILT_AT`, and `SHA256SUMS`. It computes the version from the source/installer contents and works before the first Git commit. `--skip-build` packages an existing complete release build.

`dist/` and `Cargo.lock` are intentionally tracked. Cargo targets, caches, test output, logs, and local secrets are ignored. Do not hand-edit binaries without refreshing the version and checksum manifest.

## Checks

```sh
python3 tests/test_installer.py
cargo test --locked -p vile --manifest-path viledesktop/Cargo.toml
python3 -m py_compile scripts/*.py tests/*.py
bash -n scripts/install-dependencies.sh
```

Tests install into temporary homes, verify existing config preservation and deferred browser setup, and exercise checksum failure and rollback. They do not install host dependencies or change the user's real desktop.

See [docs/VALIDATION.md](docs/VALIDATION.md) for the prepared checkout's checks and remaining integration work.

## Wallpaper-colored folders

Add this section to `~/.config/vile/config.json` to regenerate folder icons
whenever VileColors applies a palette.

```json
"folders": { "enabled": true, "body": "color6", "tab": "color11" }
```

The default body slot matches the VileOS bar border. Both fills accept `color0` through `color15`, `background`, `foreground`, or
`cursor`. Run `vilefolders apply` to render the current cached palette
immediately, then select **VileFolders** in your desktop's icon-theme settings.
The generated theme inherits other icons from Papirus and hicolor. VileColors
records automatic rendering failures in `$XDG_CACHE_HOME/vile/vilefolders-error.log`
(default `~/.cache/vile/vilefolders-error.log`).

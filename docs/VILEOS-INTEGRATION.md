# Integrating the suite without changing first-login behavior

This is the integration contract for the next step, after the repository URL is supplied. No VileOS source or ISO has been changed as part of preparing this repository.

1. Obtain a specific reviewed suite revision from the real repository. Make it readable/traversable by the target setup user. A root-only temporary checkout cannot be executed by that user.
2. Keep the existing VileOS dependency/kernel/GPU/dotfile/theme/font/palette/login setup sequence. In particular, retain the package-owned niri session and the existing per-user default initialization.
3. Replace only the old `install_viledesktop_bins` step with:

   ```sh
   /path/to/suite/install.sh --user "$setup_user" \
       --skip-dependencies --defer-user-setup \
       --repo-url "$actual_suite_url" --branch main
   ```

   Omit `--skip-dependencies` if the caller has not already provisioned `scripts/runtime-packages.txt`. The script supports root callers but drops to the selected account for software installation. `HOME`, XDG config/cache, native-host paths, and version stamps must belong to that account.
4. Continue copying the current dotfiles and wallpapers, applying the initial palette, and running `vilefox install` at the same later point as today. Do not run `vile --refresh` in the installer chroot. Do not replace configs with updater defaults.
5. The LibreWolf global policy setup still needs the signed XPI. It is available from `viledesktop/vilefox/vilefox-signed.xpi` in the checkout, or from the setup user's `~/.local/share/vilefox/vilefox-signed.xpi` after that later registration step. Update any old payload path explicitly.
6. Install the real update-source URL as `/etc/viledesktop/update-source.json` for all users, alongside the setup user's generated configuration. Keep it separate from the shipped `config.json`, so copying the dotfiles cannot reset the update source.
7. Preserve the current `/etc/skel` creation and user-initialization behavior. The binary names, `~/.local/bin` paths, version-stamp location, native-host paths, and runtime defaults remain unchanged.
8. Before replacing the released ISO, test a clean install through first graphical login, another newly created account, both updater modes, and a no-change update. No public-remote fetch test can be completed until the actual URL/revision exists.

## APT-triggered desktop updating

Implement this during the integration step, not by running a privileged checkout from a random user's home. An APT hook should queue a controlled update after the package-manager locks are released. Install newly required system dependencies once as root, then run each selected user's `vile --update` under that user's identity with `VILEDESKTOP_SKIP_DEPENDENCIES=1`. Updates replace that user's suite binaries, not root's `~/.local/bin`. Desktop update errors must be logged and must not turn a successful Debian security update into a failed APT transaction. Serialize queued jobs so multiple APT invocations do not spawn overlapping updates.

## Staying on Debian Trixie

VileOS should retain explicit `trixie`, `trixie-updates`, `trixie-security`, and `trixie-backports` suites rather than moving aliases such as `stable`. Add and test the distro's release-switch policy during integration. A normal `apt full-upgrade` within Trixie is different from switching repositories to Forky; do not block ordinary dependency/security upgrades merely because that command was used. The suite's dependency installer already rejects unsupported base codenames, but that check alone does not prevent a system release upgrade.

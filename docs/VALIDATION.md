# Prepared checkout validation

Checked on Debian 13 amd64 on 2026-11-15:

- Built all seven binaries from the copied standalone Rust workspace with `cargo build --locked --release --workspace`.
- Rebuilt the changed CLI updater after its final Rust edits. All 13 CLI unit tests pass.
- Packaged the complete amd64 bundle and verified all entries in `dist/x86_64/SHA256SUMS`.
- All seven bundled executables resolve their shared libraries on the build host.
- A read-only APT simulation successfully resolved the runtime dependency manifest against the build host's configured Debian/Dux repositories. No dependency installation was performed on the host.
- All four installer tests pass: incomplete-bundle preflight; rollback after a mid-replacement filesystem failure; checksum-corruption rejection; and installation of the real suite into a temporary home while preserving a sentinel config.
- The real-install test verifies deferred browser registration, then runs the later `vilefox install` step used by VileOS. The native-host path points to that temporary user's binary, the signed XPI matches the source, and the pre-existing desktop config remains unchanged.
- The installed rebuilt CLI fails locally with an actionable message when no update source is configured. It does not fall back to the old dotfiles repository.
- Shell syntax and Python compilation checks pass. Build outputs, logs, and caches are ignored; the bundle and Cargo.lock are not ignored.
- The Git repository is initialized on main with no commits and no remote. No files have been staged or pushed. The legacy PRIMARYINSTRUCTIONS file and the old Debian/dotfiles install script are absent from the new repository.

The current VileOS source and ISO have not been modified by this extraction. No public repository URL has been supplied, so a public-remote update test, APT-triggered updating, release-switch restrictions, and a fresh ISO installation through first graphical login remain integration checks for the next step. No claim is made that those future changes have already been tested. The suite installer's defer option preserves the existing boundary: software is installed first, VileOS applies its existing defaults, and VileOS runs browser registration at its original later stage.

Bundled binaries are currently amd64 only. The existing architecture paths permit aarch64 source builds, but an ARM build has not been produced or tested here.

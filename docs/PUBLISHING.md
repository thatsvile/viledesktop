# Publishing this prepared repository

The local repository is initialized on `main`. It deliberately has no commits and no remote. Those operations are left to the maintainer.

Before publishing, review the sources, installer, dependency lists, license, and integration contract. `dist/x86_64/` contains the newly built binaries and their checksums; keep those files and `Cargo.lock` in the repository. Cargo `target/`, logs, caches, and local secrets are ignored.

The repository URL has not been invented or embedded. Once the repository is published, provide its actual clone URL for VileOS integration. The suite installer can then discover `origin` automatically or accept `--repo-url URL`. The ISO will need that URL recorded as a system default for all accounts as well.

For later desktop releases, run `./viledesktop/pack-dist.sh`, review the generated version/checksums, and publish the source and complete bundle together. Do not publish only some of the seven binaries. Running `vile --update` should be tested against the actual published branch before switching the released ISO to this repository.

No APT repository is required by this layout. A queued post-APT updater is a separate VileOS integration task; do not put an APT-calling update command directly inside a running APT transaction.

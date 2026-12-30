# Releasing

For the maintainer. A release is a tag `vX.Y.Z`; CI builds and publishes it. Nothing is
uploaded by hand.

## Steps

1. Start from an up-to-date `main` whose CI is green.
2. Bump the version: `version` under `[workspace.package]` in `Cargo.toml` and
   `version` in `flake.nix` (the `paquet` helper). Run `cargo update --workspace` so
   `Cargo.lock` follows, and nothing else changes in it. Set the `v=` of the two download
   blocks of `docs/install.md` (and the file name in their `sha256sum` comment) to the version.
   Set the site to the same version: `VERSION` in `site/docs.js` and the release link in every
   page's footer (`site/check.sh` checks they agree). The site reads the docs at that tag, so push
   the tag right after the merge.
3. In `CHANGELOG.md`, rename `## [Unreleased]` (or `## [X.Y.Z] - unreleased`) to
   `## [X.Y.Z] - YYYY-MM-DD` (the release day). Anything merged since goes under that section;
   later work starts a new `## [Unreleased]` heading above it.
4. Commit (`chore(release): X.Y.Z`), merge to `main`, check that CI passes.
5. Run the Release workflow by hand (Actions, Release, Run workflow) on that commit and wait for
   it to pass: the **packages** job, with its `pamtester` check, runs nowhere else, so the first
   real run must not be the tag.
6. Tag and push the tag (only the owner pushes):

   ```sh
   git tag -a vX.Y.Z -m "alpheus X.Y.Z"
   git push origin vX.Y.Z
   ```

7. Update the site to the release, in a follow-up commit on `main`
   (`chore(site): docs of vX.Y.Z`): `VERSION` in `site/docs.js`, the footers of `site/*.html`
   and the `<noscript>` link of `site/docs.html` (`site/check.sh` refuses a mismatch); add to
   the manifest the pages that exist at the tag, and a Features card for a new feature page.
   `site/check.sh` and `tests/site/manifest.test.mjs` read the docs as they are at that tag
   (`git archive`; `SITE_DOCS_DIR=<dir>` reads a folder instead), so the manifest grows at this
   step, never before the tag. It comes after the tag because the site deploys on every push to
   `main` touching `site/`, and the reader fetches the docs at the tag, which would 404 until
   the tag exists.

## What the workflow does

`.github/workflows/release.yml` runs on a pushed `v*` tag.

- **ci** (read-only): the whole of `.github/workflows/ci.yml` on the tagged commit, called as a
  reusable workflow. Every other job needs it: a red CI builds, packages and publishes nothing.
  main's own CI run is not relied on, since the next push to main can cancel it. That includes the
  headless suite, which has been flaky: when only that job is red, use "Re-run failed jobs" on the
  release run before re-tagging anything.
- **build** (read-only, after **ci**): checks that the tag equals the workspace version, that `flake.nix`
  carries the same one and that the CHANGELOG heading is dated, extracts the
  CHANGELOG section of that version (`.github/release/notes.sh`; it fails when the section is
  missing or empty, and points relative links at the files of the tag), builds the workspace in release mode on `ubuntu-24.04`, packages the programs listed in
  `.github/release/programs` and the shell scripts listed in `.github/release/scripts` (`alpheus-wm`, the default
  workspace and focus command, which `target/release` does not hold)
  (`.github/release/package.sh`: reproducible tarball, stripped binaries, the polkit unit, the keyring
  prompter's D-Bus services, both flavours of the lock's PAM service, `LICENSE`, `NOTICE`, `README.md`, `INSTALL`; the scripts go beside the programs, in `/usr/bin` for the packages)
  as `alpheus-X.Y.Z-x86_64-linux.tar.gz`, builds `alpheus_X.Y.Z_amd64.deb` and
  `alpheus-X.Y.Z-1.x86_64.rpm` from the same binaries (`.github/release/linux-packages.sh`:
  `dpkg-deb` and `rpmbuild`; the libraries the binaries link are required, the tools of optional
  modules only suggested; the lock's PAM service in `/etc/pam.d` as a conffile, the Debian flavour in
  the `.deb`, the Red Hat one in the `.rpm`; the keyring services as examples only, in `/usr/share/alpheus/examples` (not `/usr/share/doc`, which
  `tsflags=nodocs` skips), since installed they would take gcr's prompts from every user), writes `SHA256SUMS` over the three, and uploads them as a workflow
  artifact.
- **packages** (read-only): installs the `.deb` in clean Debian 13 and Ubuntu 24.04 containers and
  the `.rpm` in Fedora 42 with their own package manager, checks that every linked library
  resolves and runs `alpheus-launch --help`, then checks with `pamtester` that the lock's PAM service
  accepts a test user's password and refuses a wrong one. A package that does not install, or a PAM
  service that does not tell the two apart, blocks the release. The job's `pamtester` runs as root, so
  it proves the PAM stack, not the unprivileged `unix_chkpwd` path the real lock takes.
- **publish** (`contents: write`, the only job with it): creates the GitHub release with the
  CHANGELOG section as its notes and attaches the tarball, the `.deb`, the `.rpm` and `SHA256SUMS`.

A manual run (Actions, Release, Run workflow) does the **ci**, **build** and **packages** jobs: it publishes nothing
(**publish** needs a pushed tag), and the files are in the run's `release-files` artifact. Use it
to rehearse before tagging; the tag, `flake.nix` and dated-heading checks are skipped there, so a
`- unreleased` heading passes.

The release build uses a pinned Rust toolchain (`dtolnay/rust-toolchain@1.98` in
`release.yml`); bump it deliberately, in its own commit, not by following `stable`.

## Verify

- The release page lists the tarball, the `.deb`, the `.rpm` and `SHA256SUMS`, and the notes match the CHANGELOG section.
- `sha256sum -c SHA256SUMS` passes on the downloaded files.
- `nix build github:mornepousse/alpheus/vX.Y.Z#alpheus-demon` works.
- If a tag was wrong, delete the release and the tag (`git push origin :refs/tags/vX.Y.Z`),
  fix, and tag again; never move a tag that people may have downloaded from.

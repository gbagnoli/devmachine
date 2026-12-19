# Skillet releases

Run commands from `skillet` on a clean `master` checkout with Cargo,
Git and cargo-release available on PATH. No exact cargo-release version is required.

```sh
./release         # Next patch
./release minor   # Next minor
./release 0.2.0   # Exact stable version
```

The script runs workspace Clippy with warnings denied, then all workspace unit
tests. A failure stops it before `git push` or `cargo release`. Cargo-release
performs the selected version bump, creates the release commit and annotated
tag, and pushes them. It does not publish crates. The script installs nothing. CI runs the full validation suite
and publishes the source release. uCore image builds follow devmachine `master`.
The next scheduled image build picks up merged changes, or you can dispatch
the ucore-images build manually.

For a preview, invoke cargo-release directly without `--execute`:

```sh
cargo release 0.2.0 --workspace --isolated --config release.toml --no-publish --no-push
```

Before publishing the first release, enable release immutability in GitHub.
Never move or reuse a release tag. Inspect partial failures before retrying.

## Prereleases

For a prerelease, use `cargo release 0.2.0-rc.1 --workspace --isolated --config release.toml --no-publish --no-push --execute`.
The workflow marks its GitHub release as a prerelease.

CI tests the currently installed tool against temporary Git repositories and a local bare
remote: dry-run preservation, patch/prerelease tags, lockfile consistency,
branch refusal and unchanged remote refs. Run that check explicitly with
`python3 tools/tests/cargo_release_acceptance.py` in a compatible tool environment.

To check locally built release binaries too, add
`--binary-dir target/x86_64-unknown-linux-musl/release` to the validator command.
Artifact paths follow the explicit Cargo target directory used for that build.

Public bundle commands: [image bundles](image-bundles.md).
Compatibility policy: [design](../../../../design/skillet-releases.md).

## Executable release assets

Both musl targets publish `skillet-<target>.tar.gz` containing the generic CLI,
all host executables and `release.json` with the tested version and commit.
Each archive has a matching `.sigstore.json` GitHub build attestation bundle.
CI attests only after full checks and source/binary identity verification.
Host automatic download and activation are still under implementation.

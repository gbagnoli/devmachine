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
Build from the locked workspace with the generic x86_64 target. Leave CPU
tuning to runtime dispatch. Release CI inspects the optimized generic X25519
path for instructions that would crash older CPUs during HTTPS startup.

## Automatic host updates

Boot one signed image containing the release-update protocol and the packaged
GitHub CLI verifier first. Explicit production host declarations select stable
patch updates. Base apply installs the update timer only on that bootstrap image.
The timer checks hourly with up to 15 minutes of jitter, with an additional
check after boot. Minor changes and prereleases require a separate operator upgrade.

```sh
sudo skillet update check
sudo skillet update run
sudo skillet update recover
sudo skillet update rollback
systemctl status skillet-release-update.timer
journalctl -u skillet-release-update.service
sudo journalctl -b -u skillet-full-apply.service -u skillet-syncthing-initialize.service
```

Checks verify the newest compatible release without activation. Activation uses
the canonical host apply order and existing encrypted credentials, with no vault
access or secret delivery. Optional units without retained credentials are skipped.
A package or configuration incompatibility stops application and requires recovery.
The updater does not install OS packages or roll application data back.

Interrupted staging is cleaned up by recovery. Interrupted/failed activation is
retried with the verified staged pair. The durable transaction blocks unrelated
apply until recovery finishes. If a newer booted image includes the pending
revision, recovery converges with that image instead. A completed promotion is
retired by the existing signed-image ancestry mechanism when the image catches up.
If recovery reports a failed apply unit, inspect that unit and its declared
dependencies in the current boot journal before retrying recovery.
To stop future polling, run `sudo systemctl disable --now skillet-release-update.timer`.
Canonical base apply enables it again while the host selects stable patch updates.

## Update outcome metrics

The updater owns a one-minute collector that uses the existing local Datadog
socket. It needs no additional credentials. It reports these per-host gauges.

- `skillet.release_update.success_total`
- `skillet.release_update.failure_total`
- `skillet.release_update.rollback_total`
- `skillet.release_update.last_rollback_timestamp`
- `skillet.release_update.last_success_timestamp`
- `skillet.release_update.last_failure_timestamp`
- `skillet.release_update.recovery_required`

Image rollback is counted separately from a successful candidate update.
Totals are persisted and repeated recovery of the same transaction does not
increment a result twice. A normal check with no update does not increment them. Failed scheduled download
or provenance checks increment the failure total without requesting recovery when
no activation transaction has started.
Recovery-required is 1 for a failed transaction or a transaction whose coordinator
has exited, including across reboot. A live recovery coordinator suppresses the
interruption signal while it retries; completed recovery removes the transaction.
Malformed state fails collection instead of reporting a healthy zero.

Use `sudo skillet metrics release-update --dry-run` to inspect local values.
The [monitor JSON](release-update-recovery-monitor.json) provides a MINOR warning
after five minutes of outstanding recovery, with priority P4 and a severity tag.
Its critical threshold is above this boolean gauge's range, so it remains a
warning. Add your notification destination when installing it in Datadog. The
monitor is supplied as configuration and is not automatically created in Datadog.

To request image recovery for a failed activation, use `sudo skillet update rollback`.
It requires an update-capable booted image and reconverges retained configuration.
For a completed update with no pending transaction, the existing workstation
`skillet apply HOST --rollback-promotion` selects the image executables. Neither
command restores older application data or silently migrates an incompatible schema.

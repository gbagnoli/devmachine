# Skillet release self-update

## Scope and order

1. CI publishes immutable, matching x86_64 and ARM64 executable archives, release
   identity and GitHub build attestations after full release checks.
2. Implement opt-in polling and verification in Rust. Trust the exact repository,
   release workflow, tag and commit, not a checksum downloaded beside an archive.
   Permit stable patch updates within the configured minor channel only. Reject
   prereleases, downgrade, incompatible architecture and mismatched host pairs.
3. Activate from retained host credentials using canonical apply ordering with no
   vault access or secret delivery. Reuse shared deployment locking, temporary
   execution scopes and promotion ownership. Journal interrupted activation and
   refuse subsequent writes until explicit recovery. Preserve rollback evidence.
4. Verify success, atomically select the pair, and let signed image ancestry
   retire the promotion. Configuration and persistent data are not automatically
   rolled back by selecting an older executable.
5. Named disposable VM acceptance covers invalid provenance, corrupted archive,
   failed preflight, absent credentials/packages, activation failure, interrupted
   staging/activation/selection, concurrent workstation apply, reboot recovery,
   rollback, repeat polling and signed image takeover. Full apply recovery also
   exercises a declared systemd dependency that runs its one-shot initializer
   twice, including a failed activation and retry while the update receipt blocks
   image-owned writers.

## Status

CI publishes both native musl architectures with provenance bundles. The host
implementation now includes explicit stable-patch selection, the update and metrics
timers, retained-credential orchestration, pre-staging ownership receipts, durable
writer refusal, hash-checked recovery, image rollback and image-ancestry handover.
A bootstrap image provides protocol v1 and the packaged GitHub CLI verifier.
No vault access or secret delivery is performed by update commands.
Full apply now reuses the temporary executable when a selected Syncthing
consumer requests its initializer again. Physical recovery on Joey and Clamps
used a temporary systemd override. Verify a subsequent release with the corrected
coordinator installed and the workaround removed.
Credential preflight now applies ordered systemd list resets and observes only
the final retained inputs. Regression coverage passes; this correction still
requires deployment and recovery acceptance on the affected physical host.

The native metrics collector reports persistent success/failure/rollback totals,
timestamps and an outstanding-recovery gauge through the existing Agent socket.
The MINOR monitor JSON is a warning-only P4 template with no notification target;
it has not been installed in Datadog.

## Acceptance

The ownership-checked clamps/ui-relay-boot VM passed live apply lock contention,
lock reuse, failed activation preserving selection and temporary override cleanup.
The dedicated clamps/release-updater VM passed missing prerequisites and inputs,
failed activation, interrupted staging/application/selection/cleanup, corruption
rejection, repeat recovery and nonduplicated outcome metrics. A real reboot
preserved the interrupted activation journal and outcome counters. Recovery
cleared the gauge, explicit image rollback reconverged, and simulated descendant
image metadata retired the promotion without revival after image rollback.
The fixture uses synthetic executables and a writable image overlay. The reboot
and post-reboot cases ran across factory CoreOS and a previously staged uCore
image; they do not establish signed publication or production service health.

Formatting, strict Clippy, workspace all-target tests, Joey Fedora repeat apply,
and shared image recipe validation passed. Results and fixture limitations are
recorded in the acceptance archive.

Remaining deployment gates are real GitHub attestation issuance and verification,
boot of the published signed bootstrap image on each supported architecture,
production retained-input activation and actual Datadog cloud ingestion. No
physical host has been activated by this work. The monitor template is available
for installation when the gauge first reports from physical hosts.

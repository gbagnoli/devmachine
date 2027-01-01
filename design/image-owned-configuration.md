# Direction: image-owned service configuration

btrbk has an image-owned pilot with scoped native VM acceptance. Kexec activation,
HA backup/export freshness and NUT collector definitions now join the image bundle;
published-image and physical migration acceptance remain
explicit gates for changing their owners.
Signed host releases bind Skillet binaries and public static configuration.
Application image pinning remains deferred. Reuse canonical declarations and pure rendering for
build output; do not run machine-observing apply during image construction.

Runtime retains private inputs/credentials, provider enrollment, actual storage
preparation, first-use initialization and application data. Builds must need no
vault, production host or private values. Vendor files live under `/usr` where
supported, with explicit migration of earlier `/etc` and mutable binary overrides.
Each output has one owner. Image rollback never implies application-data rollback.

Applications currently retain moving stable/latest channels and registry updates;
digest-based release promotion is deferred. Static unit ownership can move
independently. Clamps uses daily kexec at 05:30 Europe/Paris and a normal firmware
reboot on the first Sunday of each month. Supervised physical staged-image kexec
passed on 2026-11-08 with an unchanged kernel version; different-kernel physical
acceptance remains separate. Retain an explicit full firmware reboot method.
The `skillet_kexec` crate owns activation convergence and guest runtime behavior.
Hosts opt in through their canonical service declarations; Clamps declares it.
Base and full apply reconcile the definitions and enable only selected host timers.
Definition convergence records a successful systemd reload so interrupted
installation retries the reload. No separate installation command is needed.
The opt-in activation service now coordinates staged activation with cooperative
Skillet writers and the existing staging daemon. It uses native OSTree locking
and private mount access to finalize the selected deployment. Once `/etc` is
finalized, a boot-local gate refuses further managed writes until reboot, even
after worker failure; unloading the kernel alone cannot undo that merge boundary.
Cleanup restores the staging daemon's temporary mask. Other administrative tools
must observe the maintenance boundary. Remote multi-phase apply may be interrupted
and retried after reboot; its complete sequence is not an atomic transaction.
Manual and scheduled kexec share a 30-minute runtime bound. OSTree preparation
and shutdown consume the same budget, and early timeout cleanup can unload the
kernel while shutdown is still running. A managed service drop-in extends the
limit on existing images while preserving exact vendor unit migration checks.
Firmware/TPM policy changes remain supervised. Remote apply uses its verified
workstation runner through scoped runtime systemd overrides for the transaction.
On a promotion-capable image, successful remote apply atomically selects a
root-owned generic/host binary pair under `/var`. Persistent units continue to
invoke the immutable `/usr/bin` entries. They execute the selected pair until
the running signed image's Git ancestry contains the selected revision. A
root invocation records durable retirement so OS rollback does not resurrect
the old pair. Failed applies leave the prior selection intact.
`--no-promote` keeps staging temporary. `--no-deploy` uses the selected host
default without upload. Rollback clears the selector independently of vault
availability. The apply lock serializes promotion and rollback.

[Implementation slices and acceptance](../plan/IMAGE-OWNED-CONFIGURATION.md).

Image bundles are assembled from supplied clean, matching generic/caller binaries
and the canonical public service declaration. Output includes `/usr/bin`
binaries, selected btrbk vendor artifacts, optional maintenance/collector vendor
units with disabled presets, and `/usr/share/skillet/release.json`
recording exact source revision and all artifact hashes/modes. A signed
ancestry artifact built from the full source checkout governs promotion retirement.
The confined tailnet UI broker and host-loopback UI relays read promotion state
through a dedicated SELinux label. The relay policy requires the tailnet UI
policy loader, which defines the shared labels and repairs retained labels
before either consumer starts. Publication labels the pending selector before
the atomic rename. A separate executable label permits re-exec of the promoted
binaries in each consumer's own domain. Both consumers have read-only access
to the selector.

No apply is executed to discover output, and no private input
is accepted. CI consumes a full source commit rather than a moving branch; the
receipt identifies actual binary bytes without promising bit-identical rebuilds.
The version/commit dependency lock and published source releases follow the
[Skillet release contract](skillet-releases.md).
Mutable `/var/usrlocal` references retain operational ownership until a separately
tested precedence/override migration; candidate image artifacts do not silently
replace those consumers. btrbk is the first static-service pilot: its verified
migration switches the snapshot service to the image caller, while general apply
and bootstrap references retain their existing owners.

Kexec, HA backup/export freshness and NUT collectors share pure unit rendering
between release assembly and runtime ownership validation. Every host image may
ship their disabled definitions; caller opt-in and credential-gated monitoring
still own activation. Runtime never rewrites vendor files. Existing images retain
the legacy installer until the vendor group appears. Partial or mismatched groups
fail closed, so image and delivered runtime definitions must agree. Known generated
`/etc` definitions are archived after complete preflight, with legacy receipts
validated for kexec/NUT. Old HA installers had no receipt; exact known generated
bytes identify their overrides. Unknown edits require explicit inspection.
NUT's UPS selection/socket remain in a root-only runtime environment file.
Home Assistant monitoring adds its Agent requirement through a runtime
service drop-in. This preserves the exact unit definitions used to validate
older images and retire generated overrides.
Runtime apply/credential delivery and unrelated application units keep their owners.

## Normal reboot selection

Clamps, Joey, and Roberto select normal firmware reboot after the successful
daily staging check when an update is staged. Their host profiles declare
separate overnight staging windows to avoid rebooting together. Physical kexec hangs and no observed speed
benefit justify retaining kexec only as an explicit optional mode. Both modes
retain maintenance exclusion, login/inhibitor and backup checks. Normal reboot
explicitly disables systemd automatic kexec/soft-reboot selection. Apply installs
the activation hook without requesting a reboot. The historical `ucore-kexec`
monitoring tag remains stable across mode changes.

## Donbot weekly kexec

Donbot keeps staging at 05:30 Europe/Madrid every day and separates activation
from the staging result. The weekly Tuesday 06:30 timer selects the supervised
kexec worker. Deployment selects the worker without enabling unattended
handoff. A timer start requires the operator's persistent automatic reboot
marker. The service rechecks permission on every invocation, accepting that
marker or a one-use marker in `/run` for a supervised trial. Preserve local
firmware holds. The other hosts keep their existing reboot schedules.

The weekly service requests update-only mode. Even a first-Sunday manual
trial must have an eligible deployment and cannot select a firmware reboot.
A read-only readiness check gates the service before activation. A runner
predating that command cannot satisfy the gate. The worker repeats checks at
handoff, retaining the maintenance lock, deployment selection, kernel ownership
and inhibitor checks. Only a physical trial with a recovery console can establish
whether this avoids the observed Donbot hang.

An explicit root `skillet kexec now` request is scoped to a single update.
The caller runs readiness before starting a transient worker. That worker
owns the load, private mount namespace, timeout and independent cleanup even
if SSH disconnects. Interactive logins may remain open for the manual handoff.
Check shutdown inhibitors separately from logins before finalization and
again before handoff. Only the manual command accepts `--force` to skip
operational deferrals. Deployment selection, ownership, maintenance exclusion
and kernel verification apply in both paths. A manual request leaves the
weekly timer and persistent operator hold unchanged.

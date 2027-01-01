# Controlled OS reboot service

Select the staging calendar and activation method in the canonical host
profile. The shared profile runner installs the selected policy in both base
and full apply. Donbot uses [weekly kexec](#donbot-weekly-kexec).
The shared CLI delegates worker/cleanup commands to the same crate.

Deploy and apply normally:

```sh
cargo run --release -p skillet -- apply clamps
```

Image bundles ship the activation/reboot services and maintenance timers under
`/usr/lib/systemd/system`, disabled by default. Apply verifies image definitions,
retires known runtime overrides and enables the selected host timers without
starting a reboot. Older images retain the legacy installer until upgraded.
There is no separate `kexec install` step.

Clamps, Joey, and Roberto use `skillet-reboot-activate.service`: successful
completion of the daily OS update check requests a normal firmware reboot
only when a deployment is staged. Apply installs the hook without rebooting.
Both legacy independent reboot timers remain disabled. Logged-in users, shutdown
inhibitors, active backups and configuration writers defer activation.

Inspect with `systemctl status skillet-reboot-activate.service` and
`journalctl -u skillet-reboot-activate.service`. To pause automatic reboots:

```sh
sudo systemctl mask --runtime --now skillet-reboot-activate.service
```

Unmask that service to resume. Missed staging runs do not catch up at boot.
Clamps stages at 06:30 Europe/Paris, Joey at 01:30 Europe/Madrid, and Roberto at
03:00 Europe/Madrid.
The normal worker uses the retained `kexec firmware-reboot` CLI command, with
systemd automatic kexec and soft-reboot selection explicitly disabled. Native
OSTree shutdown handles pending deployment finalization.

## Firmware trial development

The normal staging hook can use GRUB trials when `/etc/skillet/boot-trials`
exists. Keep this opt-in limited to disposable VMs until the
[interruption and physical acceptance gates](../../../plan/FAILED-BOOT-RECOVERY.md)
are closed. Both deployments need the new Skillet release and the image-owned
GRUB/initramfs assets. The trial uses the normal signed candidate entry with
an additional initramfs deadline and two attempts.

Boot completion waits up to five minutes for concurrent boot-time
configuration applies to release the maintenance lock. Other lock errors
fail immediately. The systemd start timeout also allows time to record the
outcome after taking the lock.

The boot completion journal is available through
`journalctl -u skillet-boot-trial-complete.service`. A healthy trial records its
digest in `/var/lib/skillet/boot-trial-success`. After fallback, the failed digest
is recorded in `/var/lib/skillet/boot-trial-quarantine` and scheduled staging is
skipped. Review the failed digest and verify the booted deployment is the default
before explicitly clearing quarantine. A leftover GRUB trial environment also
blocks staging until reconciliation has finished.

## Daily kexec mode

`ServiceConfig::Kexec` remains available for explicit caller opt-in. Clamps no
longer selects it. The following handoff and recovery details apply only to that
mode.

The service selects the current pending deployment, or the booted deployment when
none is pending. It uses OSTree's native OFD sysroot lock to check for a concurrent
transaction, then runtime-masks/stops the existing staging daemon before finalizing.
It uses a private mount namespace for writable sysroot access. Cleanup restores
its temporary daemon mask; normal reboot also clears runtime masks.

Skillet apply, credential installation, SMTP preparation and access finalization
participate in shared configuration exclusion. Activation takes exclusive exclusion.
After staged `/etc` finalization, a `/run` gate refuses further managed writes until
reboot, even if the activation worker fails. A failed handoff unloads the kernel,
but operators must reboot before resuming configuration. Do not bypass the gate or
edit `/etc` manually during activation. Other root tools are outside this cooperative
protocol. A remote multi-phase apply interrupted between phases must be retried
following reboot; it is not an atomic transaction.

OS kexec activation follows successful completion of
`rpm-ostreed-automatic.service`, after it has staged an update. With no staged
deployment, activation exits without rebooting on ordinary days. On the first
Sunday of each month, the same staging completion requests a normal reboot even
when no update was pending. Both the old daily kexec timer and the separate monthly
firmware-reboot timer are disabled, so there is one activation after staging.
Logged-in users are detected before deployment finalization, so activation safely
defers and the staged update remains available for a later automatic staging run.
If a login or other inhibitor races with the final kexec request after finalization,
the next run can reuse the finalized default deployment. An active HA export or
btrbk job also refuses activation before deployment finalization.
Monitor uptime over seven days and host availability.
Skillet schedules the rpm-ostreed staging timer daily at 06:30 Europe/Paris,
replacing vendor boot-relative intervals and random delays. Missed runs do not
catch up immediately on boot or apply. Kexec
starts after successful staging on ordinary days; the first Sunday takes the
normal reboot path after that staging run. The exporter runs at 04:00 and btrbk
on the hour. The idle check does not prevent an independently started backup
from beginning afterwards.

Inspect schedules with `systemctl list-timers --all 'skillet-*reboot*' 'skillet-kexec*'`.
To pause update-triggered activation temporarily, use
`sudo systemctl mask --runtime --now skillet-kexec-activate.service`; unmask it
to resume. This pauses both update activation and the monthly reboot. A pending
update remains staged and is retried after activation resumes.
[reboot policy](../../../plan/IMAGE-OWNED-CONFIGURATION.md).

The service loads the uniquely matching signed kernel and initramfs, then requests
graceful kexec respecting shutdown inhibitors. Its independent `ExecStopPost`
unloads only a kernel associated with its own boot and invocation. Both scheduled
and immediate kexec allow 30 minutes from worker startup through shutdown.
This is a maximum, so a ready machine proceeds immediately. On timeout, cleanup
can unload the prepared kernel even during a slow shutdown. Cleanup failures remain visible in
the journal and retain the ownership marker, preventing another attempt.

The ownership marker is under `/run`; neither it nor an armed kernel survives a
power loss. The ordinary OSTree bootloader entries remain available for firmware
boot. Rebooting does not restore application data changed by an OS update.

After apply, verify the scheduled limit with
`systemctl show skillet-kexec-activate.service -p RuntimeMaxUSec`.
Inspect failures with `journalctl -u skillet-kexec-activate.service`. Do not remove
an unresolved marker or unload a kernel until ownership has been investigated.

## Donbot weekly kexec

Donbot stages OS updates daily at 05:30 Europe/Madrid. Its Tuesday 06:30
window selects a pending update for kexec. There is no catch-up on boot, no
activation attached to the daily check, and no first-Sunday firmware fallback
in this mode. Automatic activation requires `/etc/skillet/allow-automatic-reboot`.
Leave that file absent for supervised trials. A skipped timer is expected
while the hold is in effect.

Use a regular full `skillet apply donbot` from a clean build with promotion
support, or boot an image containing the new runner. A temporary runner can
write the timer while leaving the image's service executable on an older
version. Before scheduling a handoff, check the actual systemd runner on
Donbot:

```sh
sudo /usr/bin/skillet kexec now --help
sudo /usr/bin/skillet kexec check
systemctl cat skillet-kexec-activate.service skillet-weekly-update-reboot.timer
systemctl show skillet-weekly-update-reboot.timer -p Unit -p ActiveState -p ConditionResult
systemctl show rpm-ostreed-automatic.service -p OnSuccess
rpm-ostree status
```

The check is read-only and returns nonzero on deferral. It reports the update
candidate before checking logins. Verify that the service includes the update-only
policy and preflight, that the timer targets `skillet-kexec-activate.service`
and that daily staging has no activation hook. An older image runner can
reject the new command. Update the image runner before the trial in that case.
Logged-in users defer scheduled activation, including your own SSH session.
The supervised command below accepts that session. Neither the check nor
the VM tests establish that the physical machine can complete the handoff.

### Supervised trial

Arrange console and power recovery first. Finish applies and backups, and tell
other users to save their work. From Donbot, run this **only when ready for
immediate downtime**:

```sh
sudo skillet kexec now
```

This runs the update readiness check while allowing interactive logins,
including SSH. It respects backups and blocking shutdown inhibitors. Stay
connected while it runs. The handoff disconnects all sessions. The command
does not opt you into the weekly timer.

`sudo skillet kexec now --force` skips the operational preflight, including
backup and shutdown inhibitor checks. It can interrupt active writes. Root,
an eligible OSTree deployment, exclusive ownership, trial protection and the
signed kernel load are still required. Neither command falls back to firmware.

If the command stops, read the failed check and suggested action in the
terminal. Use `rpm-ostree status` to check for a pending deployment and
`systemd-inhibit --list` to identify a shutdown blocker. If a signed load
fails, inspect `sudo journalctl -k -b` and the selected deployment's boot
entry. If `/run/skillet-maintenance/finalized` exists, Skillet holds further
configuration writes until reboot. Keep the marker in place and arrange a
supervised normal reboot with console access if the handoff cannot complete.

After reconnection, check the booted deployment, `uname -r`, `systemctl --failed`
and `journalctl -b -1 -u skillet-kexec-now.service`.

After a successful supervised trial, opt into weekly attempts by creating
`/etc/skillet/allow-automatic-reboot` and running
`sudo systemctl enable --now skillet-weekly-update-reboot.timer`. To pause,
remove the opt-in file and disable the timer with `--now`. The service rechecks
permission at each invocation. A firmware reboot uses its own service and any
local operator holds on it still apply.

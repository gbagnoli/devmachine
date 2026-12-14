# Home directories on fleet Btrfs storage

Move the home tree to a dedicated subvolume at `/var/lib/data/home`.
Bind it to `/var/home` on uCore and mount it at the stock `/home` location
on MicroOS. On Donbot this moves home off the 32 GiB XFS root mirror.
Clamps and Joey share one backing filesystem between OS and data, so the
subvolume provides separate management without adding free disk space.

Donbot’s Btrfs-backed home is delivered by operator confirmation on December 14.
The other profiles and Clamps live migration remain deferred.

## Fresh installations

1. The mirrored Donbot installer now seeds the Btrfs home from Ignition's
   account files and requires the mount before normal userspace starts. Verify
   that bootstrap SSH keys are usable on first boot. A Donbot reimage still
   wipes both selected disks.
   Extend the single-disk uCore and MicroOS Combustion profiles separately.
   Honour the platform's existing home mount and early boot ordering.
2. Verify a fresh Donbot-layout VM, a single-disk uCore VM, and a MicroOS
   VM. Boot twice and verify SSH, account ownership, SELinux, writes from
   Homebrew and rootless Podman, and persistence across OS updates.
   Verify Donbot with either surviving Btrfs member.

## Existing Clamps

1. Inspect the active mounts, destination, disk health, logins, rootless
   containers and nested mounts. Validate the recovery path before cutover.
2. Stage a complete copy on Btrfs, preserving numeric ownership, ACLs,
   xattrs, hardlinks and SELinux labels. Stop home writers, perform a final
   sync and verify content and metadata. Activate the mount during a
   maintenance window with a management session independent of the old home.
3. Keep the original tree on disk until independent SSH login, Homebrew,
   personal Syncthing, rootless Podman and a reboot pass. Preserve a documented
   rollback mount path. Remove the old copy only after verification and
   explicit approval.

Home contents are outside the existing Syncthing leaf's btrbk snapshot
selection. Decide home backup coverage explicitly.

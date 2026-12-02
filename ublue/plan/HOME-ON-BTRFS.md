# Home directories on fleet Btrfs storage

Move the home tree to a dedicated subvolume at `/var/lib/data/home`.
Bind it to `/var/home` on uCore and mount it at the stock `/home` location
on MicroOS. On Donbot this moves home off the 32 GiB XFS root mirror.
Clamps and Joey share one backing filesystem between OS and data, so the
subvolume provides separate management without adding free disk space.

## Fresh installations

1. Extend both uCore storage profiles and the MicroOS Combustion profile.
   Prepare the home subvolume and mount before any account or home consumer
   writes to it. Preserve bootstrap SSH keys and ownership installed during
   provisioning. Honour the platform's existing home mount and early boot
   ordering, including MicroOS's stock home subvolume.
   The Donbot installer must distinguish a fresh data mirror from a reimage
   that retains an existing mirror. In the retained-data profile, verify
   both selected disk identities and the expected Btrfs filesystem before
   rewriting the OS partitions. Attach the retained home during provisioning
   and preserve its account files. A normal boot-time bind mount alone would
   hide bootstrap SSH keys written into the root-backed home by Ignition.
2. Verify a fresh Donbot-layout VM, a single-disk uCore VM, and a MicroOS
   VM. Boot twice and verify SSH, account ownership, SELinux, writes from
   Homebrew and rootless Podman, and persistence across OS updates.
   Verify Donbot with either surviving Btrfs member.

## Existing Clamps and Donbot

1. Inspect the active mounts, destination, disk health, logins, rootless
   containers and nested mounts. Validate the recovery path before cutover.
2. Stage a complete copy on Btrfs, preserving numeric ownership, ACLs,
   xattrs, hardlinks and SELinux labels. Stop home writers, perform a final
   sync and verify content and metadata. Activate the mount during a
   maintenance window with a management session independent of the old home.
3. Keep the original tree on disk until independent SSH login, Homebrew,
   personal Syncthing, rootless Podman and a reboot pass. Preserve a documented
   rollback mount path. Remove the old copy only after verification and
   explicit approval, then check reclaimed space on Donbot's root mirror.

Home contents are outside the existing Syncthing leaf's btrbk snapshot
selection. Decide home backup coverage explicitly.

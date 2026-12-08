# Joey Pi 5 follow-up

Joey is running on its final 1 TB NVMe. The operator reported regular apply
working. Signed Pi 5 uCore, the base apply and the Btrfs data mount were observed
during installation. Homebrew and dotfiles were repaired on the live host and
restored in the shared Ignition fragment. The spare-media work order, Boxy parity
inventory and MicroOS rehearsal are in the [historical plan](archive/JOEY-MIGRATION.md).
See the [installation guide](../butane/JOEY-PI5.md) and [dated evidence](archive/ACCEPTANCE.md).

## Remaining physical acceptance

- During a supervised update, boot a second signed image with a different
  kernel. Verify each OSTree entry selects its own DTB, wired SSH and keyboard
  work after the switch and rollback, and both warm reboot and cold boot succeed.
  Keep the rescue microSD and pinned fallback until those checks pass.
- On separate test media, start with a stale clock and verify unattended NTP
  synchronization precedes registry TLS and signed uCore bootstrap. Confirm
  base apply, the Btrfs mount and the restored user bootstrap units.
- Verify wired and Wi-Fi boot profiles on the final installation. Check
  actual client DNS, exit-node routing and remote management. Joey has no DDNS
  writer.
- Verify any retained Boxy application state against the archived parity
  inventory, including Pi-hole settings and Syncthing identities, folders and
  ACLs where relevant. Check snapshot retention and off-machine recovery,
  authorized file UI operations and Datadog ingestion from Joey.

## Deferred MicroOS work

The historical plan preserves the stock MicroOS Combustion VM results and the
unfinished ARM64 full-service, hardware and managed VM lifecycle gates. Resume
them if MicroOS is selected for a separate trial.

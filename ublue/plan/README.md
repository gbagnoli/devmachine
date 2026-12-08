# Active plans

Only unfinished implementation and acceptance belongs here. Commands live in
[crate guides](../skillet/crates/host-profiles/README.md), decisions in
[design](../design/README.md), and previous milestones/evidence in
[the archive](archive/README.md). [Acceptance log](archive/ACCEPTANCE.md).

| Area | Current work |
| --- | --- |
| Clamps | [Production status and remaining follow-ups](CLAMPS-MIGRATION.md), [source parity](CLAMPS-PARITY.md) |
| Image ownership | [Post-production build-time Skillet and daily reboots](IMAGE-OWNED-CONFIGURATION.md) |
| Networking | [Static profiles and physical adoption](HOST-NETWORKING.md) |
| Firmware | [Clamps supervised firmware/BIOS maintenance](CLAMPS-FIRMWARE.md) |
| Encryption | [TPM/recovery acceptance](TPM-ENCRYPTED-ROOT.md), [automatic failed-boot recovery](FAILED-BOOT-RECOVERY.md) |
| File browsing | [Quantum replacement and phone trial](FILEBROWSER-QUANTUM.md) |
| UIs | [Private UI/browser acceptance](GENERIC-PRIVATE-UIS.md) and [Donbot dual access](DONBOT-DUAL-UI.md) |
| DDNS | [Rotation and post-reboot publication](CLAMPS-CLOUDFLARE-DDNS.md) |
| Monitoring / UPS | [Agent and UPS recovery follow-ups](CLAMPS-DATADOG.md), [Clamps switch monitoring](NETWORK-SWITCH-MONITORING.md) |
| SMTP | [Sender checks and separate enhancements](CLAMPS-EMAIL.md) |
| UniFi | [Sustained adoption and independent backups](CLAMPS-UNIFI.md) |
| Refactor | [Parked backend/CI checks and artifact audit](SKILLET-REFACTOR.md) |
| Dependencies | [Upstream maintenance warnings](DEPENDENCY-MAINTENANCE.md) |
| Joey | [MicroOS VM and Raspberry Pi 5 migration](JOEY-MIGRATION.md) |
| Roberto | [Raspberry Pi 4 installation and acceptance](ROBERTO.md) |
| Home directories | [Fleet Btrfs home mounts and live migration](HOME-ON-BTRFS.md) |
| Donbot | [Magiusstaff cutover first](DONBOT-MIGRATION.md#magiusstaff-syncthing-cutover), then [Usenet trial](DONBOT-USENET.md). [Source inventory](DONBOT-INVENTORY.md) |
| Recovery console | [Donbot iDRAC operational verification](DONBOT-IDRAC-CONSOLE.md), deferred |
| Media cache | [Advanced Jellyfin Caddy cache](JELLYFIN-CADDY-CACHE.md), parked |
| Optional service | [Home Assistant](HOME-ASSISTANT.md), [home automation companions](HOME-AUTOMATION-INTEGRATIONS.md) |

Completed refactor slices, baseline audit, snapshots and storage/credential
milestones are archived. Their remaining gates are retained in the active
trackers above; historical success does not close new host/backend acceptance.

# Skillet work index

Use the [operating guides](../skillet/crates/host-profiles/README.md) for
commands and [design](../design/README.md) for architecture. The
[archive](archive/README.md) keeps earlier work orders and the
[acceptance log](archive/ACCEPTANCE.md) records dated results and their scope.

## Current deployments and cutovers

| Work | Next open step |
| --- | --- |
| [Roberto](ROBERTO.md) | Verify signed ARM64 publication and prepare Pi 4 Ignition before the SSD installation. |
| [Donbot](DONBOT-MIGRATION.md) | Complete the [Magiusstaff cutover](DONBOT-MIGRATION.md#magiusstaff-syncthing-cutover), then run the [Usenet provider trial](DONBOT-USENET.md). |
| [Home Assistant Companion](HOME-ASSISTANT.md#native-companion-relay) | Verify deployment, then accept the relay through Clamps and Donbot on cellular. |

## Remaining acceptance and operations

| Area | Open checks |
| --- | --- |
| [Joey](JOEY-MIGRATION.md) | Signed-image update and rollback, stale-clock bootstrap, and final-install networking and services. |
| [Clamps](CLAMPS-MIGRATION.md) | Replacement-SSD service, backup and recovery follow-ups. See [source parity](CLAMPS-PARITY.md) for retained Chef behaviors. |
| [Image-owned configuration](IMAGE-OWNED-CONFIGURATION.md) | Signed rollout, reboot and binary promotion. See the [ownership inventory](IMAGE-OWNERSHIP-INVENTORY.md). |
| [Host networking](HOST-NETWORKING.md) | Physical profile adoption and recovery. |
| [TPM root](TPM-ENCRYPTED-ROOT.md) | Offline boot, rollback and independent recovery on the replacement SSD. |
| [Private UIs](GENERIC-PRIVATE-UIS.md) | Browser and deployment checks, including [Donbot dual access](DONBOT-DUAL-UI.md) and [Quantum](FILEBROWSER-QUANTUM.md). |
| [Clamps DDNS](CLAMPS-CLOUDFLARE-DDNS.md) | Rotation and post-reboot publication. |
| [Clamps monitoring](CLAMPS-DATADOG.md) | Agent and UPS fault/recovery checks. |
| [Clamps SMTP](CLAMPS-EMAIL.md) | Sender authentication and isolated failure cases. |
| [Clamps UniFi](CLAMPS-UNIFI.md) | Sustained adoption and restoration from independently received backups. |
| [Home Assistant](HOME-ASSISTANT.md) and [integrations](HOME-AUTOMATION-INTEGRATIONS.md) | Independent-copy restore and device/integration checks. |

## Deferred investigations and future work

| Work | Scope |
| --- | --- |
| [Clamps firmware](CLAMPS-FIRMWARE.md) and [boot investigation](CLAMPS-I915.md) | Supervised console work and TPM-aware maintenance. |
| [Failed-boot recovery](FAILED-BOOT-RECOVERY.md) | Candidate-only PCR mismatch and rollout gates after the manual VM trial. |
| [Refactor](SKILLET-REFACTOR.md) | Parked backend and CI checks and standalone artifact audit. |
| [Dependency maintenance](DEPENDENCY-MAINTENANCE.md) | Upstream maintenance warnings. |
| [Btrfs home](HOME-ON-BTRFS.md) | Extend fresh-install coverage and plan live migration. |
| [Switch monitoring](NETWORK-SWITCH-MONITORING.md) | Verify collector publication and managed deployment, then validate alerts. |
| [Donbot iDRAC](DONBOT-IDRAC-CONSOLE.md) | Deferred operational verification. |
| [Jellyfin caching](JELLYFIN-CADDY-CACHE.md) | Parked work beyond the implemented static-asset slice. |

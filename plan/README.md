# Skillet work index

Use the [operating guides](../skillet/crates/host-profiles/README.md) for
commands and [design](../design/README.md) for architecture. The
[archive](archive/README.md) keeps earlier work orders and the
[acceptance log](archive/ACCEPTANCE.md) records dated results and their scope.

## Current deployments and cutovers

| Work | Next open step |
| --- | --- |
| [Donbot](DONBOT-MIGRATION.md) | Complete the [Magiusstaff cutover](DONBOT-MIGRATION.md#magiusstaff-syncthing-cutover), then run the [Usenet provider trial](DONBOT-USENET.md). |
| [Home Assistant Companion](HOME-ASSISTANT.md#native-companion-relay) | Verify deployment, then accept the relay through Clamps and Donbot on cellular. |

## Remaining acceptance and operations

| Area | Open checks |
| --- | --- |
| [Host networking](HOST-NETWORKING.md) | Physical profile adoption and recovery. |
| [TPM root](TPM-ENCRYPTED-ROOT.md) | Offline boot, rollback and independent recovery on the replacement SSD. |
| [Home automation companion backups](HOME-AUTOMATION-INTEGRATIONS.md#5-companion-backup-restore-and-monitoring) | Verify scheduled capture and independent-copy recovery for companion data. |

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

# Skillet work index

Use the [operating guides](../skillet/crates/host-profiles/README.md) for
commands and [design](../design/README.md) for architecture. The
[archive](archive/README.md) keeps earlier work orders and the
[acceptance log](archive/ACCEPTANCE.md) records dated results and their scope.

## Current deployments and cutovers

| Work | Next open step |
| --- | --- |
| [Skillet self-update](SKILLET-SELF-UPDATE.md) | Publish attested release assets, then implement host activation and VM failure acceptance. |
| [Host hardening](HOST-HARDENING.md) | Validate kernel and coredump protections, then SSH validation, filesystem restrictions, firewall migration and audit ingestion. |
| [Donbot supervised kexec](../skillet/crates/kexec/README.md#supervised-trial) | Keep automatic activation held. Verify a staged handoff with console recovery available, then decide whether to opt in to Tuesday activation. |
| [Donbot Usenet trial](DONBOT-USENET.md) | Run the provider and indexer trial. |
| [Double Pi-hole](DOUBLE-PIHOLE.md) | Apply and validate the first private dashboard on Donbot with Clamps and Joey peer APIs. |
| [Dreeve on Donbot](DREEVE-DONBOT.md) | Validate two isolated instances and their Garmin connectors in a disposable VM. |
| [Partiu on Donbot](PARTIU-DONBOT.md) | Apply shared login on Donbot and verify both browser identities and hosted calendar refresh. |

## Remaining acceptance and operations

| Area | Open checks |
| --- | --- |
| [Home automation companion backups](HOME-AUTOMATION-INTEGRATIONS.md#5-companion-backup-restore-and-monitoring) | Mosquitto restore passed. Verify Zigbee2MQTT and snapshot-copy recovery. |
| [Home Assistant recovery](HOME-ASSISTANT.md#4-isolated-recovery-acceptance) | Synthetic native restore passed. Verify the independently received and snapshot copies. |
| [Clamps UPS](CLAMPS-DATADOG.md) | Verify the NUT repair on Clamps. |

## Deferred investigations and future work

| Work | Scope |
| --- | --- |
| [Clamps firmware](CLAMPS-FIRMWARE.md) and [boot investigation](CLAMPS-I915.md) | Supervised console work and TPM-aware maintenance. |
| [Failed-boot recovery](FAILED-BOOT-RECOVERY.md) | Candidate-only PCR mismatch and rollout gates after the manual VM trial. |
| [Refactor](SKILLET-REFACTOR.md) | Parked backend and CI checks and standalone artifact audit. |
| [Dependency maintenance](DEPENDENCY-MAINTENANCE.md) | Upstream maintenance warnings. |
| [Btrfs home](HOME-ON-BTRFS.md) | Donbot is delivered. Other profiles and Clamps live migration remain deferred. |

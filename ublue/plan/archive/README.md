# Historical plans and evidence

These records retain original implementation scope, tested identities and dated
observations. Old task/status text may be superseded; it is not the current work
queue. Use [active plans](../README.md) and crate operating guides for current work.

- [Acceptance log](ACCEPTANCE.md): dated command/results, limitations and failures.
- [Design progress snapshot](DESIGN-PROGRESS.md): status notes removed from designs.
- Refactor workstreams/follow-up: `REFACTOR-*.md`; previous roadmap:
  [SKILLET-REFACTOR.md](SKILLET-REFACTOR.md).
- [Syncthing missing-only bootstrap](SYNCTHING-INITIAL-CONFIG.md).
- [Clamps plans before SSD reconciliation](CLAMPS-BEFORE-SSD-RECONCILIATION.md): superseded install trials and rollout orders.
- Previous clamps milestones: migration, baseline audit, snapshots, storage and
  credentials, DDNS, Datadog, SMTP, UniFi, UI provisioning and TPM root.

Append new verified results to the acceptance log; preserve earlier observations
and keep unverified checks explicit. Do not rewrite historical host names into
current identities or treat local checks as remote/provider/hardware acceptance.

## Superseded work orders and source inventories

- [Joey migration rehearsal](JOEY-MIGRATION.md) preserves the spare-NVMe,
  MicroOS and Boxy parity work. [Remaining Joey checks](../JOEY-MIGRATION.md).
- [Donbot dual-access pilot](DONBOT-DUAL-UI.md) preserves rollout and test scope.
  [Remaining dual-access checks](../DONBOT-DUAL-UI.md).
- [Quantum rollout](FILEBROWSER-QUANTUM.md) preserves implementation and trial
  details. [Remaining Quantum checks](../FILEBROWSER-QUANTUM.md).
- [Calculon source inventory](DONBOT-INVENTORY.md) preserves the Chef review.
  [Donbot cutover](../DONBOT-MIGRATION.md).

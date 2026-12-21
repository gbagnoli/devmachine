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
  MicroOS and Boxy parity work. [Acceptance closeout](../JOEY-MIGRATION.md).
- [Donbot dual-access pilot](DONBOT-DUAL-UI.md) preserves rollout and test scope.
  [Acceptance closeout](../DONBOT-DUAL-UI.md).
- [Quantum rollout](FILEBROWSER-QUANTUM.md) preserves implementation and trial
  details. [Acceptance closeout](../FILEBROWSER-QUANTUM.md).
- [Calculon source inventory](DONBOT-INVENTORY.md) preserves the Chef review.
  [Donbot cutover](../DONBOT-MIGRATION.md).

## 2026-12-12 operator closeout

The `*-CLOSED-2026-12-12.md` snapshots preserve the previous checklists for
Roberto, Joey, Clamps services, private UIs and image-owned configuration.
The [closeout entry](ACCEPTANCE.md#2026-12-12--operator-acceptance-closeout)
records the scope of the operator confirmations.
- [Switch monitoring](NETWORK-SWITCH-MONITORING.md) and [Donbot iDRAC](DONBOT-IDRAC-CONSOLE.md) preserve their work orders after operator closeout.
- [Jellyfin caching](JELLYFIN-CADDY-CACHE.md) preserves the implemented static-asset slice and canceled follow-up.

## 2026-12-21 Calculon migration closeout

- [Donbot historical checklist](DONBOT-MIGRATION-CLOSED-2026-12-21.md) preserves
  the migration work order. [Operator closeout](ACCEPTANCE.md#2026-12-21--calculon-migration-closeout).

# Datadog

Hosts declaring managed normal reboot or kexec automatically receive the `ucore-kexec` Agent tag during
Datadog apply. Removing the capability removes the tag from the generated Agent
configuration, including stale values in retained credentials. Templates cannot
opt an unselected host into this tag. Filter the uptime monitor's metric query by
`env:prod,ucore-kexec` and group by `host`:

```text
avg:system.uptime{env:prod,ucore-kexec} by {host}
```

Use an average over five minutes and a threshold above 604800 seconds. Apply the
host to deliver a changed tag; VM telemetry remains excluded by `env:prod`.

The caller must declare Datadog. Run Cargo commands from `skillet`.

## Setup

Create `skillet/datadog/api-key` in KeePassXC Password: one shared ingestion API
key for both environments. No application key is needed for ingestion.
Site is public configuration in the `datadog` template in
[configuration-templates.json](../workstation/src/configuration-templates.json),
defaulting to `datadoghq.com`. Host overrides/private tags follow the
[template format](../../../design/configuration-templates.md).

Delivery sets `env:prod` or `env:test`; production region comes from the caller,
and tests use `region:lab`. Exclude `env:test` in monitor **data queries**, retaining
legacy production coverage (`env:home` or no environment tag). Metadata tags do
not filter telemetry. Optional workstation monitor administration uses
`skillet/datadog/monitor-setup-key` in Password, with `monitors_read` and
`monitors_write` application-key scopes. Never deliver that key to the Agent.

The official `registry.datadoghq.com/agent:7` image follows Agent 7 updates through
`podman-auto-update.timer`. No OS reboot is needed for an Agent update.

`dns_servers` is clear template configuration, defaulting to `1.1.1.1` and
`1.0.0.1`. Use an independent unfiltered resolver; the Agent must still report if
Pi-hole fails or blocks a Datadog intake hostname. Host/client resolvers are
unchanged. Override the nonempty IP list in the same template when needed, then
redeliver Datadog configuration. Retained credentials use these defaults when the
field is absent. TLS certificate verification remains enabled.

## Provision

```sh
cargo run --release -p skillet -- secrets deliver HOST datadog --target USER@ADDRESS --activate
# Existing owned disposable VM:
cargo run --release -p skillet -- test vm provision HOST INSTANCE --with-datadog
```

[Remote apply](../workstation/README.md#apply-a-production-host) includes all
selected services. Ordinary VM provisioning does not enable Datadog. Close
KeePassXC while generated credentials may be saved. VM disposal does not erase
historical Datadog telemetry.

Inspect `datadog-agent.service`, `skillet-datadog-apply.service` and their journals.
Guest credentials are encrypted; the API key/private tags reach the official
rootful Agent through Podman secrets. Modules supply their own monitoring.
Hosts with NUT also configure its [collector timer](../nut/README.md#metrics).

Design: [monitoring](../../../design/monitoring.md).
Acceptance backlog: [Datadog plan](../../../plan/CLAMPS-DATADOG.md).

## NETGEAR switch collectors

Production switch inventories arrive in the encrypted Datadog credential payload.
Skillet creates one `skillet-switch-<name>` host-network container per switch,
with a rootless container identity and a read-only Podman secret containing its
configuration. The metrics listener binds only to host loopback; the Agent reads
its generated `openmetrics.d/conf.yaml` configuration. The allowlist includes
per-port cumulative traffic totals:
`netgear.netgear_port_received_megabytes_total` and
`netgear.netgear_port_transmitted_megabytes_total`. These are gauges in MB,
reset by switch reboot/counter reset; they are not byte-per-second rates.
Updating an allowlist alone requires apply, without rebuilding the collector image.

The collector also emits per-port RX/TX/combined rates (`netgear_port_` prefix)
and whole-switch RX/TX/combined rates (`netgear_` prefix), each ending in
`received_megabytes_per_second`, `transmitted_megabytes_per_second` or
`io_megabytes_per_second`. Values use decimal MB/s as calculated by the pinned
library. Aggregate `received_interval_megabytes` / `transmitted_interval_megabytes`
measure the upstream sampling interval, not cumulative totals. Aggregate traffic
sums port observations and may count a packet on ingress and egress.

PoE port families use the `netgear.netgear_port_poe_` prefix: `power_watts`,
`voltage_volts`, `current_milliamperes`, `temperature_celsius`, `class`, `enabled`,
`delivering_power`, `fault` and `status`. Status emits fixed `state` labels
(`delivering_power`, `searching`, `disabled`); fault is 0 for `No Error`, 1 for a
reported fault. Port identity/labels are retained. Unsupported or missing readings
are omitted, not replaced with zero. All readings are gauges; failed/stale polls
omit device metrics. Adding these families requires both the rebuilt collector
image and updated Agent configuration through apply.

Datadog can derive a rate from cumulative gauges with `per_second()`; switch
resets can introduce negative deltas. The explicit rate gauges avoid needing
that calculation. See [Datadog rate functions](https://docs.datadoghq.com/dashboards/functions/rate/).
CRC export remains deferred: pinned py-netgear-plus 0.7.0 populates only the final
port's CRC field in its formatter and exposes interval deltas rather than raw
cumulative counters. Do not interpret missing port CRC observations as zeros.

An omitted inventory preserves existing collectors. An explicitly empty inventory
removes managed collectors and their secrets. The private inventory journal under
`/var/lib/skillet/switches` retains cleanup intent for retry after interruption.
The `Switch collector image` workflow publishes
`ghcr.io/gbagnoli/skillet-switch-collector:v1` from the default branch after source
changes, daily at 04:20 UTC, or on manual dispatch. Pull requests build without
publishing. Collectors opt into the existing Podman auto-update timer. Daily
rebuilds refresh the Python base; library updates require updating the hash lock.
Build its source from `switch-collector/Containerfile`; its Python dependencies
are pinned with hashes in `requirements.txt`.

Switch vault entries accept optional custom fields `port-1-label` through
`port-99-label`. Labels add `port_label` while preserving the numeric `port` tag.
Use unique labels per switch, at most 64 ASCII letters, digits, spaces, dots,
hyphens or underscores. Missing labels leave those ports unchanged. Both the
workstation payload compiler and collector image need this support; update the
guest binary before delivering the extended credential payload.

## Host NIC link speed

Every Datadog-enabled host runs `skillet-nic-metrics.timer` every 30 seconds.
The image-owned Rust collector discovers hardware-backed Ethernet interfaces
through sysfs; loopback, virtual bridges/veths and Wi-Fi are excluded. It reports:

| Metric | Meaning |
| --- | --- |
| `skillet.net.link_speed_mbps` | Negotiated speed in Mbps; zero only for a confirmed disconnected link |
| `skillet.net.link_up` | Carrier present: 1 or 0 |
| `skillet.net.collection_success` | Carrier and speed observations succeeded: 1 or 0 |

Metrics carry `interface:<name>` and inherit the local Agent's host/environment
tags. Unknown/unsupported speed readings omit the speed metric and report
collection failure. This measures Ethernet negotiation, not traffic throughput
or Wi-Fi association rate. No new credential or interface inventory is required.

After booting the updated image:

```bash
/usr/bin/skillet metrics nic --dry-run
sudo systemctl start skillet-nic-metrics.service
sudo journalctl -u skillet-nic-metrics.service --no-pager -n 20
```

For example, graph `skillet.net.link_speed_mbps{host:clamps}` grouped by
`interface`. Check collection success separately so unavailable readings do not
look like a healthy gigabit connection. A manual dry-run does not send metrics.

The historical `ucore-kexec` tag is retained for both reboot modes so existing
uptime monitors continue covering hosts after switching to normal reboot.

## Linux audit logs

Datadog apply collects the existing audit daemon's active
`/var/log/audit/audit.log` through the Agent's read-only host log mount.
Reapply each selected host with Datadog credentials to activate collection.
No additional vault fields are required. The Agent follows rotation of the
active file without globbing retained archives. Audit rules and retention
remain owned by the host audit daemon.

In Logs Explorer, filter `service:linux-audit-logs` and the selected host.
Check `sudo podman exec datadog-agent agent status` for the file source and
bytes sent. Local tailing alone does not establish Datadog ingestion.
Install the Linux Audit Logs integration in the Datadog UI for its pipeline
and dashboards. Cloud SIEM requires the corresponding Datadog subscription.

## Dotfiles update outcomes

Filter Logs Explorer by `service:dotfiles-update @event:dotfiles_update`.
Group by host and filter on `@outcome:failed` for failures. Include all outcomes
when checking whether a host has reported in the last 48 hours. The local
journal is available with `journalctl --user -u dotfiles-update.service`.
Existing hosts enroll when their updated dotfiles installer is run once.


## Roberto CPU temperature

Roberto's Datadog apply enables `skillet-cpu-temperature.timer` every 30
seconds. Check the observed Celsius reading without sending telemetry:

```bash
/usr/bin/skillet metrics cpu-temperature --dry-run
```

Graph `skillet.cpu.temperature_celsius{host:roberto}` in Datadog. Inspect
`journalctl -u skillet-cpu-temperature.service` when samples are missing.
Fan operation remains independent of Agent connectivity.

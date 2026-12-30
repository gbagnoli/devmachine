# Monitoring composition

Retain Datadog for current fleet parity. Services own monitoring declarations;
the optional Agent consumes the same caller-selected inventory as application
composition. No separate monitor registry or credential-bearing discovery labels.
Container/process liveness and application correctness remain distinct checks.

## Agent boundary

Use the official rootful Agent `:7` channel with Quadlet registry auto-update.
Patch/minor updates follow the supported major version; major upgrades remain
explicit. Skillet owns runtime integration
configuration/activation; the OS supplies Podman/kernel tooling. Community checks
requiring extra dependencies need a reviewed image rather than runtime downloads.
A shared vault API key serves both environments; site is public template policy.
Private tags and credentials reach Podman secrets, not Quadlet Environment literals.

Host PID/cgroup/proc/filesystem visibility and explicitly selected eBPF capabilities
support host/network monitoring. Preserve default seccomp, explicit PERFMON and
read-only debugfs; SYS_ADMIN alone is not a perf_event_open allow rule. Secure
Boot/SELinux acceptance is separate from BIOS VM acceptance. Mount the rootful
Podman API directory without converting its socket into a directory; a read-only
socket bind still grants API authority. Mount integrations individually to retain
upstream default checks.

Order the Agent after caller-selected monitored units without activation
Wants/Requires dependencies. The collector's initial inventory follows
startup; Podman event delivery alone did not reliably recover concurrent boot
labels. Ordering does not guarantee later event reconciliation. Credentials and
caller opt-in gate telemetry; merely installing a monitored module does not.

The Agent gets its own unfiltered DNS resolver list (default Cloudflare public
resolvers) through Quadlet rather than inheriting Pi-hole. Monitoring must keep
reporting when its observed DNS service is unavailable or filters telemetry.
Resolvers are typed clear template configuration; retained payloads receive the
same defaults. Host/client filtering stays unchanged and strict TLS validation
remains enabled. DNS sinkhole replies can otherwise send intake HTTPS to the
local proxy and masquerade as a TLS failure.

The selected Agent tails the active host audit log through its existing read-only
log mount. The built-in Linux Audit Logs integration uses its prescribed source
and service identifiers. Config revisions trigger Agent convergence. Collection
uses existing Agent credentials, does not alter audit log ownership or SELinux
labels, and excludes rotated archives to avoid replay. Host audit rules and
retention remain separate from telemetry activation.

## Native collectors

Native modules may use the existing static guest binary to submit bounded
DogStatsD metrics. The unchanged official Agent owns a Unix datagram socket in a
root-only volatile directory; UDP collection is disabled. Collectors have no
API key or vault access. Successful Agent apply configures selected module timers.
For hosts with Home Assistant monitoring, apply adds a systemd dependency
on the Datadog Agent to the backup freshness collector. The timer can then
start an inactive Agent before attempting local submission. The application
itself can be offline while the collector checks backup freshness.

NUT exports a finite numeric/status inventory using bounded read-only queries.
Failed observations emit communication failure, not invented zero readings.
Missing optional measurements are omitted; host/environment/location tags follow
the Agent. Unix submission proves local receipt, not cloud ingestion. Bounded
metric/tag inventory controls custom-metric volume.

Roberto's CPU temperature collector reads the DeviceTree CPU thermal zone
and submits one Celsius gauge over the same Unix socket. A missing or
unreadable sensor produces a failed sample. Fan control has its own timer
and remains independent of the Agent.

## Environment and notification policy

Delivery sets authoritative env:prod or env:test. Production region comes from
the caller; all disposable telemetry uses region:lab. Monitor data queries exclude
env:test while retaining legacy production hosts. Monitor metadata tags are not
data filters. Optional monitor administration uses a separate workstation-only
scoped application key, never an Agent credential. VM disposal does not remove
historical telemetry.

Guest Datadog apply derives the `ucore-kexec` tag from the canonical host's kexec
selection. It strips stale/conflicting copies from retained payloads, so templates
cannot claim that capability. Uptime monitors select `env:prod,ucore-kexec` and
group by host rather than maintaining a host list. Tag presence describes declared
policy; uptime remains the check that scheduled activation actually runs.

Commands: [Datadog](../skillet/crates/datadog/README.md),
[NUT](../skillet/crates/nut/README.md). Remaining acceptance/enhancements:
[monitoring plan](../plan/CLAMPS-DATADOG.md).

Sources: [collector](https://github.com/DataDog/datadog-agent/blob/8e795c5e/comp/core/workloadmeta/collectors/internal/docker/docker.go),
[Podman deployment](https://docs.datadoghq.com/containers/guide/podman-support-with-docker-integration/),
[Autodiscovery](https://docs.datadoghq.com/containers/docker/integrations/),
[network monitoring](https://docs.datadoghq.com/network_monitoring/cloud_network_monitoring/setup/),
[DogStatsD](https://docs.datadoghq.com/extend/dogstatsd/).

## Planned switch collectors

The read-only switch collector uses a relative Podman secret target.
Podman mounts it at `/run/secrets/switch_config`. Podman 6.2.1 with crun
fails at container creation when that same target is supplied as an
absolute path.

Clamps will collect optional NETGEAR Plus telemetry through per-device Podman
collectors containing pinned `py-netgear-plus` dependencies. Private OpenMetrics
endpoints feed the existing Agent; collectors receive only their switch password
and no Datadog API key. Switch identity is explicit rather than inherited from
the collection host. These are custom metrics, not automatic Network Device
Monitoring inventory. Failed polls expose failure without fresh device readings.
Expected-speed alerts apply only to configured uplink ports. Implementation and
physical firmware compatibility remain in the
[switch monitoring plan](../plan/NETWORK-SWITCH-MONITORING.md).

The selected NETGEAR library uses cleartext HTTP for switch login and statistics.
Accept that only for a private or link-local IP on the trusted LAN; do not accept
public addresses or imply TLS support. The management endpoint and password stay
in KeePassXC and are delivered only to that switch's collector.

HA state export uses the built-in Datadog integration and host-loopback
DogStatsD UDP. Canonical host composition opts the Agent into this listener only
when HA is declared. The Agent owns listener configuration and ingestion keys;
HA owns its UI-managed integration state. Unix-socket collectors remain unchanged.

## Physical NIC negotiation

Datadog opt-in includes a shared image-owned Rust collector for physical Ethernet
NICs, discovered by sysfs hardware association rather than host-specific names.
It sends link carrier, negotiated Mbps and per-interface collection success to
the existing private DogStatsD socket every 30 seconds. Virtual interfaces and
Wi-Fi are excluded. Confirmed carrier loss reports speed zero; invalid/missing
speed readings omit the speed metric and report failure. Collector failure must
not become a fabricated link-speed observation. The Agent supplies host and
environment tags; no credentials or additional NIC inventory are introduced.

## Dotfiles update outcomes

The dotfiles repository owns its daily user timer and records a structured
outcome in the system journal. The shared host baseline enables lingering for
the fleet account. The optional Datadog Agent collects only the updater's
summary records through its journald integration. Dotfiles updates work with
the same local diagnostics on hosts without the Agent.

## Release update outcomes

The selected release updater owns its native metrics timer. It reports persisted
per-host activation success, failure and image rollback totals and timestamps.
A separate boolean recovery gauge remains set while a failed or abandoned durable
transaction needs operator action. It is not inferred from transient process exit
codes, and a live coordinator suppresses interruption alerts. Restart/retry does
not double-count the same transaction. Existing Agent identity and credentials
apply, with no release versions or resource IDs added as metric tags. The module
ships a MINOR warning monitor template; installing it and choosing recipients are
separate Datadog administration.

# Tailscale host routing

Use a rootful host-network container with persistent state, giving the host a
normal interface and preserving host-level forwarding. Caller-selected routing
is separate from environment/instance identity. Versioned encrypted enrollment
carries the resolved policy; only the decoded one-use key becomes a Podman secret.
Workstation OAuth never reaches the host.

Use the native nftables backend for the host-network daemon. The stable
container can otherwise select legacy iptables on hosts that lack the kernel
tables it needs. In that state the daemon can advertise default routes while
failing to install forwarding and source NAT rules. Keep Tailscale responsible
for those rules. The same backend also handles traffic on non-exit nodes.

Tailscale marks forwarded packets for masquerading, including connections
Podman has already destination-translated to the local web proxy. Caddy
needs the original peer for routing and WhoIs. Its Quadlet loads an atomic
dual-stack nftables table before starting and removes it on stop. After
Tailscale's forward chain, clear only its subnet-routing mark bit for original
direction TCP connections entering on `tailscale0` with tailnet source and
original destination, DNAT and original and translated web ports (80/443).
Exit traffic to public destinations keeps its mark and source NAT. The mark
and hook ordering are integration points to verify on Tailscale upgrades.

Production resolves advertise_exit_node from the caller; disposable policy
always disables it. TS_AUTH_ONCE preserves one-use enrollment. Startup auth-only
modes can skip later preferences, so supported tailscale set commands converge
routing after healthy readiness on every startup, including explicit withdrawal.

Retained raw-key payloads default to no advertisement; malformed versions fail
without exposing values. The guest rejects policy the caller did not select.
Approval/access grants and client exit-node selection remain operator policy,
not implicit effects of credential delivery. Exit-node selection does not imply
LAN subnet advertisement, route acceptance or disabled subnet SNAT.

[Setup and commands](../skillet/crates/host-profiles/docs/tailscale.md).
Joey's private routing work: [migration plan](../plan/JOEY-MIGRATION.md).
References: [exit nodes](https://tailscale.com/docs/features/exit-nodes),
[container startup](https://github.com/tailscale/tailscale/blob/main/cmd/containerboot/tailscaled.go).

# Donbot out-of-band recovery

Host the control page on Clamps so failure of Donbot or Tailscale leaves the
browser recovery path available. One Cloudflare Access application protects the control and KVM hostnames. The backend ports bind to loopback.
The temporary KVM client gets its own origin because it serves root-relative
browser resources.

The web daemon owns the Scaleway and Podman lifecycle. Give it a dedicated
rootless Podman account with no unrelated workloads. Only the control Quadlet
uses the custom SELinux process domain for connecting to that account's runtime
socket. The per-user socket's Unix permissions provide the account boundary.
The KVM container has neither the API socket nor the Scaleway API credential.
Persistent state holds session ownership and supports cleanup after a restart.

Clamps declares the capability. Production apply verifies the configured shared
Access app and persists tunnel ownership before provider mutations. The
Cloudflare management token stays on the workstation. The host receives only
the connector and Scaleway credentials over encrypted delivery. The host
installs the delegate's rootless secret from a systemd credential stream and
uses a host-network cloudflared Quadlet to reach loopback.
[Operation](../skillet/crates/host-profiles/IDRAC-RECOVERY.md).

Clamps' Homer dashboard links to the configured control origin under Home &
Infra. It reads the hostname from the generated recovery settings, so the
link follows production configuration and requires no separate vault entry.

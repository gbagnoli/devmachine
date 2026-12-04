# Donbot out-of-band recovery

Host the control page on Clamps so failure of Donbot or Tailscale leaves the
browser recovery path available. Cloudflare Access protects both the control
hostname and the separate KVM hostname. The backend ports bind to loopback.
The temporary KVM client gets its own origin because it serves root-relative
browser resources.

The web daemon owns the Scaleway and Podman lifecycle. Give it a dedicated
rootless Podman account with no unrelated workloads. Only the control Quadlet
uses the custom SELinux process domain for connecting to that account's runtime
socket. The per-user socket's Unix permissions provide the account boundary.
The KVM container has neither the API socket nor the Scaleway API credential.
Persistent state holds session ownership and supports cleanup after a restart.

Clamps declares the capability. Full apply stages the assets and activates them
when the operator provisions local settings. The Scaleway API credential is
currently seeded into the dedicated Podman store. [Operation](../skillet/crates/host-profiles/IDRAC-RECOVERY.md).

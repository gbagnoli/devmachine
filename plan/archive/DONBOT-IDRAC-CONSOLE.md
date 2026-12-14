# Donbot iDRAC recovery console on Clamps

Provide browser access to Donbot’s iDRAC from outside the home network while
Donbot is down. Use a short-lived rootless Podman console on Clamps behind
Cloudflare Tunnel and Access. Keep the existing manual Scaleway console workflow
available if Clamps or its internet connection is down.

## 1. Verify provider and container contracts

- Verify Dedibox BMC Start/Get/Stop against the authorized server and zone.
  Confirm the minimum IAM permissions, returned endpoint and temporary
  credentials, readiness states, expiry, and how to identify an existing session
  without taking it over. Start takes Clamps’ current public egress IPv4.
- Verify that the configured iDRAC6 image serves display and keyboard through
  the browser, including WebSocket upgrades through Cloudflare. Review the selected image tag. Confirm which outbound BMC ports it needs and whether its
  entrypoint accepts credentials from files. Record any adapter needed to keep
  credentials out of Podman inspect, command arguments, logs and receipts.

[Scaleway Dedibox BMC commands](https://www.scaleway.com/en/developers/cli/dedibox) ·
[Cloudflare Tunnel connectivity](https://developers.cloudflare.com/cloudflare-one/networks/connectivity-options/)

## Deployment and verification

- Use one Cloudflare Access application with the control and KVM hostnames.
  Require the operator's identity and MFA, validate tokens at the connector
  and confirm WebSocket upgrades follow the console application's policy.
- Validate the implemented workstation reconciliation with the dedicated
  remotely managed tunnel. Confirm both ingress rules enforce the shared
  Access audience and the unmatched-host rule returns HTTP 404. Confirm
  owned proxied DNS survives a repeat apply.
- Validate the encrypted Scaleway and connector deliveries and both Quadlets
  on Clamps. The application repo's daemon owns the Scaleway and temporary
  iDRAC lifecycle. Production controls and credentials stay outside disposable
  VM provisioning. [Host guide](../../skillet/crates/host-profiles/IDRAC-RECOVERY.md).
- Verify with enforcing SELinux that the selected Quadlet can connect to its
  rootless socket and an ordinary container cannot. Verify activation after
  reboot and socket replacement. The image build and native Podman adapter
  were verified independently; they do not prove this SELinux connection.
- Follow the [design](../../design/idrac-recovery.md).

## Acceptance

- CI uses a fake provider and disposable runtime. Cover refused existing
  sessions, repeated starts/stops, a lost Start response, failed container
  startup, expiry, Clamps restart, and retry after provider Stop failure.
- From an off-LAN browser with Tailscale off and Donbot’s OS unavailable,
  sign into Access, start the session from the control page, and verify video
  and keyboard at the boot console. Confirm that unauthorized requests cannot
  load the controls, trigger actions, or open a console WebSocket. Test
  cross-origin action rejection and verify the backend is unreachable directly.
- Verify Stop and expiry both disconnect an open browser session and revoke
  access in Scaleway. Verify no temporary BMC credentials remain after cleanup.
  Record live evidence separately from CI results.

The production deployment is live. On 2026-12-05 the operator confirmed
browser access to the Donbot login and successful Stop. Further operational
verification is deferred to the operator over time.

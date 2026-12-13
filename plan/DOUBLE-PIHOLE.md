# Double Pi-hole rollout

Follow the [bubble design](../design/double-pihole.md). The first production
deployment is one private dashboard on Donbot for Donbot, Clamps and Joey.
Clamps and Joey serve only the private peer API for this slice. Roberto,
additional dashboard replicas and the shared Tailscale Service follow later.

## Shipped dashboard and Donbot preflight

The dashboard branch `feat/proxy-auth-single-instance` supports one to four
instances and opt-in reverse proxy authorization. It probes Pi-hole without
sending a native password or session ID. The fork workflow publishes AMD64
and ARM64 images.

Pin the first candidate to
`ghcr.io/gbagnoli/dobbelt-pi-hole@sha256:1d1a8e2f44eb91df8a3f7542fb3c3afa86fd54042d36a08f4d5fc6b76e5530f5`.
This is the public manifest for fork commit `d010fc4`. Donbot's Tailscale,
Caddy, identity broker and Pi-hole units were active at preflight. Its
dashboard unit was absent and production changes require interactive sudo.
[Preflight evidence](archive/ACCEPTANCE.md#2026-12-13--double-pi-hole-donbot-preflight)

## Implementation order

1. **Declare the pilot.** Add an explicit Donbot dashboard capability in the
   canonical caller. Declare Home peer receivers on Clamps and Joey and
   the stable map below. Carry environment-resolved UI names through the
   existing Caddy credential delivery. Keep approved peer identities and
   bubble tags in reviewed caller policy. Resolve current overlay addresses
   from bounded, read-only Tailscale observations and keep offline members
   in their slots. Check that the selected address is the intended tagged
   peer before delivering administrative traffic.
2. **Package the private replica.** Add a digest-pinned, read-only Quadlet
   on a dedicated strict backend bridge shared with Caddy. Stage the
   configured index with Home's labels, count three and proxy auth enabled.
   Verify the exact pinned asset layout and the generated config before
   activation. Publish no container port. Use the existing DNS-only UI
   hostname lifecycle for `double-pihole.donbot.<ui-domain>`, with identity
   authorization and browser origin checks on assets and API requests.
   Keep the hostname out of Donbot's public Google route selection.
3. **Implement and constrain API routing.** Resolve the fixed paths below
   through the Donbot Caddy site. Authorize the human on every request.
   Route remote slots over verified HTTPS to a dedicated private route
   on each target. Each receiver uses fresh WhoIs on the actual peer,
   requires the approved Donbot identity and exact `tag:pihole-home`, and
   passes only allowed requests to its local Pi-hole from the existing
   private bridge. Use tailnet grants scoped to Donbot and the two peer
   HTTPS endpoints. Strip client-supplied identity headers and never
   put management credentials in dashboard assets.
4. **Wire staging, readiness and rollback.** Deliver the complete Caddy
   configuration before starting a new consumer and retain older encrypted
   site payload compatibility. Converge the dashboard at boot and on repeat
   apply. A failed member gets a per-slot error and can recover without
   changing the slot map. Removal withdraws only the dashboard and peer
   routes. Keep native Pi-hole access available for recovery.

| Dashboard slot | Member | Upstream path |
| --- | --- | --- |
| `/api1/` | Donbot | Local Pi-hole private bridge, `/api/` |
| `/api2/` | Clamps | Clamps private peer HTTPS route, `/api/` |
| `/api3/` | Joey | Joey private peer HTTPS route, `/api/` |

### Pilot API boundary

Derive the method and path allowlist from the pinned dashboard and the actual
Pi-hole v6 consumer. Start with the dashboard's statistics, query, blocking,
and inventory reads plus add and remove of individual exact allow/deny
domains. Verify the supported operations on each instance. Keep the remaining
dashboard mutations unavailable during this pilot and make denied operations
visible in the interface.

Deny generic config writes, local DNS and CNAME writes, adlist and group
mutations, bulk imports, Teleporter import and DNS service actions. Skillet
owns the declared private DNS records and fleet adlists. Broader administration
requires an explicit ownership decision and compatible API validation. Route
unavailable requests to their own failure response. Never retry a write on
another Pi-hole or claim atomicity for multi-member changes.

## Validate and deploy

1. In a named disposable runtime, use the published image and native
   Pi-hole v6 with synthetic identities, names and data. Validate AMD64
   assets, Podman/Caddy wiring, browser proxy-auth behavior and API method,
   body and query preservation. Exercise valid and denied operations,
   encoded paths, forged identity, wrong tags, identity lookup outage,
   cross-origin requests, one peer offline and safe recovery. Run required
   workspace checks and capture the runtime evidence.
2. Approve Home membership and Tailscale grants. Activate the private peer
   receivers on Clamps and Joey through normal authenticated Skillet apply.
   Verify those routes from Donbot and verify unrelated clients are denied.
   Apply the sole dashboard on Donbot, then verify all three panels and the
   native recovery UIs through the real tailnet paths.
3. Verify reversible per-member administration and failure reporting using
   approved test data. Reapply and check reboot recovery, unchanged DNS
   service, and direct backend denial over IPv4 and IPv6. Record each result
   separately from fixture evidence.

## After the pilot

Add replicas and `svc:pihole-home` advertisement, readiness, drain and
recovery. Validate trusted client identity over the shared ingress, distinct
host and dashboard failures, and repeat boot. Define the Service and grants
in the tailnet admin console. Roll out Roberto independently after
single-member runtime acceptance.

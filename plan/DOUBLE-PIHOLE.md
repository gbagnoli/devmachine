# Double Pi-hole rollout

Follow the [bubble design](../design/double-pihole.md). The first production
deployment is one dual-access dashboard on Donbot for Donbot, Clamps and Joey.
Clamps and Joey serve only the private peer API for this slice. Roberto
and additional dashboard replicas follow later.

## Shipped dashboard and Donbot preflight

The dashboard branch `feat/proxy-auth-single-instance` supports one to four
instances and opt-in reverse proxy authorization. It probes Pi-hole without
sending a native password or session ID. The fork workflow publishes AMD64
and ARM64 images.

Skillet tracks `ghcr.io/gbagnoli/dobbelt-pi-hole:latest`.
Donbot's Tailscale,
Caddy, identity broker and Pi-hole units were active at preflight. Its
dashboard unit was absent and production changes require interactive sudo.
[Preflight evidence](archive/ACCEPTANCE.md#2026-12-13--double-pi-hole-donbot-preflight)

## Implemented pilot slice

- Donbot declares the read-only dashboard Quadlet. Caddy uses
  a dedicated strict backend bridge and the normal private UI credential
  delivery. The Quadlet installs for boot. A retained Caddy payload without
  the dashboard site remains valid until fresh Caddy credentials arrive.
- The dashboard assets are configured through the mounted nginx
  configuration. Donbot's route uses the normal per-request identity and
  browser origin checks. Fresh production Service credentials enable the same
  public Google login and short-name redirect as Homer.
- Clamps and Joey accept the versioned peer API path on their existing
  private Pi-hole HTTPS origins. The broker checks the real peer's WhoIs
  node name and exact `tag:pihole-home`. Browse and exact allow/deny
  operations use the same method/path allowlist on Donbot and the receivers.

The pilot uses the selected hosts' existing private UI DNS names for remote
routing. Stable node-ID inventory and tag-based address discovery remain
follow-ups before more replicas can join the bubble.

| Dashboard slot | Member | Upstream path |
| --- | --- | --- |
| `/api1/` | Donbot | Local Pi-hole private bridge, `/api/` |
| `/api2/` | Clamps | Clamps private Pi-hole HTTPS origin, `/skillet-pihole-peer/v1/` |
| `/api3/` | Joey | Joey private Pi-hole HTTPS origin, `/skillet-pihole-peer/v1/` |

### Pilot API boundary

Derive the method and path allowlist from the deployed dashboard and the actual
Pi-hole v6 consumer. Start with the dashboard's statistics, query, blocking,
and inventory reads, enable/disable blocking, plus add and remove of individual exact allow/deny
domains. Permit removal of one seen network device by numeric ID. Verify
the supported operations on each instance. Keep the remaining
dashboard mutations unavailable during this pilot and make denied operations
visible in the interface.

Deny generic config writes, local DNS and CNAME writes, adlist and group
mutations, bulk imports, Teleporter import and DNS service restarts. Skillet
owns the declared private DNS records and fleet adlists. Broader administration
requires an explicit ownership decision and compatible API validation. Route
unavailable requests to their own failure response. Never retry a write on
another Pi-hole or claim atomicity for multi-member changes.

## Validate and deploy

The named Donbot VM served the pinned three-panel dashboard over the private
origin. Donbot's local panel passed API reads, one exact-domain add/remove
cycle, foreign-origin denial and configuration-write denial.
[Disposable ingress evidence](archive/ACCEPTANCE.md#2026-12-13--donbot-disposable-private-ingress)

Automatic ingress recovery still needs a booted Skillet build that knows
the dashboard declaration. The application smoke now takes its expected
Magiusstaff bridge from the same service declaration as runtime setup.
The named VM passed that check and then reached a Gokapi startup timeout,
before repeat apply. [Runtime evidence](archive/ACCEPTANCE.md#2026-12-13--donbot-magiusstaff-smoke-expectation)

1. Complete named disposable runtime and browser acceptance using the
   published image and native Pi-hole v6 with synthetic identities, names and data. Validate AMD64
   assets, Podman/Caddy wiring, browser proxy-auth behavior and API method,
   body and query preservation. Exercise valid and denied operations,
   encoded paths, forged identity, wrong tags, identity lookup outage,
   cross-origin requests, one peer offline and safe recovery. Run required
   workspace checks and capture the runtime evidence.
2. Reapply Donbot and verify the zone-level redirect, public Google login,
   Service approval, split DNS, real tailnet identity and blocking toggle.
   Grant Donbot HTTPS connectivity to Clamps and Joey, and reapply
   the two peer host profiles. Verify Donbot's access to both receiver
   routes and denial for unrelated clients through the actual tailnet path.
3. Verify reversible per-member administration and failure reporting using
   approved test data. Reapply and check reboot recovery, unchanged DNS
   service, and direct backend denial over IPv4 and IPv6. Record each result
   separately from fixture evidence.

## Dashboard fork rollout

Apply Donbot and verify that the running dashboard follows `latest`.
Verify the Combined control with an
unavailable member and check Known names after refreshing all three home
resolvers. Check the combined dashboard link on each deployed Homer page.

## After the pilot

Clamps and Joey now have dashboard and Service host declarations. Apply all
three hosts and verify approved advertisements, cross-member API access and
failover through the shared hostname. Add stable node-ID inventory, tag-based
address discovery and application-level health withdrawal and recovery. Validate trusted client identity over the shared ingress, distinct
host and dashboard failures, and repeat boot. Verify Service grants in the tailnet admin console. Roll out Roberto independently after
single-member runtime acceptance.


## Short dashboard hostname

Verify version 15 HTTPS routing on all three Home replicas. Provision a
tailnet-only resolver that serves the short name with both Service VIPs,
and restrict the Tailscale DNS rule to the short name. Confirm that a
tailnet client can open it with identity authorization. Then refresh all
three LAN Pi-hole configurations and verify the short name and redirect
target resolve publicly and Google sign-in works with Tailscale disconnected.

# Double Pi-hole bubbles

A bubble is a named group of Pi-hole instances with one
dashboard origin and a dashboard replica on each participating host. Pi-hole
continues to answer DNS independently on each host.

| Bubble | Member tag | Pi-hole members | Dashboard replicas |
| --- | --- | --- | --- |
| Home | `tag:pihole-home` | Donbot, Clamps, Joey | Donbot, Clamps, Joey |
| Italy | `tag:pihole-italy` | Roberto | Roberto after single-instance acceptance |

[Upstream Double Pi-hole](https://github.com/tursoe/Dobbelt-Pi-hole) serves a
static browser app and uses numbered same-origin API routes for two to four
Pi-hole v6 instances. Home fits that contract. The dashboard branch adds
single-instance support for Italy. Keep its origin distinct and use the native
UI until the new build passes acceptance.

## Membership and routing

Skillet declares each bubble's tag, stable host identities and numbered
routes. Every replica gets the same mapping, initially `/api1` Donbot,
`/api2` Clamps and `/api3` Joey. The first replica uses the existing private
UI DNS names. Before expanding the deployment, use Tailscale discovery to
resolve approved nodes' overlay
addresses and verify their exact bubble tag.
An unapproved node with the tag, ambiguous identity or conflicting bubble
membership stays out. Discovery can change the address of a known member.
Adding a member or reassigning a slot requires a reviewed declaration change.

Replicas track the maintained fork’s `latest` image. Podman checks for a newer
image on start and through registry auto-update so upstream syncs reach
replicas without a Skillet edit. Replicas may briefly run different builds.
The proxy allowlist stays under Skillet control across dashboard updates.

Each replica proxies each numbered route
to its specific Pi-hole, using the existing local private bridge for its own
instance and a dedicated path on each remote member's private Pi-hole HTTPS origin.
Receivers verify the connection peer through WhoIs. The Home receiver scope
requires a declared Home member hostname and the exact bubble tag. Older
receiver credentials retain the Donbot-only route during rollout. Tailnet
grants must cover TCP 443 between Home members.
Use a bounded, read-only discovery interface. Keep Pi-hole web ports private.
An unavailable member keeps its slot and returns a clear per-instance failure.
It never receives writes intended for another member.

## Authentication and configuration ownership

Caddy authorizes the human on every tailnet dashboard and API request using the
existing tailnet identity and browser origin checks. The separate remote
API route authorizes the dashboard node before forwarding to the private
Pi-hole backend. Keep the exposed methods and paths limited to the supported
dashboard operations, with denial on unknown routes and failed identity
lookups. Direct native UIs remain available for recovery.

Prefer retaining the fleet's existing proxy-authenticated Pi-hole mode.
The upstream dashboard expects app-password login and keeps native sessions
in browser tab storage. The dashboard branch adds an explicit mode that probes passwordless APIs
without a session ID. Validate that mode with the deployed dashboard and the
actual Pi-hole consumer before deployment. Keep access
control at Caddy and the peer API boundary throughout. If native app
passwords are selected later, review the impact on the existing UI and
automation, and test session continuity across replicas. Pi-hole documents
source-IP binding for sessions, so a change of proxy can require re-login.
[Pi-hole API authentication](https://docs.pi-hole.net/api/auth/)

The dashboard container registers the hostname used by Caddy on its
private bridge. After authorization and method/path validation, both
native Pi-hole hops set the same Pi-hole Host and Origin as its private
UI. The hop between nodes uses the peer's HTTPS hostname.

Homer keeps the native Pi-hole widget and links to the combined dashboard
on every host. Donbot uses the public short name when Service credentials
are present. Other hosts use the canonical dashboard name.

The dashboard permits POST to the exact blocking endpoint for each member.
Combined disable requests run independently and report per-member outcomes.
The client-removal route accepts DELETE for a single numeric network device
ID. The dashboard rechecks identity before removal. Client policy, group
assignments and historical queries have separate ownership.
The dashboard offers per-instance administration and explicit writes across
selected members. Such writes can partially succeed. Report outcomes per
member and confirm state before retrying an ambiguous write. Skillet keeps
ownership of declared private DNS records and fleet adlists. Gate dashboard
mutations of managed settings before enabling the relevant UI operations.
[Pi-hole configuration ownership](pihole-network.md#private-record-ownership)

## Shared browser address

Donbot, Clamps and Joey can advertise `svc:pihole-home`. The zone-level
`pihole` name follows Homer's HTTPS 308 redirect to the dashboard's
canonical machine name, preserving the URI. Public DNS reaches the same
ingress as Homer. Google OAuth protects every public request. The Home
resolvers use public DNS for the short name and its public dashboard
redirect target. The Home resolvers publish `pihole-home.<ui-domain>`
with both Service VIPs. The private HTTPS name is served by all three
replicas and is never the target of the public redirect. Caddy
authorizes the actual tailnet peer through WhoIs. The native Pi-hole
origin remains separate.

The workstation uses the existing provisioner to create or verify the
tagged TCP 443 Service, refusing conflicting definitions. The host must
carry both the server and home tags. Production Caddy credential version
13 carries the typed VIP pair on Donbot. Earlier credentials retain private
access. Version 14 carries the same VIP pair for Clamps and Joey. Each replica serves the Donbot dashboard hostname on the
Service VIP with tailnet identity authorization. Public Google OAuth remains on
Donbot. Version 15 adds the short hostname to each replica's HTTPS routes.
On Donbot the short hostname routes tailnet users directly to the dashboard
and redirects public users to the existing Google-protected origin. That
origin keeps the OAuth session cookie scoped to the existing UI domain.
Version 16 serves the dedicated private hostname on all replicas and restores
the public short-name redirect on Donbot. Versions 13 through 15 retain their
route behavior for installed credentials during rollout.
Host approval follows Caddy activation and precedes split DNS delivery.
Tailnet grants remain operator policy.

The systemd unit uses Tailscale Serve TUN to preserve the client IP and
TLS stream. Local VIP routes let Podman recognize the published Caddy
port. A dedicated nftables prerouting filter limits VIP traffic to
TCP 443 from tailscale0 before DNAT. Unit shutdown drains the advertisement
and removes the routes and filter. Application-level health withdrawal
and the Italy Service are future work.
[Tailscale Services](https://tailscale.com/docs/features/tailscale-services)
[Tailscale credential scopes](https://tailscale.com/docs/reference/trust-credentials)

Before rollout, verify all three replicas show the same member order and
route reads and writes to the intended peers. Exercise failed and revoked
peers, a failed replica, wrong-bubble requests, direct backend denial and
authorized access through the shared name. Confirm that existing client
DNS and native recovery access still work during those tests.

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

Each replica serves the same pinned UI assets and proxies each numbered route
to its specific Pi-hole, using the existing local private bridge for its own
instance and a dedicated path on each remote member's private Pi-hole HTTPS origin.
The pilot verifies the actual caller through WhoIs using the selected Donbot
node name and exact bubble tag. Network grants cover the intended peers and
HTTPS port.
Use a bounded, read-only discovery interface. Keep Pi-hole web ports private.
An unavailable member keeps its slot and returns a clear per-instance failure.
It never receives writes intended for another member.

## Authentication and configuration ownership

Caddy authorizes the human on every dashboard and API request using the
existing tailnet identity and browser origin checks. The separate remote
API route authorizes the dashboard node before forwarding to the private
Pi-hole backend. Keep the exposed methods and paths limited to the supported
dashboard operations, with denial on unknown routes and failed identity
lookups. Direct native UIs remain available for recovery.

Prefer retaining the fleet's existing proxy-authenticated Pi-hole mode.
The upstream dashboard expects app-password login and keeps native sessions
in browser tab storage. The dashboard branch adds an explicit mode that probes passwordless APIs
without a session ID. Validate that mode with the pinned dashboard and the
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

The dashboard permits POST to the exact blocking endpoint for each member.
The dashboard offers per-instance administration and explicit writes across
selected members. Such writes can partially succeed. Report outcomes per
member and confirm state before retrying an ambiguous write. Skillet keeps
ownership of declared private DNS records and fleet adlists. Gate dashboard
mutations of managed settings before enabling the relevant UI operations.
[Pi-hole configuration ownership](pihole-network.md#private-record-ownership)

## Shared browser address

Use `svc:pihole-home` as the shared tailnet HTTPS origin. Donbot, Clamps
and Joey each advertise a local dashboard replica. Tailscale supplies the
MagicDNS name and virtual address. Keep the per-host addresses for recovery.
Italy can have its own Service when its dashboard is ready.
[Tailscale Services](https://tailscale.com/docs/features/tailscale-services)

For the first deployment, the operator defines the Service and grants HTTPS
access in Tailscale. Approve only the intended Service hosts, either individually
or with a Service-specific auto-approver. The bubble tag identifies eligible
hosts. The Service grant controls who can connect. Leave existing enrollments,
tailnet policy and other Serve endpoints under their current ownership.

Add a caller-selected Skillet unit on Service hosts. It converges only the
declared Service endpoint through the existing local tailscaled instance.
On boot and repeat apply it waits for local proxy and dashboard readiness,
advertises the endpoint, and verifies the effective configuration. It drains
an unhealthy or deliberately stopped replica and advertises it again after
recovery. One unreachable remote Pi-hole degrades that member's panel while
the replica continues serving healthy members. Test complete host loss
separately from local application loss.
[Tailscale Services configuration](https://tailscale.com/docs/reference/tailscale-services-configuration-file)

Preserve the actual client identity at the private Caddy ingress. Evaluate
TCP forwarding with PROXY protocol to a dedicated listener restricted to the
trusted local forwarder. Verify peer identity, TLS for the Service origin,
and denial of forged metadata and direct connections before selecting that
transport. Keep the proxy authorization checks on every request.
[Tailscale Serve transport](https://tailscale.com/docs/reference/tailscale-cli/serve)

Skillet currently manages Tailscale enrollment and routing. Service host
convergence is new work. Service definition and approval can later be managed
through the Tailscale API with separate, workstation-scoped credentials.
Definition writes require the `services` scope. Device approval endpoints
also require `devices:core`. Tailnet policy changes are a separate operation.
[Tailscale credential scopes](https://tailscale.com/docs/reference/trust-credentials)

Before rollout, verify all three replicas show the same member order and
route reads and writes to the intended peers. Exercise failed and revoked
peers, a failed replica, wrong-bubble requests, direct backend denial and
authorized access through the shared name. Confirm that existing client
DNS and native recovery access still work during those tests.

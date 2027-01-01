# Pi-hole container network

Run Pi-hole and Caddy as separate containers on one Quadlet-managed
dual-stack dedicated backend bridge with strict isolation. Only Pi-hole and Caddy
join it; other application bridges cannot reach the web listener. Keep Podman's network DNS enabled and refer to Pi-hole by
its container name (`pihole`) from Caddy, so neither container needs a fixed
address and they keep independent lifecycles. Do not use a shared pod.

Publish Pi-hole DNS on host IPv4 and IPv6 port 53 for both TCP and UDP, matching
rupik. Keep its web listener on port 8088 inside the bridge; Caddy proxies
to `http://pihole:8088` without publishing the admin port on the host. Pi-hole
uses `dns_listeningMode=ALL` for bridge-network clients. Mark its fully
qualified registry image for Quadlet auto-update; the OS image already enables
the auto-update timer. The private UI route and Cloudflare DNS-only
records are described in the [private UI design](private-ui-access.md).

Pi-hole UI declarations use the same per-request Tailscale user identity gate as
Syncthing and file browsing. Tagged servers, unknown users and failed lookups are
denied. Only in that explicit mode, set `FTLCONF_webserver_api_password=` and omit
the password secret; the empty environment value persists across restarts and
overrides a retained native password without resetting DNS settings or databases.
Callers without identity protection retain native secret-based authentication.
See [upstream configuration](https://docs.pi-hole.net/docker/configuration/#setting-the-web-interface-password).

The planned second Pi-hole on joey beside clamps is a separate DNS
instance on the same power and internet connection. A possible third on remote
donbot adds site diversity. All instances offered to the same clients must
serve consistent local records and filtering policy; the synchronization
mechanism and LAN client resolver settings remain to be decided before those
hosts are deployed.

Pi-hole's host port 53 conflicts with Netavark's default Aardvark DNS listener.
When a host profile declares Pi-hole, host composition writes Podman's rootful
`dns_bind_port=54` policy once before applying its services. Container recipes
only declare their network attachments; they do not own this global setting.
This must be verified on the target uCore release. Keep the bridge
non-internal; alternate Aardvark ports have a known limitation on internal
networks.

Podman does not update an existing network's settings from a changed Quadlet.
Skillet records the accepted network definition and refuses drift. Changing
subnets or other network options therefore requires an explicit network
recreation with its consumers stopped.

References: [Podman network Quadlets](https://docs.podman.io/en/stable/markdown/podman-network.unit.5.html),
[Quadlet container networking](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html),
[Pi-hole Docker networking](https://docs.pi-hole.net/docker/).

## Private record ownership

The environment DNS namespace owns a shared relative site prefix and a collection
of structured per-device entries; it reuses the Cloudflare zone identity already
used by DDNS/UI provisioning. DDNS publishes the site name with its WAN address;
Pi-hole publishes explicit children with private addresses. Do not create a
catch-all private zone that hides unrelated public records. Private UI records
retain their existing Cloudflare/tailnet lifecycle; private records overlapping
that UI namespace are rejected.

Workstation compilation expands relative names and validates optional IPv4/IPv6
addresses and conflicts before encrypted delivery. Production host addresses
come from the canonical caller's selected networking configuration rather than
separate DNS copies. Test compilation never reads physical network entries.
DHCP is not enabled or implied by this inventory.

The dedicated DNS phase owns only Pi-hole v6 `dns.hosts`. Container convergence
never requires the private inventory. DNS apply stops the consumer before file
mutation, preserves other TOML settings/comments and records activation only
after success, so interrupted starts are retryable. All selected resolvers receive
the same environment inventory. Manual GUI edits to this managed list are
replaced. Independent off-machine backups remain necessary.

### Tailscale client names

Production home resolvers add the current Tailscale device inventory to
the encrypted DNS input at apply time. Use authorized, tailnet-owned
devices including offline members, excluding disposable smoke nodes.
The full MagicDNS name provides forward and reverse resolution for each
assigned overlay address without claiming unqualified LAN names. Reject
ambiguous addresses or names before delivery. Refresh the snapshot on
the next apply so removed devices age out without a background API client.

## Fleet adlists

Full guest apply reconciles fleet subscriptions through Pi-hole v6's HTTP API
from inside its container. This uses the existing private, identity-protected
backend and keeps the admin port off the host network. Keep the StevenBlack
stock list and add HaGeZi Multi Pro and TIF to Default. The Samsung TV-only list
belongs exclusively to the enabled Samsung TVs group. Client membership is
operator-owned. Other subscriptions, allowlists and client groups remain
operator-owned. Pi-hole's Gravity refresh runs after a managed subscription
changes or when an enabled managed list has no usable download.

The container acceptance test uses the same reconciliation policy and real
Gravity importer with four local lists. Pi-hole's supported `file://` sources
let the test verify group assignments and ingestion without depending on public
feeds. The production URLs stay fixed in the fleet declaration.

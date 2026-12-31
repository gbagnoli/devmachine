# Caddy ingress

Host callers declare services, container upstreams and optional aliases. Names
default to private `<service>.<host>.<ui-domain>`; Caddy publishes ports 80 and 443 over
IPv4 and IPv6. For each configured hostname, Caddy redirects HTTP to HTTPS and
adds an HSTS header with a one-year max age to HTTPS responses. HSTS is scoped
to configured hostnames and does not include subdomains. Run Cargo commands from
`skillet`.

The shared [Homer dashboard](../homer/README.md) uses the machine name
`<host>.<ui-domain>` and also has a zone-level `ui.<host>.<zone>` alias. Both use
the same private authorization gate as its canonical UI name. Skillet generates
its links from selected UI sites.

## Credentials and DNS

Complete [Cloudflare issuer/zone setup](../workstation/docs/cloudflare.md).
CLI environments are `production`/`test`; vault groups are `prod`/`test`.
Production delivery creates/reuses the vault child token at
`skillet/environments/prod/hosts/<host>/cloudflare/acme-token`. Never deliver the
master issuer token. Smoke UI provisioning creates a bounded disposable token.

Skillet publishes DNS-only machine A/AAAA records for its Tailscale addresses,
canonical UI CNAMEs to that machine name, and aliases to the canonical UI name.
Homer's machine-name alias uses the existing A/AAAA; it adds no CNAME there.
Do not enable Cloudflare proxying or configure Tailscale split DNS for these names.
Clients need tailnet connectivity and a resolver that accepts these DNS answers.

## Public services

Caller `public_names` select zone-root labels and public access. Donbot's Joplin
uses `notes.<zone>`, derived from the environment's Cloudflare zone ID, without
the UI prefix or host label. Other services keep their declared private policy.
Public native application authentication remains enabled; proxy identity headers
from clients are stripped. Configure native application accounts before public
activation, including replacing Joplin's default admin credentials.

Supply a routable destination with `--public-target`: either an existing public
DNS hostname or a public IP address, repeated for IPv4 and IPv6. Test provisioning
also accepts explicit private LAN/ULA addresses; production continues to require
public addresses. Loopback, link-local and Tailscale destinations remain refused. With IPs, Skillet
creates `public.<host>.<zone>` A/AAAA records and service CNAMEs to that machine.
With an existing hostname, public service CNAMEs target it directly. Private
records keep the separate Tailscale machine target. No extra vault name entries
are needed; missing public destinations fail before deployment/provider changes.

```sh
cargo run --release -p skillet -- apply donbot --public-target PUBLIC_DESTINATION
cargo run --release -p skillet -- test vm provision donbot INSTANCE --with-ui --public-target PUBLIC_DESTINATION
```

Replace `PUBLIC_DESTINATION` with the public IP or hostname. This publishes DNS;
provide edge/NAT routing to Caddy's TCP 443 separately. A passt VM does not have a separate
LAN address: its apparent guest address can mirror the VM host. Use an actual
reachable routed/bridged address for LAN clients; a VM-internal bridge address
only supports in-guest checks. Localhost passt forwarding
does not prove internet reachability. The VM probes Joplin and both Jellyfin names through
Caddy using their public Host/SNI. Joplin ping and Jellyfin public server info
must work, while unauthenticated native account APIs must fail. Staging verification skips CA trust only for test policy;
production verification checks the normal certificate trust chain.

Public payloads use version 6. A matching retained older Joplin payload stays at
its previous private, identity-protected name until redelivery. Deploy the matching
binaries and redeliver Caddy/Joplin configuration to select the public route.

## Provision

```sh
cargo run --release -p skillet -- secrets deliver HOST caddy --target USER@ADDRESS --activate
# Existing owned disposable VM, with staging ACME:
cargo run --release -p skillet -- test vm provision HOST INSTANCE --with-ui
```

Tailscale must be enrolled first. [Remote apply](../workstation/README.md#apply-a-production-host)
handles that order. Caddy delivery installs `caddy_sites` and
`cloudflare_acme_token` before its consumer runs. Inspect `caddy.service` and
`skillet-caddy-apply.service`; the generated Caddyfile is under `/etc/skillet`.
Certificates persist with Caddy state under `/var/lib/data`.

Before changing the zone/prefix on a disposable run, dispose of it with its
recorded configuration. Destroy removes owned records and revokes child tokens;
keep the workstation issuer available for cleanup. Staging certificates are
untrusted; the staging test performs its own certificate checks.

## Jellyfin cache

Donbot selects the typed `JellyfinStatic` policy. It uses the controlled
`ghcr.io/gbagnoli/skillet-caddy:cache-v1` image built by
[the image workflow](../../../.github/workflows/caddy-image.yml).
Publish that image before deploying a cache-enabled host; normal non-cache hosts
retain their existing Cloudflare Caddy image. Build locally without installing
tools: `podman build -t ghcr.io/gbagnoli/skillet-caddy:cache-v1 crates/caddy/image`.

Only anonymous GETs for selected `/web/` asset extensions enter the cache.
Queries, authentication headers, cookies, ranges, artwork APIs and media bypass
it. Upstream cache directives are respected; absent directives default to
`no-store`. Keys include host/scheme/path/representation, are hashed and hidden;
access logging and public purge APIs are disabled. The maximum stored response
is 2 MiB. The fallback TTL is ten minutes; explicit upstream freshness takes
precedence. Stale serving is disabled. No protected media cache parity is claimed.

Simplefs has a 64 MB target and 2048-entry limit. Its dedicated 128 MiB tmpfs is
the hard filesystem cap, and the cache-enabled Caddy container is limited to
512 MiB memory with `GOMEMLIMIT=384MiB`. Cache contents vanish on container
replacement, leaving certificate storage untouched. No cache data is synchronized
or snapshotted. Version 7 payloads bind policy to the caller; earlier payloads
remain uncached until explicit redelivery. See the
[remaining cache gates](../../../plan/JELLYFIN-CADDY-CACHE.md).

## Identity-protected UIs

Pi-hole, Syncthing (canonical name and aliases), File Browser Quantum and Home Assistant use
identity protection. Home Assistant also retains its native login.

For caller-declared identity protection:

1. Put complete allowed Tailscale `LoginName` values in Password at
   `skillet/tailscale/ui-users`, separated by commas or newlines; Username is
   unused. Obtain names with `tailscale status --json` on an authenticated client.
2. In Tailscale Access controls, grant those users access to server/smoke tags on
   `tcp:443`. Tag ownership alone does not grant connectivity.
3. Audit the vault, then redeliver Caddy credentials after changing the allowlist.

Requests from unknown or disallowed clients are denied. Tagged devices require
a caller-declared machine grant.

If a private UI reports a tailnet policy denial or a dual-access UI sends
tailnet clients to Google, check DNS first. From a user-owned tailnet device,
open a fresh connection to the server's Tailscale address. Check
`sudo nft list table inet skillet_tailnet_ui` on the server for increasing
IPv4 or IPv6 counters. Caddy loads `/etc/skillet/tailnet-ui.nft` on start
to preserve the peer through Podman port forwarding. An identity policy
denial means the request reached the authorization broker.

For Home Assistant only, `tag:ha-assistant` can access the exact `/api/mcp`
endpoint. Grant that tag connectivity to the HA host on `tcp:443` in Tailscale
and configure the assistant with its own HA authentication token. The proxy
preserves `Authorization`; the tag grants no access to other paths or UIs.
Do not place the tag in the human `ui-users` allowlist.

On Donbot, the `tag:arr-manager` grant covers Sonarr, Radarr, Lidarr, Prowlarr
and SABnzbd through their existing HTTPS hostnames. Define the tag in
Tailscale Access controls, assign it to the intended machines and grant it
`tcp:443` to Donbot's tailnet address. Use the existing application API keys
when calling native APIs. The guest needs the updated Caddy configuration and
a running Skillet broker that supports the new scope. Verify a tagged client
can reach the selected services and receives a denial on an unrelated UI.

The authorization
socket is `/run/skillet-tailnet-ui/auth.sock`; tailscaled's socket is
`/run/skillet-tailscale/tailscaled.sock`. Do not forward private backend ports or
mount these sockets into unrelated containers. On SELinux hosts, inspect
`skillet-tailnet-ui-policy.service` as well as `skillet-tailnet-ui.service`;
the loader must succeed before the broker starts. The managed policy is
`/etc/skillet/selinux/skillet-tailnet-ui.cil`. Keep enforcement enabled. The backend needs Netavark
`isolate=strict` support. [File Browser Quantum](../filebrowser/README.md) uses this gate without
an additional application login. Headscale identity acceptance is not established.

If a private UI needs a browser cross-site read endpoint, declare its exact
GET path on that service. Caddy allows that path through the Fetch Metadata
guard only when `Origin` is absent or matches the service origin. Foreign
origins remain denied, and the request still passes the tailnet identity gate.
Do not use prefixes or wildcard paths.

Designs: [private access](../../../design/private-ui-access.md),
[identity gate](../../../design/tailnet-ui-authentication.md),
[Cloudflare lifecycle](../../../design/cloudflare-ui-lifecycle.md).
Public policy: [public service access](../../../design/public-service-access.md).
Acceptance backlog: [UI plan](../../../plan/GENERIC-PRIVATE-UIS.md).

## Host-network upstreams

Caller declarations select bridge DNS or `HostLoopback` transport. Host-loopback
services bind their HTTP listener locally and use a dedicated confined Unix relay
mounted only into Caddy. Version 4 delivery carries the transport; retained bridge
payloads keep their existing defaults. Redeliver Caddy credentials after adding a
new host UI. Native application authentication remains application-specific.


## Mixed sharing services

A caller can attach a versioned public-sharing policy to a private UI. Gokapi's
private UI retains the user identity gate; `send.<zone>` resolves to the separate
public destination and permits only the pinned application's sharing routes.
Redeliver Caddy credentials when selecting the new service. See
[Gokapi setup](../gokapi/README.md) and the
[access design](../../../design/public-service-access.md#gokapi-sharing-boundary).

## Parallel public-service preparation

Public delivery defaults to preparation mode. Caddy serves temporary names such
as `video.donbot.example.invalid` and the declared final aliases, with TLS for
both. Only temporary public DNS is published; existing final DNS stays untouched.
The environment zone comes from KeePassXC, never a literal domain in source.
Use the same public target arguments as ordinary delivery:

```sh
cargo run --release -p skillet -- apply donbot --public-target PUBLIC_IP
cargo run --release -p skillet -- test vm provision donbot media --with-ui --public-target TEST_LAN_IP
```

At the deliberate cutover, add `--publish-public-aliases`. This selects the final
canonical URLs and publishes both temporary and final DNS. Existing records
owned by another deployment or unmanaged records are still refused; inspect and
retire the old service records deliberately at cutover rather than bypassing
ownership checks. There is no implicit takeover of Calculon's DNS. Once final
aliases are active, retain that flag on subsequent apply/delivery; omitting it
fails before DNS mutation rather than silently deleting live final records.

To move only selected public sites, use remote apply with repeatable
`--publish-public-service SITE`. For example, select `joplin` and
`gokapi-sharing` to publish their final names while leaving the media aliases
in preparation. Repeat all selected sites on subsequent applies until they
are all active. The active image must support the scoped Caddy payload before
the CLI will publish these records. Existing records still require explicit
retirement if another deployment owns them.

Jellyfin/Plex aliases proxy equivalent requests. Joplin declares strict canonical
origin handling: aliases redirect with HTTP 307 and preserve the URI. Its
`APP_BASE_URL` follows the temporary canonical name during preparation and the
final name at cutover. Re-login after this one-time transition is accepted.
Version 10 binds these policies to the caller; old payloads retain their prior
names/policy until redelivered. Use current matching guest binaries for delivery.

## Google login pilot

Create a Google OAuth **Web application** client with the authorized redirect
URI `https://auth.<host>.<ui-domain>/oauth2/callback`. Register the intended
accounts as test users if the Google consent screen is in testing mode. The
existing `skillet/tailscale/ui-users` allowlist supplies the same lowercase
email identities to Google sign-in and the tailnet identity path.

Create `skillet/environments/prod/hosts/donbot/google/oauth` in KeePassXC.
Put the client secret in **Password**, the Google client ID in the
`client-id` custom field, and the output of this command in the `cookie-secret`
custom field:

```sh
openssl rand -base64 32 | tr '+/' '-_' | tr -d '=\n'
```

Normal Donbot apply delivers the entry with the encrypted Caddy configuration.
Leaving the entry absent retains tailnet-only routes. The pilot still needs its
public and split DNS changes before browser sign-in can be verified.

After a verified public DNS cutover, Skillet retains it using the
`public-addresses` custom field of the same vault entry. Set it to the explicit
public IPv4 address and, if verified, a comma-separated public IPv6 address.
Before setting it for the first time, move private CNAMEs to the dedicated
tailnet target and allow their old TTL to expire. The zone-level Files name
redirects to the canonical Files UI.

### Home Assistant public relay

Define `tag:ha-relay` in the tailnet policy and assign it only to Donbot. Keep
Donbot’s existing server tag. The relay requires the Tailscale node name
`donbot` and the relay tag. If traffic is restricted by tailnet policy, permit
Donbot to reach Clamps over TCP 443.

Apply Clamps first, then apply Donbot with its normal public destination.
Donbot’s existing production Google OAuth entry must include its public
addresses for DNS publication. The existing callback URI is reused. Donbot
publishes `home.<zone>` as the entry point and serves the authenticated page
at `homeassistant.<host>.<ui-domain>`. Its Homer dashboard lists the public
entry point alongside the existing private Clamps link.

For the Companion app, use `https://home-bypass.<zone>` and sign in with a
native Home Assistant username and password. Apply Clamps before Donbot so
Clamps accepts the dedicated relay and forwards the phone's address for native
authentication. The same Donbot public DNS deployment publishes this hostname.
Verify sign-in, token refresh, WebSocket updates and a background sensor update
on cellular with Tailscale disabled.

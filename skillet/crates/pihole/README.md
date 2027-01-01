# Pi-hole

The caller must declare Pi-hole. Run Cargo commands from `skillet`.

## Credentials and apply

Clamps and Joey use [Caddy identity protection](../caddy/README.md#identity-protected-uis).
Open the Pi-hole hostname from an allowed person's untagged Tailscale client;
there is no additional Pi-hole password. DNS remains available on host port 53.

```sh
cargo run --release -p skillet -- apply HOST
```

Apply updates the private backend and redelivers the matching Caddy policy.
Do not clear a password manually on an old shared network. Existing DNS settings,
lists and query data are preserved. Old web-password vault entries are unused for
these hosts and may be removed after migration; Skillet does not delete them.

A caller without identity protection retains native login. Only that mode uses
`skillet/hosts/<host>/pihole/web-password` in KeePassXC Password and
`secrets deliver HOST pihole`; fresh native credentials are generated and saved,
while missing entries for an existing host require restoring the original entry.
Disposable native credentials remain separate from production.

## Service and storage

Pi-hole publishes host IPv4/IPv6 port 53 over TCP and UDP. The UI is private on
dedicated strictly isolated bridge port 8088 through [Caddy](../caddy/README.md), not published on the host.
Persistent configuration/logs are under `/var/lib/data/pihole/{etc,log}`.
Inspect `pihole.service` and its journal. Preserve a working bootstrap resolver
while Pi-hole is down; follow [native networking](../network/README.md) for DNS.

## Private DNS records

Create `skillet/environments/<environment>/dns/local-prefix` in Password: the
relative site name below the Cloudflare zone selected by the existing
`dns/cloudflare-zone-id`. The zone name is resolved through the workstation's
Cloudflare token creator. The default DDNS template uses this same prefix for
its public A record; local device records are delivered only to Pi-hole.

Under `skillet/environments/<environment>/dns/entries/`, create one entry per
device. Username/Password are unused; custom fields are:

| Field | Value |
| --- | --- |
| `names` | Optional comma/newline-separated relative names; defaults to the entry title |
| `ipv4` | Optional single IPv4 address |
| `ipv6` | Optional single IPv6 address |

At least one address is required. For example, title `printer`, prefix `home`
and zone `example.invalid` produce `printer.home.example.invalid`. Multiple
names are hosts aliases, not CNAME records. Do not enter full zone-qualified
names. Conflicting names, malformed addresses and nested entry groups fail
validation. Records inside the tailnet UI namespace are rejected to preserve
its existing access path. No DHCP configuration is created.

All selected production Pi-hole hosts receive the same inventory. Host records
are generated from caller-selected static networking: `<host>` uses wired when
selected, otherwise Wi-Fi; `<host>-wifi` names the additional Wi-Fi address.
Do not duplicate these names manually. Generated records currently use IPv4;
manual entries accept IPv6 independently. Test delivery reads only test entries
and never reads physical network addresses.

`skillet apply HOST` stages and applies DNS after the container is configured.
To deliver only local records:

```sh
cargo run --release -p skillet -- secrets deliver HOST pihole-dns --activate
```

Use `test vm provision HOST INSTANCE --with-pihole-dns` for an owned VM. With
`--activate`, only the DNS apply unit is started. On the guest it stops Pi-hole
when changes are needed, updates only `dns.hosts` in its existing v6 TOML file,
and restarts it. Other settings/comments are preserved. Activation failures
remain retryable. Routine container convergence no longer writes `custom.list`.
Existing legacy files are left intact for inspection; migrate their records
into the vault explicitly. Skillet owns the complete `dns.hosts` list: GUI edits
to that list are replaced on the next DNS apply. An empty inventory clears the
managed list; it does not leave old records unmanaged.

Before first apply, move the old per-host `cloudflare/ddns-dns-name` value to
shared `dns/local-prefix` in each used environment. Verify delivery before
removing the old entry. Host-specific multi-record DDNS template overrides
remain explicit and must reference their own documented leaves.

Design: [service network](../../../design/pihole-network.md).

## Tailscale client names

Apply Donbot, Clamps and Joey after adding, renaming or retiring a machine.
Each production DNS apply reads the existing provisioner’s device inventory
and installs MagicDNS names for both address families. Reverse lookups
return the full name. Pi-hole can retain cached names until its next refresh.
The dashboard fork also reads the local DNS list for **Known names**.

Use **Clients** to remove a previously seen network device after checking
the selected server and all addresses in the confirmation. The entry can
return if the client makes another query. Query history and configured
client policies are independent.

## Donbot split DNS

Donbot selects tailnet-only DNS ingress. Skillet installs a dual-stack
nftables filter before Pi-hole starts. It drops TCP and UDP port 53 arriving
outside Tailscale, loopback, and Podman bridges, before Podman can translate
the destination. Podman bridge DNS stays reachable to containers.
Clamps and Joey keep their existing DNS ingress.

When the Google OAuth pilot entry is present, Donbot's normal Pi-hole DNS
apply also supplies local addresses for the pilot and login hostnames.
Skillet derives them from the Caddy declarations and the guest's Tailscale
addresses, preserving the configured LAN inventory. Tailscale's restricted
nameserver and public Cloudflare records are configured separately.

## Fleet blocklists

Full apply enables StevenBlack Hosts, HaGeZi Multi Pro and HaGeZi TIF in the
Default group. It adds the Samsung TV-only list to **Samsung TVs**. In the
Pi-hole UI, open **Group Management → Clients** and add that group to each
Samsung TV alongside **Default**. Repeat on each resolver the TV uses. Skillet
leaves client assignments to the operator.

Check **Lists** after apply for a successful Gravity download. Pi-hole's usual
Gravity schedule refreshes the subscriptions thereafter. See the
[Pi-hole design](../../../design/pihole-network.md#fleet-adlists).

Run `cargo test -p skillet_pihole real_pihole_ -- --ignored` with Podman to
exercise the v6 API. The Gravity test initializes an empty database and imports
four local lists in an isolated container. A failure reports the first unusable
managed list and its Pi-hole status. Check live feed availability in **Lists**
on each resolver after apply.

## Donbot Double Pi-hole pilot

The dashboard uses `ghcr.io/gbagnoli/dobbelt-pi-hole:latest`. Apply Donbot
once to switch from the original digest. Subsequent builds roll out through
`podman-auto-update.timer`. To check for a newer image immediately, run
`sudo systemctl restart double-pihole.service` on Donbot.

With Donbot's existing Homer dual access configured, open
`https://pihole.<zone>/`. The Home Pi-hole resolvers use public DNS for the short name and its
redirect target. Tailnet clients can open `https://pihole-home.<ui-domain>/`.
The Home Pi-hole resolvers return both Service addresses for this private
name.
Public DNS reaches Donbot, which redirects to
`https://double-pihole.donbot.<ui-domain>/` for Google sign-in.

Give the [provisioner](../host-profiles/docs/tailscale.md) Services
Read/Write alongside Devices Core and Auth Keys. Let the provisioner own
`tag:pihole-home`, retain `tag:skillet-server` on Donbot, and add
`tag:pihole-home`. Grant intended users TCP 443 to `svc:pihole-home`.
Apply Donbot with the same public targets and publication settings as
Homer. Skillet creates the Service, starts `skillet-pihole-home.service`
and approves the host. For remote panels, allow Donbot HTTPS to Clamps
and Joey and apply their profiles to update both API receivers.

The dashboard authenticates through Caddy. It can read all three selected
Pi-holes, toggle blocking, remove individual network entries and add or remove exact allow/deny domains. Other dashboard write
operations return a denial during the pilot. Use the existing native Pi-hole
UIs for recovery and operations outside the pilot. The [rollout plan](../../../plan/DOUBLE-PIHOLE.md)
tracks the remaining runtime and failover checks.

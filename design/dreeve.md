# Dreeve on Donbot

## Instance runtime

Run one Dreeve instance per person on Donbot. Each instance has its own web
container, daemon, SQLite database, watch directory and backups. Its Garmin
connector owns a separate sync ledger and token directory. Sharing the web
and daemon volumes within a single instance follows Dreeve's storage model.
Separate instances keep imported activities and Garmin sessions isolated.

The Dreeve crate renders a web and daemon pair for each slot on a
caller-selected private network. It can render a boot-managed connector
on a separate outbound network once the caller verifies enrollment. Its
Garmin credentials are account-scoped at `skillet/dreeve/garmin/primary`
and `skillet/dreeve/garmin/secondary`. Primary is required. The secondary
slot is provisioned only when its Garmin account entry is supplied. Donbot
selects the crate and boots the web and daemon from encrypted inputs.
The primary application entry enables credential delivery for the selected
host.
The Dreeve and Garmin connector Quadlets reference their upstream `:latest`
tags. Pull and automatic update directives remain at their defaults, so boot
does not force a registry pull or opt these containers into Podman's updater.

## Identity routing and enrollment

The shared entry point is `fit.<zone>`, with
`dreever.donbot.<ui-domain>` as its canonical login-routing origin. The
alias redirects to the canonical origin so the existing Google session cookie
can stay scoped to Donbot's UI suffix. Each destination has its own HTTPS
hostname under that suffix and its own Dreeve `APP_URL`.

The [dual-access proxy](private-ui-access.md) verifies Tailscale identity or
Google sign-in before selecting a destination. Each provider login defaults
to the Garmin Username and may be overridden independently. The resolved
logins must already belong to the shared UI allowlist. Each destination enforces
that mapping independently on every request. Unknown identities are denied.
The app's native admin login remains available behind the proxy. The
connectors initiate outbound sync and have no browser ingress.

Hostnames derive from environment configuration. Identity mappings and
credentials are delivered through the vault and encrypted guest credentials.
Garmin credentials are supplied interactively by the enrollment script.
The root-owned enrollment receipt supplies the connector email. Retained
vault Username and Password fields are optional. Missing enrollment emits
a warning during host apply. Background sync uses the saved
session only after explicit enrollment. The native backup timer operates
within each dashboard and the primary Garmin import defaults to 30 days. Protect the session files as credentials and keep them outside the
application backup scope.

## Admin single sign-on

Each instance can use Google OIDC for its admin session. The proxy keeps
checking the selected account on every request, including the exact OIDC
callback. The application allows only the instance owner's verified Google
email. The encrypted application credential is version 2 when it carries
OIDC configuration. It reuses the host Google OAuth client ID and secret.
The proxy and Dreeve have separate callbacks and sessions. The client secret
is passed as a Podman secret.
Password login stays available until the operator explicitly switches the
instance to OIDC-only after testing sign-in.
The OAuth2 Proxy Quadlet likewise uses its upstream `:latest` tag without
adding automatic update or boot-time pull directives.

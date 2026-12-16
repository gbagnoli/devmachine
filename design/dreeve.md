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
slot is provisioned only when its account entry is supplied. Host selection and encrypted
enrollment delivery are still planned.

## Planned identity routing and enrollment

The shared entry point is `fit.<zone>`, with
`dreever.donbot.<ui-domain>` as its canonical login-routing origin. The
alias redirects to the canonical origin so the existing Google session cookie
can stay scoped to Donbot's UI suffix. Each destination has its own HTTPS
hostname under that suffix and its own Dreeve `APP_URL`.

The [dual-access proxy](private-ui-access.md) verifies Tailscale identity or
Google sign-in before selecting a destination. Map each person's full login
in both providers to a single configured instance. Each destination enforces
that mapping independently on every request. Unknown identities are denied.
The app's native admin login remains available behind the proxy. The
connectors initiate outbound sync and have no browser ingress.

Hostnames derive from environment configuration. Identity mappings and
credentials are delivered through the vault and encrypted guest credentials.
Garmin passwords are used for enrollment. Background sync uses the saved
session. Protect the session files as credentials and keep them outside the
application backup scope.

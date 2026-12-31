# Partiu on Donbot

Partiu is a single multi-user application with native SQLite, a background
mail import scheduler and a web UI. The selected Donbot caller runs the fork's
latest image on a dedicated private bridge; Caddy is the only
web ingress. Keep incoming SMTP disabled and use native per-user IMAP settings.
Google login and the Tailscale identity policy protect browser access. By
default native Partiu accounts retain ownership and collaboration authorization.
Native OIDC can link those accounts using the existing Google client. Preserve
native password recovery during enrollment and never link by username alone.

## Hosted email parsing

Donbot selects review mode separately from planner suggestions. Only a native
OpenAI profile on the official endpoint may reuse the planner model and key.
Partiu checks provider and endpoint equality before sharing credentials.
Missing or incompatible profiles disable email AI. Local parsers run first.
Each Partiu account must consent before eligible messages can leave the host.
Extracted suggestions require explicit human confirmation before import.
Two people sharing one native account also share its consent and daily quota.

## Private mail artifacts and covers

The existing private data mount holds the database, rotating diagnostics,
sanitized sample files and selected covers. Partiu owns rotation, sample
pruning, consent and export approval. Keep subjects out of the diagnostics
and keep the artifacts off public routes. The existing private full-state
backups include these files and the associated database records. Treat the
Syncthing replicas as private application backups.

The operator confirmed approval to store selected Unsplash covers locally.
The optional production access key travels in the encrypted settings and a
Podman secret. The application uses Commons when the key is absent. The
additional secret key has no role in this integration.

## Shared household account

The opt-in shared login grants two explicitly selected people the same
existing Partiu administrator account. This gives either person access to
all bookings, settings, mailbox connections and integrations, including trips
where only one of them travels. The account ID pins the existing data owner.
The operator enrolls that account before enabling shared access. Both logins
must already be authorized for the private UI. Adding another dashboard user
does not grant that user access to this account.

Caddy removes caller-supplied identity headers and checks the actual peer
through the existing [dual-access gate](private-ui-access.md). Only the
authenticated Partiu route asserts a verified login to the application. The
application is on a dedicated, strictly isolated bridge shared with Caddy,
without published ports. The bridge and the host are part of the trust
boundary. Public calendar reads carry only their native bearer token.

In shared mode Partiu resolves the verified login against the encrypted
policy on each request. It requires the pinned admin account to exist and
retain its privileges. Missing or ambiguous identity, denied logins and
invalid configuration fail closed. Native login and OIDC cannot select a
different account. Removing the shared policy returns to native sign-in and
preserves the account, its mail settings and subscription tokens.

## Calendar subscriptions

Use the existing host UI namespace as the canonical browser origin, reachable
through the dual-access configuration. The calendar feature builds subscription
URLs from the browser origin. Only the exact versioned bearer-token feed route
accepts unauthenticated GET and HEAD requests; native token validation and
revocation remain authoritative. Strip browser credentials and identity headers
on that route and exclude its token-bearing URL from proxy diagnostics. Other
requests keep the existing identity gate and native account checks.

The public route matches the raw path `/api/calendar-feeds/partiu_cal_<token>/travel.ics`
with a 43-character base64url token and no query. Caddy credential payload version
18 selects this same-origin policy. Earlier retained credentials keep their
original declared site inventory during an update. The public feed is activated
when the caller delivers the new Caddy credential. The native OIDC callback is
an exact top-level GET navigation exception which still requires proxy identity
authorization. See [public and mixed service access](public-service-access.md).

The application's persistent directory contains its SQLite database, mail
cache and other native assets. Preserve the generated signing/encryption key
across upgrades and restoration. Integrations are optional vault inputs; missing
keys leave the corresponding features disabled. AI suggestions additionally need
explicit provider settings. Deliver secret values through the existing encrypted
credential and Podman secret mechanisms. Store completed, consistent backup
archives in the selected shared Syncthing backup directory; raw application
state stays private.

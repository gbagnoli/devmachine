# Partiu on Donbot

Partiu is a single multi-user application with native SQLite, a background
mail import scheduler and a web UI. The selected Donbot caller runs the fork's
calendar-subscriptions image on a dedicated private bridge; Caddy is the only
web ingress. Keep incoming SMTP disabled and use native per-user IMAP settings.
Google login and the Tailscale identity policy protect browser access, and
native Partiu accounts retain ownership and collaboration authorization. Native
OIDC can link those accounts using the existing Google client. Preserve native
password recovery during enrollment and do not automatically link by username.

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

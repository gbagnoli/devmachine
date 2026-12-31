# Partiu

Partiu is an optional trip-planning service selected in the host profile. Its
settings are delivered as one encrypted guest credential. The generated
`skillet/partiu/secret-key` entry is shared by production hosts; disposable test
VMs use `skillet/environments/test/hosts/<host>/instances/<instance>/partiu/secret-key`.
Skillet creates the key before delivery and will not replace it when an existing
guest credential is present.

Optional production integration entries are `skillet/partiu/carto-api-key` and
`skillet/partiu/aviationstack-api-key`. AI suggestions use
`skillet/partiu/ai-suggestions-provider` with optional
`ai-suggestions-model`, `ai-suggestions-base-url`, and `ai-suggestions-api-key`
entries under `skillet/partiu/`. Set the provider to `anthropic`, `openai`,
`openai-compatible`, or `ollama`. Anthropic has a default model; OpenAI needs
an explicit model. Both require an API key. OpenAI-compatible and Ollama need
a model and HTTPS base URL. Supply an API key if the endpoint requires one.
Provider-specific credentials are omitted on test VMs. See the
[vault checklist](../../../SECRETS.md#partiu) for exact entry paths and fields.

## Email review on Donbot

Set the **Password** fields of `skillet/partiu/ai-suggestions-provider`,
`skillet/partiu/ai-suggestions-model` and `skillet/partiu/ai-suggestions-api-key`
to `openai`, the chosen model ID and its key. Leave `ai-suggestions-base-url`
unset for the official endpoint. A full apply reuses this profile for email
review when the host enables `openai_email_fallback`. Incompatible profiles
disable email AI while keeping planner suggestions configured.

Check **Settings → Optional integrations** for the selected provider, model,
review mode and 20 calls per user per UTC day. Each request allows 4,096
output tokens and 90 seconds. Enable email AI consent in Settings only if
you want eligible booking text, including attachment text, sent to OpenAI.
After local parsing, eligible unsupported emails can receive suggestions.
Check the draft, correct it and select which bookings to import. When two
people use the shared administrator account, they share its consent and quota.

## Diagnosing forwarded mail

Partiu rotates its private DEBUG log at 10 MiB and retains five older files.
Subjects are excluded. After a sync, inspect the latest events on the host
without printing message text, identifiers or credentials:

```sh
sudo tail -n 100 /var/lib/data/partiu/data/logs/email-sync.jsonl |
  jq -c '{timestamp,event,stage,status,outcome,reason,error_class,duration_ms}'
```

Check mailbox retrieval first, then parser selection, extraction and review
outcomes. For provider usage and consent, also check the email review settings.
The container sees the same file at `/app/data/logs/email-sync.jsonl`.

## Parser samples and trip covers

Use **Settings → Parser samples** to opt into private collection of sanitized
unsupported bookings. Review redactions and expected results before approval
or export. The archive retains samples for 90 days, up to 500 per user and
250 MiB of storage. The existing private data mount holds the sample directory
`.partiu.db.parser-samples`, diagnostics and `images/trips`. The seven daily
Syncthing backups include these artifacts. Restrict access to all replicas.

With local hosting approved, put the Unsplash **Access Key** in the **Password**
of `skillet/partiu/unsplash`. Skillet passes it as the `UNSPLASH_ACCESS_KEY`
Podman secret. The additional `secret-key` field is unused. Omitting the key
selects Wikimedia Commons. Confirm search, a second results page and attribution
on a test trip. After container recreation the selected WebP and credits should
still be visible.

## Shared account behind Google and Tailscale

To map both approved proxy identities to one existing Partiu admin, create
`skillet/partiu/shared-admin` in KeePassXC. Set **Username** to that account's
positive numeric Partiu user ID. Set **Password** to exactly the two full
Google/Tailscale LoginName values, separated by a comma or newline. Both values
must be distinct and already present in `skillet/tailscale/ui-users`. This
entry is optional and production-only. With it present, Skillet sends the
`PARTIU_PROXY_ADMIN` Podman secret, disables native Google OIDC provisioning,
and the Partiu shared-account mode disables native username/password login. The
declared Caddy Tailscale identity gate remains required.

To find the numeric ID, sign in to Partiu as the existing admin and open
`/api/auth/me`; use the `id` value only after confirming `is_admin` is true.
The numeric ID must belong to the shared admin account that already exists in
Partiu. For recovery or to return to normal per-user accounts and Google account
linking, remove the entry and reapply Donbot with Skillet so the proxy mapping
is removed. Do not delete the Partiu admin account or its database to change
this setting.

Run a full Donbot apply when enabling or disabling this mode so the proxy
and application settings converge together. Before reboot, verify the apply
promoted a build with shared-admin support or that the booted image already
includes it. An older image runner rejects the new settings at startup even
when the previously rendered container starts successfully.

Each person opens the same
dashboard using their own verified login. Both can change all account data,
including the mailbox, API keys, trips and calendar subscriptions. Removing
someone from the two-login policy blocks their next private request after
apply. Revoke any previously issued calendar URLs separately when needed.

## Native login

Google OIDC reuses the host's Google OAuth client. Register this callback in the
Google application, using the canonical Partiu hostname and UI domain:

```text
https://partiu.<host>.<ui-domain>/api/auth/oidc/callback
```

Complete the native admin setup behind Skillet's identity gate. Users link
their Google accounts from Partiu's account settings and enter their individual
Gmail app passwords in the native mailbox settings.

## Calendar subscriptions

Calendar subscriptions expose only the exact feed URL returned by Partiu:

```text
/api/calendar-feeds/{token}/travel.ics
```

The token grants feed access. Keep the full URL private and revoke or regenerate
it from subscription settings if it is exposed.

The daily timer stops the application briefly, publishes a consistent archive
under `/var/lib/data/syncthing/data/backups/partiu`, restarts it and retains seven
completed archives. Restore requires the original Partiu signing/encryption key.
Back up and restore on the host with:

```bash
sudo skillet partiu backup
sudo skillet partiu restore --archive /var/lib/data/syncthing/data/backups/partiu/partiu-TIMESTAMP.tar
```

## Refresh the image

The fork publishes `latest` from its deploy branch. Record the running image
before refreshing the cache. Use an existing daily archive only if it captures
all data that must survive rollback. Otherwise take a fresh backup and check
that it contains the database. Keep the saved digest and archive together.

```sh
sudo podman inspect partiu --format '{{.ImageDigest}}'
sudo skillet partiu backup
sudo podman pull ghcr.io/gbagnoli/partiu:latest
sudo podman image inspect ghcr.io/gbagnoli/partiu:latest --format '{{.Digest}} {{index .Labels "org.opencontainers.image.revision"}}'
```

Verify the revision includes `eb9b841`. Use a full workstation apply with the
updated runner and vault to deliver the new credential. A retained runner that
predates Unsplash rejects the additional settings field. After apply, confirm
the image digest matches the running container. Restart `partiu.service` if
the running container still uses the previous image. Check startup and database
migrations before opening existing trips.

For rollback, stop Partiu, restore the previous image by digest under the
configured tag and reapply the matching Skillet revision and vault settings.
If migrations require reverting the database, restore the matching pre-upgrade
archive while the service is stopped, then start the service. Restoring an
archive rolls back all trip edits made since that backup.

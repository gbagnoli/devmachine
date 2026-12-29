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

## OpenAI flight extraction on Donbot

Set the **Password** fields of `skillet/partiu/ai-suggestions-provider`,
`skillet/partiu/ai-suggestions-model` and `skillet/partiu/ai-suggestions-api-key`
to `openai`, the model ID (for example `gpt-4.1-mini`) and the OpenAI API key.
Leave `ai-suggestions-base-url` unset. Apply Donbot, then check **Settings →
Optional integrations** for the OpenAI email parser. The existing model and
key also power planner suggestions. No second key or mailbox setting is needed.

This applies to the whole instance. Automatic extraction sends flight-like
messages that local parsers miss during incremental sync to OpenAI. Manual
email uploads and **Fill with AI** can also send booking details, including
the sender, subject, body and extracted PDF and calendar text. Full mailbox
rescans skip the fallback. Check older emails in the review list individually.
Mailbox authentication must succeed before the parser can see new messages.
Set `openai_email_fallback` to `false` in the host profile and reapply to keep
planner suggestions while stopping hosted email extraction.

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

The fork’s calendar feature branch publishes `latest` on successful builds.
Skillet uses this tag on Donbot. To refresh a cached copy, run these commands
on Donbot after the build completes. A full apply also installs any new
Skillet settings.

```sh
sudo podman pull ghcr.io/gbagnoli/partiu:latest
sudo systemctl restart partiu.service
```

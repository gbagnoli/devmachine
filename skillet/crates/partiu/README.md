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

Google OIDC reuses the host's Google OAuth client. Register this callback in the
Google application, using the canonical Partiu hostname and UI domain:

```text
https://partiu.<host>.<ui-domain>/api/auth/oidc/callback
```

Complete the native admin setup behind Skillet's identity gate. Users link
their Google accounts from Partiu's account settings and enter their individual
Gmail app passwords in the native mailbox settings.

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

The feature image currently uses the immutable
`ghcr.io/gbagnoli/partiu:sha-10af2aa609d1be17184af22e3c79dfea87c4f979` tag.

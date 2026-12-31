# Partiu on Donbot

Status: shared administrator login passed isolated upgrade and proxy checks.
Hosted flight parsing and the rolling image need production verification. See
[design](../design/partiu.md).

1. **Published.** The feature-branch channel and immutable commit tag were
   published by GitHub Actions run 51187808219. Anonymous registry inspection
   returned matching amd64 manifests for both tags. The published image passed
   native non-root startup, SQLite initialization, subscription creation, GET,
   HEAD, ETag and revocation checks in an isolated container.
2. **Implemented.** Donbot explicitly selects Partiu in its canonical application
   composition, including the private container, storage, boot activation,
   monitoring and daily consistent backups.
3. **Implemented.** Credential delivery generates and retains the application
   signing/encryption key and includes optional integration API keys when
   configured. Native Google OIDC reuses the existing host client; account
   linking and individual mailbox setup remain native operations.
4. **Implemented.** The dual-access canonical UI, versioned public calendar feed,
   Homer Applications registration and domain-independent DNS are wired.
5. Formatting, strict workspace Clippy, workspace all-target tests and Joey
   Fedora repeat apply passed. Caddy adapted the dual-access configuration and
   the real proxy matcher accepted only the precise feed method and raw path,
   stripped supplied browser credentials and denied neighboring requests.
   The full Donbot Caddy configuration adapted using its selected cache image.
   The named disposable Donbot VM passed the standard real-runtime smoke and
   reboot checks. Partiu activated with synthesized credentials, had no host
   port publication, retained its container on repeat apply, and restored a
   deleted subscription from a native backup. The promoted runtime pair also
   passed a real reboot, preserving the subscription, private backend, proxy
   setup and backup timer. Partiu responded to native HTTP after boot.
   Record actual client/provider checks separately.
6. **Installed.** The operator confirmed installation on Donbot. Retain the
   existing account and its data when selecting the shared login.
7. **Validated in isolation.** The published image passed account migration
   and calendar checks. Caddy passed both simulated provider paths. The
   disposable guest accepted both identities, rejected stale cookies and an
   invalid account mapping, and retained its subscription on repeat apply
   and reboot with the promoted build.
   See the [acceptance record](archive/ACCEPTANCE.md).
8. Apply the declared shared-admin policy to Donbot and verify both people's
   browser sessions and hosted calendar refresh.
9. Record the running image digest and revision, then take and verify a fresh
   stopped-service backup before pulling the fork's `latest` image. Require a
   published build containing the approved local-cover feature. Retain the
   previous image and matching pre-migration archive for rollback.
10. Apply the new host runner and encrypted Partiu settings together. Verify
    migrations, existing account access, trips and planner configuration.
    Check email logging, consent-gated review settings, sample limits and
    private storage using [Partiu diagnostics](../skillet/crates/partiu/README.md#diagnosing-forwarded-mail).
    Use synthetic mail and mocked provider responses for extraction checks.
    Keep the operator's confirmed daily Syncthing backup workflow.
11. Confirm Unsplash search, pagination, attribution and local cover persistence
    on a test trip. Keep production user consent and sample approval manual.
    Record any remaining live checks in [acceptance](archive/ACCEPTANCE.md).

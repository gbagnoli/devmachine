# Dreeve

The Donbot profile selects Dreeve. Set up the Garmin and application
entries listed in the [secrets checklist](../../../SECRETS.md). The
application's native admin login is separate from the Google or Tailscale
gate. Either provider defaults to the Garmin entry's Username. Use the
custom login fields for accounts with different provider identities.

Apply Donbot with the existing dual-access Google and Tailscale setup.
The application entry enables the canonical Dreeve entry point and the
private backend for each configured account. Check both providers on the
canonical entry point before setting the primary application entry’s custom field `publish-alias`
to `yes`. Apply Donbot again to publish the short name. See the [design](../../../design/dreeve.md).

## Image updates

The web app and daemon share `ghcr.io/dreeveapp/dreeve:latest`. The Garmin
connector and OAuth2 Proxy use their own upstream `latest` tags. Refresh
the rootful Podman cache on the destination host for a subsequent rollout:

```sh
sudo podman pull ghcr.io/dreeveapp/dreeve:latest
sudo podman pull ghcr.io/dreeveapp/dreeve-garmin-connector:latest
sudo podman pull quay.io/oauth2-proxy/oauth2-proxy:latest
```

Check the OAuth2 Proxy release before applying because that tag can cross a
major version. After pulling, recreate each running instance's web and daemon
containers together. Restart only enrolled connectors. A proxy restart also
affects other Google-protected applications. A repeat apply with identical
Quadlets can reuse the existing containers.

## Garmin enrollment

The UI and its backup timer can start before Garmin enrollment. Set
`since` in the Garmin entry before the first sync. The primary default is
`-30d`. The connector stores its first cutoff in its ledger.

Copy [garmin-login.sh](scripts/garmin-login.sh) to the host and run it
in an interactive terminal after applying the selected dashboard:

```bash
bash garmin-login.sh primary
```

The script prompts for the Garmin email and password, runs the tagged
connector login and accepts its MFA prompts. It derives ownership from the
applied account's token directory. Temporary Podman secrets are removed on
exit. A successful login writes the enrollment receipt. Reapply the host
from the workstation to start background sync.

On re-enrollment, stop the slot's connector before writing tokens and
retain its `garmin-state` ledger. Check the connector's `status` command and
the account's activity import page before considering sync live.
[Garmin connector commands](https://docs.dreeve.app/connectors/garmin-connect/)

## Backups

Each configured dashboard gets a nightly timer that invokes Dreeve's
native `app:backup:create` command. The archive is stored in the slot's
`backups` directory. Tokens and the connector ledger are outside the
native application archive. Verify restores in disposable state using
Dreeve's native restore command before using an archive for recovery.
[Dreeve backup and restore](https://docs.dreeve.app/maintenance/backup-and-restore/)

## Google admin sign-in

Add the URL of each enabled account dashboard with
`/admin/login/oidc/callback` appended to the existing host Google OAuth
client's authorized redirect URIs. Keep the existing proxy callback
registered. Skillet reuses the client ID and secret from the host Google
OAuth entry. Dreeve allows only the Google identity already selected for
that account by the proxy.

Apply Donbot and test **Sign in with single sign-on** on each dashboard.
After successful sign-in, set `oidc-only` to `yes` for that account and
apply again to disable its native password login. Keep the existing hash in
KeePass so clearing that flag can restore password login if needed.
[Dreeve single sign-on](https://docs.dreeve.app/integrations/single-sign-on/)

Garmin Username and Password are optional retained vault fields. Enrollment
prompts for both and records the account email locally. Set the application
entry’s `google-login` when no retained Garmin Username is available. Host
apply warns when enrollment is missing and starts the connector after the
script has completed and the host is reapplied.

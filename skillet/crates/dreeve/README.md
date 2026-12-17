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

## Garmin enrollment

The UI and its backup timer can start before Garmin enrollment. Set
`since` in the Garmin entry before the first sync. The primary default is
`-30d`. The connector stores its first cutoff in its ledger.

On Donbot, enroll interactively with the pinned connector digest
(`GARMIN_IMAGE` in [the crate](src/lib.rs)) and the intended account's
directory under `/var/lib/data/dreeve`. Mount its `garmin-tokens` directory
at `/tokens` with private SELinux relabeling (`:Z`). Set `PUID` and `PGID`
to the profile's data identity, and supply `GARMIN_EMAIL_FILE` and
`GARMIN_PASSWORD_FILE` through temporary Podman file secrets. Run the
connector's `login` command with a TTY. Remove the temporary Podman secrets
after it exits.

After successful login, put the Garmin email without a newline in
`garmin-tokens/skillet-enrolled` as a root-owned regular file with mode
0600, then apply Donbot again. The connector starts from the saved session.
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

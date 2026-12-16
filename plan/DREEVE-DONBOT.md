# Dreeve and Garmin Connect on Donbot

Implement two independent dashboards using the
[Dreeve design](../design/dreeve.md). Each person should reach their own
dashboard from `https://fit.<zone>/` with either Google or Tailscale sign-in.

## 1. Validate the container layout

Donbot now declares the Dreeve service. The crate provides the web, daemon,
post-enrollment Garmin connector and native backup timer for each supplied
slot. The encrypted UI and application credentials, canonical origins and
DNS records are wired for workstation delivery. Complete the disposable VM
and live gates below before calling the rollout complete.

- Select compatible published versions of the Dreeve and Garmin connector
  images for Donbot, then exercise them in a named disposable VM.
- Define six boot-managed Quadlets, one web, daemon and Garmin connector
  per instance. Use separate private application networks and keep the
  web backends reachable through Caddy only. Give the connector outbound
  access and mount only its watch directory, ledger and token state.
- Prepare separate storage under the data mount. Share the build cache,
  database, files, watch folder and backup destination between the web and
  daemon of each instance. Verify shared UID/GID and SELinux access with
  both workers and the connector that writes the watch files.
- Configure file import and verify that synthetic activity files appear
  only in their intended dashboard. Repeat across restart and reboot.
  [Dreeve installation](https://docs.dreeve.app/getting-started/installation/)

## 2. Provision identity routing and encrypted inputs

- Verify provider DNS ownership and collision checks for the derived
  canonical origin, per-account origins and public alias.
- Verify Donbot's Google and Tailscale flows with the vault-backed identities.
  Missing provider overrides use the corresponding Garmin Username.
- Test both identities for both people through the real proxy, with the
  same destination for each person's two logins. Test denial for the other
  person's direct URL, forged headers, unknown identities and direct
  backend access. Verify Google callback and cookie handling after the
  short-name redirect.

## 3. Enroll and verify Garmin

Prepare the required shared vault entry `skillet/dreeve/garmin/primary`.
Add `skillet/dreeve/garmin/secondary` to provision the optional second slot.
Put each Garmin email in Username and its password in Password. The entries
belong to the accounts and are independent of the deployment host.

- Enroll each Garmin account interactively with its own token directory.
  The primary import defaults to 30 days and can be changed before its first
  sync. Verify a new
  activity appears only in its owner's dashboard and that the connector
  resumes sync from its saved session after a restart.
- Converge application backups and verify restore with Dreeve's native
  consumer. Verify connector failure reporting and document how to
  re-enroll without resetting the sync ledger. Keep Garmin session files
  out of ordinary backup archives.
  [Garmin connector](https://docs.dreeve.app/connectors/garmin-connect/) ·
  [Dreeve backup and restore](https://docs.dreeve.app/maintenance/backup-and-restore/)

## 4. Roll out to Donbot

- Complete the workspace checks and record disposable VM evidence before
  deploying to Donbot. Verify per-instance HTTPS and both authentication
  paths before publishing the short alias.
- Check the shared entry point from a tailnet client and a public client.
  Verify both Garmin imports, reboot persistence and backup restore.
  Record physical and provider results in the acceptance log.

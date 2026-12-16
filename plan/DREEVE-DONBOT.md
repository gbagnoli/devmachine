# Dreeve and Garmin Connect on Donbot

Implement two independent dashboards using the
[Dreeve design](../design/dreeve.md). Each person should reach their own
dashboard from `https://fit.<zone>/` with either Google or Tailscale sign-in.

## 1. Validate the container layout

The Dreeve crate now renders the web, daemon and enrolled Garmin units for
each slot. Both published images were inspected for AMD64. Host integration
and the disposable VM acceptance below remain open. Import the crate through
the host's explicit service declaration to enable Dreeve on a host.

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

- Add the typed Donbot declaration and derive the short alias, canonical
  routing origin and per-instance HTTPS destinations. Use environment
  configuration for domains. Confirm ownership and collision checks before
  publishing DNS.
- Reuse Donbot's Google and Tailscale authentication. Configure each
  person's exact identities for both providers and reject missing,
  conflicting or unmapped identities. Strip client-supplied identity headers
  before authorization. Redirect only to the configured destination.
- Enforce the per-person mapping on every destination request, including
  direct links, API calls and assets. Deliver independent app session
  secrets and native admin credentials. Update the shared secret schema
  and generate the checklist when the credential contract is implemented.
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
  Agree on the initial backfill window with each person. Verify a new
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

# Calculon to Donbot migration

**Complete, 2026-12-21.** The operator confirmed shared and personal Syncthing,
media files, Plex and Magiusstaff on Donbot, in addition to the previously
accepted AirTrail, Joplin, Gokapi, Jellyfin, Arr stack and private UIs.
Calculon is closed as a migration workstream. AdventureLog, Wanderer and
OpenClaw were excluded by the agreed scope.

See the [operator closeout](archive/ACCEPTANCE.md#2026-12-21--calculon-migration-closeout)
and [historical checklist](archive/DONBOT-MIGRATION-CLOSED-2026-12-21.md)
for previous implementation and verification details.

## Magiusstaff Syncthing cutover

Complete. The tenant data, Syncthing identity and both legacy DNS records were
migrated. Calculon's tenant Syncthing and File Browser are stopped and masked.
The operator confirmed the tenant works on Donbot. The
[cutover evidence](archive/ACCEPTANCE.md#2026-12-21--magiusstaff-production-cutover)
retains the scope of the direct checks performed.

## Google Photos workflow

**Complete, 2026-12-22.** The operator confirmed successful Google Photos
synchronization on Donbot using the rclone/GPTH Takeout workflow. See the
[acceptance record](archive/ACCEPTANCE.md#2026-12-22--donbot-google-photos-sync).

The [Usenet provider trial](DONBOT-USENET.md) remains independent future work.

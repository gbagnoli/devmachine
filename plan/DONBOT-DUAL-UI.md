# Donbot dual-access acceptance

Donbot dual-access acceptance is closed by operator confirmation.

See the [acceptance record](archive/ACCEPTANCE.md#2026-12-12--operator-acceptance-closeout)
and the [historical checklist](archive/DONBOT-DUAL-UI-CLOSED-2026-12-12.md).

## Arr manager machine access

Deploy the updated Donbot Caddy configuration and Skillet authorization
broker. Grant `tag:arr-manager` tailnet HTTPS connectivity to Donbot, then
verify browser/API access to Sonarr, Radarr, Lidarr, Prowlarr and SABnzbd from
a tagged machine. Verify denial for an unrelated UI, another tag and a request
after tag removal. Check the existing public Google path separately.

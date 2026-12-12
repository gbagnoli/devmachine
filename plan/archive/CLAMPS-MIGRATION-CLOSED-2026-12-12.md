# Clamps deployment and remaining acceptance

Status reconciled 2026-11-15 from operator confirmations and
[dated evidence](ACCEPTANCE.md). Clamps is installed on its replacement
1 TB SSD. Disk selection, USB preparation and reinstall are complete; there is
no further SSD move to plan. The operator chose a fresh installation without
restoring data from the old stock SSD. The old work order is
[archived](CLAMPS-BEFORE-SSD-RECONCILIATION.md).

## Completed

- Fresh physical installation verified the initial Fedora root and completed the
  TPM transition to signed uCore without manual recovery. Base apply succeeded,
  encrypted Btrfs `/data` mounted at `/var/lib/data`, and no failed units remained.
  Full credential/application delivery subsequently succeeded.
- Wired/Wi-Fi configuration, route preference and reboot/Wi-Fi switching have
  earlier physical acceptance. Keep those observations distinct from checks on
  the replacement installation; [networking](../HOST-NETWORKING.md).
- Syncthing is paired on the replacement installation. UniFi was restored from
  Rupik and the operator confirms both APs appear in the replacement UI. Its LAN
  device firewall rules work; [UniFi](../CLAMPS-UNIFI.md).
- Production DDNS moved to Clamps, with explicit record takeover and successful
  strict repeat delivery. Rupik's updater is stopped/masked; keep one writer.
- On 2026-11-02 the operator confirmed cold power-on works on the replacement
  installation, accepting unattended physical startup. Networkless boot and
  individual service/metric recovery remain separate checks.
- The operator finalized password-required sudo. Shared deploy/apply supports
  interactive sudo and a thirty-minute scoped kernel cache; SSH-key unlock and
  the three-hour vault cache remain independent.

- On 2026-11-15 the operator confirmed scheduled HA/UniFi backup export and
  actual Syncthing receipt on other machines. HA has seven daily exported
  archives through November 15. UniFi's shown export is dated November 1;
  replication is accepted, while newer weekly source generation remains a
  separate freshness check. Independent-copy restore remains unverified.
- Ordinary physical reboot into the updated signed image succeeded on November
  15; LAN/Tailscale access and six core services recovered. Normal reboot now
  replaces Clamps' kexec selection in source; deploy and verify its scheduled hook.

## Production acceptance — 2026-11-30

The operator confirmed boot and reboot, restores of Home Assistant and UniFi,
public Home Assistant access through Donbot, DDNS, Datadog, Zigbee2MQTT sensors,
and UPS operation. Routine production acceptance for these areas is complete.

## Remaining follow-ups

- JetKVM is on order. Verify remote console and pre-boot access once it arrives,
  then use a supervised window for the [firmware review](../CLAMPS-FIRMWARE.md)
  and any deliberate negative-path [TPM recovery](../TPM-ENCRYPTED-ROOT.md) or
  [boot fallback](../FAILED-BOOT-RECOVERY.md) rehearsal.
- [Home automation](../HOME-AUTOMATION-INTEGRATIONS.md) still tracks companion
  backup/restore for Mosquitto and Zigbee2MQTT and optional future integrations.
- Deliberate fault-injection and provider rotation checks remain in their
  specialist plans. Routine operation is accepted separately.

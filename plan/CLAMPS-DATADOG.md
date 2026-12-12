# Clamps monitoring

Routine service acceptance was closed by operator confirmation. A December 12
boot exposed two active failures recorded in the [acceptance log](archive/ACCEPTANCE.md#2026-12-12--clamps-follow-up).

- Restore switch collector startup. Both containers fail during OCI creation
  because `/run/secrets/switch_config` is missing. Verify both local scrape
  endpoints and a successful Datadog apply after reboot.
- Restore NUT startup. The CyberPower USB device is visible, but the driver
  cannot change directory to `/run/nut`. Verify effective runtime-directory
  permissions and security policy, then confirm the driver, server, monitor,
  metrics collection and full apply recover.

See the [historical checklist](archive/CLAMPS-DATADOG-CLOSED-2026-12-12.md)
for the previous service acceptance scope.

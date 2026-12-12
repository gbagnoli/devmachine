# Clamps monitoring

Routine service acceptance was closed by operator confirmation. A December 12
boot exposed two active failures recorded in the [acceptance log](archive/ACCEPTANCE.md#2026-12-12--clamps-follow-up).

- Deploy the relative Podman secret target. With Podman 6.2.1 and crun, an
  absolute target failed at container creation. The relative target mounted
  and exposed synthetic bytes at the expected path on the published image.
  Verify both local scrape endpoints and a successful Datadog apply after reboot.
- Deploy NUT runtime-directory preparation. Fedora's packaged tmpfiles rule
  sets `/run/nut` to `root:dialout` at mode `0770`, which excludes the
  `nut` daemon account on Clamps. The Fedora packaged-consumer test passed
  with the generated preparation in place. Verify the driver, server,
  monitor, metrics collection and full apply on Clamps.

See the [historical checklist](archive/CLAMPS-DATADOG-CLOSED-2026-12-12.md)
for the previous service acceptance scope.

# Donbot recovery console on Clamps

Full Clamps apply stages a dedicated `idrac-recovery` account, rootless Quadlet,
systemd activation unit and scoped SELinux module. The service uses
`ghcr.io/gbagnoli/idrac-recovery:latest`. The control and KVM listeners use
`127.0.0.1:18080` and `127.0.0.1:15800`. Console traffic needs separate
Cloudflare Access applications with MFA and token validation at the tunnel
connector. Configure the connector to reach those host loopback addresses.

1. Publish the application image at the configured registry. On Clamps, run
   full apply once to stage the dedicated account and files.
2. Enable lingering for the account so its private rootless Podman store can be
   provisioned. Use the UID returned by `id -u idrac-recovery` in
   `XDG_RUNTIME_DIR=/run/user/<uid>`. Pull the tagged browser image as that
   account and create the `idrac-recovery-scaleway` Podman secret from stdin.
   Keep the account separate from administrator and fleet containers.
3. Create `/etc/skillet/idrac-recovery/web.env` as root with group
   `idrac-recovery` and mode `0640`. Set `RECOVERY_ORIGIN`, `CONSOLE_ORIGIN`,
   `ACCESS_ISSUER`, `ACCESS_AUDIENCE`, `ACCESS_EMAIL`, `SCALEWAY_ZONE`,
   `SCALEWAY_SERVER_ID`, `BMC_IPV4`, and the explicitly tagged
   `CONSOLE_IMAGE`. Provider credentials belong only in the Podman secret.
4. Run full apply again to load the policy, start the service, and enable its
   boot activation. Check both managers:

```bash
sudo systemctl status skillet-idrac-recovery.service
sudo systemctl --user --machine=idrac-recovery@.host status idrac-recovery.service
curl -sS -o /dev/null -w '%{http_code}\n' http://127.0.0.1:18080/
```

For step 2, set `CONSOLE_IMAGE` to a tag such as `docker.io/domistyle/idrac6:latest` and
`SCALEWAY_TOKEN_FILE` to a local file containing the scoped token.

```bash
sudo loginctl enable-linger idrac-recovery
recovery_uid=$(id -u idrac-recovery)
sudo -Hu idrac-recovery env XDG_RUNTIME_DIR="/run/user/$recovery_uid" podman pull "$CONSOLE_IMAGE"
sudo -Hu idrac-recovery env XDG_RUNTIME_DIR="/run/user/$recovery_uid" podman secret create --replace idrac-recovery-scaleway - < "$SCALEWAY_TOKEN_FILE"
```

The service checks `:latest` when its Quadlet starts. After publishing a new
image or changing local settings, restart `skillet-idrac-recovery.service`
when the recovery console is idle.

The unauthenticated loopback request should return `403`. Verify that the
service can connect to its rootless API socket with SELinux enforcing and
that an ordinary container cannot. To disable the service, stop and disable
`skillet-idrac-recovery.service` and move the environment file out of its
configured location before the next apply.

See the [acceptance plan](../../../plan/DONBOT-IDRAC-CONSOLE.md) for the live
browser and reboot checks.

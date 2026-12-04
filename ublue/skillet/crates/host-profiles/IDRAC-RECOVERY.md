# Donbot recovery console on Clamps

Full production apply stages a dedicated `idrac-recovery` account, rootless
controller Quadlet, and scoped SELinux module. The controller image is
`ghcr.io/gbagnoli/idrac-recovery:latest`. The control and KVM listeners bind to
`127.0.0.1:18080` and `127.0.0.1:15800`.

1. Publish the controller image from the application repository.
2. In Cloudflare, create one self-hosted Access application with both public
   hostnames. Allow your email with MFA. Copy its shared audience tag.
3. Populate `skillet/environments/prod/hosts/clamps/idrac-recovery` and extend
   `skillet/cloudflare/token-creator` with the tunnel and Access permissions
   listed in the [vault checklist](../../../../SECRETS.md). Zone-scoped DNS
   Edit is required for the proxied CNAME records. Account DNS Settings Write
   does not grant record editing.
4. Run `skillet secrets check --host clamps`, then `skillet apply clamps`.
   Skillet verifies the Access application, reconciles the dedicated tunnel
   and its DNS, and delivers the recovery configuration and credentials.
   The host loads the policy, seeds the dedicated rootless Podman secret,
   pulls the built-in browser image when missing, and starts the controller
   and host-network cloudflared Quadlets.

Check both managers and the tunnel:

```bash
sudo systemctl status skillet-idrac-recovery.service skillet-idrac-cloudflared.service
sudo systemctl --user --machine=idrac-recovery@.host status idrac-recovery.service
curl -sS -o /dev/null -w '%{http_code}\n' http://127.0.0.1:18080/
curl -fsS http://127.0.0.1:18081/ready
```

The unauthenticated control request should return `403`. The KVM backend is
available only during a console session. After publishing a new controller
image, restart `skillet-idrac-recovery.service` when the recovery console is
idle. Keep the generated tunnel ownership receipt in KeePassXC.

See the [acceptance plan](../../../plan/DONBOT-IDRAC-CONSOLE.md) for the live
browser and reboot checks.

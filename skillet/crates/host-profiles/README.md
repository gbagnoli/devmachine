# Host declarations and module guides

[src/profile.rs](src/profile.rs) owns caller-selected capabilities. Generic and
host-specific binaries use the same declaration. `clamps`, `donbot`, `joey`
and `roberto` are full profiles; `agent` is the credential-free baseline. `/etc/skillet/host`
selects the installed profile independently of a disposable VM's runtime
hostname.

Selected application apply oneshots run in declaration order to avoid concurrent
access to shared rootful Podman state. Ordering edges do not enable peer jobs, so
disabled or credential-skipped units do not block later applications. See the
[host application design](../../../design/host-application.md).

Syncthing/file browsing, Homer, and SMTP are shared fleet policy. Optional capabilities
must be selected explicitly; vault entries do not enable them. Runtime values
stay in the vault or private installation inputs.

| Module | Operating guide |
| --- | --- |
| Snapshots | [btrbk](../btrbk/README.md) |
| Controlled OS activation | [kexec](../kexec/README.md) |
| Private HTTPS / identity | [Caddy](../caddy/README.md) |
| Monitoring | [Datadog](../datadog/README.md) |
| Public-address DNS updates | [DDNS](../ddns/README.md) |
| File browsing | [File Browser Quantum](../filebrowser/README.md) |
| Service dashboard | [Homer](../homer/README.md) |
| Static Ethernet / Wi-Fi | [Networking](../network/README.md) |
| UPS and metrics | [NUT](../nut/README.md) |
| DNS | [Pi-hole](../pihole/README.md) |
| Joplin Server | [Joplin](../joplin/README.md) |
| Jellyfin | [Jellyfin](../jellyfin/README.md) |
| Plex | [Plex](../plex/README.md) |
| File sharing | [Gokapi](../gokapi/README.md) |
| Trip planning and calendar feeds | [Partiu](../partiu/README.md) |
| AirTrail | [AirTrail](../airtrail/README.md) |
| Arr / download clients | [Media](../media/README.md), [SABnzbd](../sabnzbd/README.md) |
| Mail relay | [SMTP](../smtp/README.md) |
| Home automation | [Home Assistant](../homeassistant/README.md) |
| PostgreSQL | [PostgreSQL](../postgres/README.md) |
| Synchronization | [Syncthing](../syncthing/README.md), including Donbot's personal instance |
| Tailnet enrollment / routing | [Tailscale](docs/tailscale.md) |
| Controller | [UniFi](../unifi/README.md) |
| Public image bundles | [Artifact guide](../workstation/docs/image-bundles.md) |
| Vault / remote apply | [Workstation](../workstation/README.md) |
| Root encryption / recovery | [TPM](../workstation/docs/tpm.md) |
| Disposable testing | [VM](../vm/README.md) |
| SSH / Eternal Terminal | [Administrative transport](docs/administrative-transport.md) |
| Sudo / first-login password | [Guest access](../cli-common/README.md) |

Design: [fleet ownership](../../../design/fleet-hosts.md).
Migration trackers: [plans](../../../plan/README.md).

[Donbot recovery console on Clamps](IDRAC-RECOVERY.md)


## Roberto Argon One cooling

Roberto's base apply enables `skillet-argon-fan.timer`. It uses the Argon One
controller on the declared header I²C adapter. On the Pi 4, boot EDK2 in
DeviceTree mode and enable `dtparam=i2c_arm=on` in the SSD EFI partition's
`config.txt`. After reboot, verify `/dev/i2c-1` and the adapter identity.
Check timer and write failures with:

```bash
systemctl status skillet-argon-fan.timer
journalctl -u skillet-argon-fan.service -n 20
```

[Roberto installation and acceptance](../../../plan/ROBERTO.md#argon-one-cooling-and-power).


### Roberto case button and poweroff

Base apply enables `skillet-argon-button.service`. It starts when the
declared GPIO chip and the image shutdown hook are available. Double-tap requests reboot. Hold for about three seconds
and release to request orderly poweroff. The signed image must include
`/usr/lib/systemd/system-shutdown/skillet-argon-one` for the late case
power-cut notification. The case uses UART TX on GPIO14 to detect completion,
so preserve the Pi firmware's UART configuration.

Check the listener with `systemctl status skillet-argon-button.service` and
`journalctl -u skillet-argon-button.service`. On an isolated fixture, use
`argon-power watch --host roberto --observe-only` to check pulse decoding
without requesting reboot or shutdown. Only one process can claim GPIO4.
The case MCU can act on its own physical power button independently of the
software listener.

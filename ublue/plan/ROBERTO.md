# Roberto production installation

Roberto reuses Rupik's Raspberry Pi 4 and its USB 3 SSD enclosure on a separate
network in Italy. The SSD can be wiped during installation. Use wired DHCP and
Tailscale for remote access. The initial local SSH connection over DHCP is used
for provisioning and recovery. No router port forwards are required.

1. Publish the dedicated host profile and the signed ARM64 `ucore-roberto`
   image. The profile and image recipe are implemented locally.
   Use the same applications as Joey, with Pi-hole DNS scoped to the tailnet
   and no static network credentials.
2. Before flashing, identify the whole-disk device and confirm Pi 4 boot
   firmware and EEPROM. The implemented `skillet install prepare-pi roberto`
   command prepares pinned Pi 4 firmware and disk-bound Ignition with Btrfs,
   clock synchronization, Homebrew, dotfiles and signed uCore handoff.
   Use `skillet install flash-roberto` to install both on the confirmed SSD. Follow the
   [Roberto install guide](../butane/ROBERTO-PI4.md).
   Use the [Fedora CoreOS Pi 4 EDK2 instructions](https://raw.githubusercontent.com/coreos/fedora-coreos-docs/main/modules/ROOT/pages/provisioning-raspberry-pi4.adoc).
   Prefer the combined disk with EDK2 on the SSD ESP, using ACPI mode for
   this service workload. Ubuntu USB boot confirms the firmware reaches the
   enclosure, but Fedora still needs the Pi 4 UEFI firmware files.
3. Prepare independent Roberto credentials as required by `skillet secrets
   check --host roberto`. Install on the existing SSD and first boot with
   Ethernet. Verify DHCP, working USB and Btrfs, and unattended passage to
   signed uCore. Apply over the initial LAN address with `--no-deploy`
   to use the booted ARM64 binaries before moving the device to Italy. Verify management and the private UIs through Tailscale after
   reboot. Give Syncthing a fresh identity and add the intended peers.
4. Stage and boot a second signed image on the Pi 4. Verify network, storage,
   Tailscale and service availability after the update.


## Pi 4 memory acceptance

Roberto is the 8 GB model. Linux reported 2,854 MiB total on the initial
signed boot. At the local EDK2 console, open **Device Manager → Raspberry Pi
Configuration → Advanced Configuration** and set **Limit RAM to 3GB** to
**Disabled**. Save with F10, confirm, then reset. After boot, verify with
`free -h` that Linux reports close to 8 GiB total and check that wired SSH
and the SSD data mount still work. Record the observed memory after the change.
[Exact firmware menu steps](https://raw.githubusercontent.com/coreos/fedora-coreos-docs/main/modules/ROOT/pages/provisioning-raspberry-pi4.adoc#edk2-firmware-changing-the-3g-limit).

## Argon One fan control

Rupik's Chef recipe installs the Argon40 vendor script. The tracked fan curve
is off below 55 °C, 10% at 55 °C, 55% at 60 °C and 100% at 65 °C. Use that
curve as the port's baseline. The case controller receives a fan speed byte
at I²C address `0x1a`. The legacy GPIO power-button handler is outside the
fan-control scope.

1. With local console access and a recoverable boot path, verify an EDK2
   DeviceTree boot on the Pi 4 and confirm that the header I²C bus and CPU
   sensor are exposed. Enable the header bus in the platform configuration if
   needed. With ACPI, read-only SSH inspection found a thermal zone and no
   Linux I²C adapters. Check wired DHCP, USB SSD root, Btrfs data and reboot
   before adopting any firmware mode change.
2. Add a Roberto-selected Rust fan service. Use explicit hardware discovery,
   a stable device identity, and scoped access to the I²C bus. Test the curve,
   missing hardware, sensor and write failures, and safe behavior after
   controller or service restart with injected device observations.
3. Verify effective access under the service identity and security policy.
   With the real case attached, confirm observed speed changes at declared
   setpoints and repeat after reboot. Verify the signed-image update path
   with the selected firmware configuration.

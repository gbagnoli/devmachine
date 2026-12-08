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

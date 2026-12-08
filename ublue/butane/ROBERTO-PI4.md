# Roberto on Raspberry Pi 4

Prepare Fedora CoreOS Ignition on a Linux workstation with the Skillet checkout,
Podman and yq. Verify publication of the signed ARM64 `ucore-roberto` image
before overwriting the SSD. Keep a rescue microSD and local console available.

1. Save any Rupik data you want to migrate and verify the copy. Connect the
   existing SSD through the enclosure you will use on the Pi. Use
   `lsblk -o NAME,TYPE,SIZE,MODEL,SERIAL,MOUNTPOINTS` and
   `ls -l /dev/disk/by-id/` to identify the whole disk. The ID must be the one
   Linux on the Pi will see through that USB bridge.
2. Generate private Ignition. Use a fresh password for the `giacomo` account
   and point to your Ed25519 public key. Use `--use-fleet-ssh-keys` if you
   intend to authorize the shared fleet keys. The command appears under
   `skillet install --help`.

   ```bash
   install_dir=$(mktemp -d)
   (umask 077; openssl passwd -6 > "$install_dir/bootstrap.hash")
   skillet install prepare-pi roberto \
     --disk /dev/disk/by-id/REPLACE_WITH_WHOLE_SSD_ID \
     --ssh-public-key "$HOME/.ssh/id_ed25519.pub" \
     --password-hash-file "$install_dir/bootstrap.hash" \
     --output "$install_dir/roberto.ign"
   ```

   From the Skillet workspace, `cargo run --bin skillet -- install prepare-pi
   --help` also works. Keep the bootstrap password for finalization and the files
   private. The prepare command compiles Ignition without accessing the disk.
3. Check the Pi 4 EEPROM and follow Fedora's
   [EDK2 combined-disk instructions for an alternate machine](https://raw.githubusercontent.com/coreos/fedora-coreos-docs/main/modules/ROOT/pages/provisioning-raspberry-pi4.adoc#edk2-combined-disk-mode-alternate-machine-disk-preparation).
   Unmount the selected SSD's partitions, confirm its serial and capacity
   again, then install Fedora CoreOS using the official installer container.
   Replace the disk ID with the one used to prepare Ignition. This overwrites
   the selected disk.

   ```bash
   disk=/dev/disk/by-id/REPLACE_WITH_WHOLE_SSD_ID
   lsblk -o NAME,TYPE,SIZE,MODEL,SERIAL,MOUNTPOINTS -- "$disk"

   sudo podman run --pull=always --privileged --rm \
     -v /dev:/dev -v /run/udev:/run/udev \
     -v "$install_dir/roberto.ign:/config.ign:ro" \
     quay.io/coreos/coreos-installer:release \
     install --architecture aarch64 --stream stable \
     --ignition-file /config.ign "$disk"
   sudo udevadm settle
   lsblk -o PATH,TYPE,LABEL,PARTLABEL,FSTYPE -- "$disk"
   ```

   Extract the Pi 4 EDK2 firmware to that SSD's `EFI-SYSTEM` partition following
   the linked procedure. Unmount the partition, reconnect the SSD to the Pi
   and boot in ACPI mode.
4. Boot with wired DHCP. Verify the SSH host key via the console. After
   bootstrap, check `rpm-ostree status`, `findmnt /var/lib/data`, and the
   results of `skillet-apply.service`, `brew-install.service`, and
   `dotfiles-install.service`.
5. On the workstation, unlock the vault and check Roberto's production
   credentials. Apply using the DHCP address and the booted ARM64 binaries.

   ```bash
   skillet secrets check --host roberto --environment production
   skillet apply roberto --target core@ROBERTO_LAN_IP --no-deploy
   ```

6. Reboot with a console nearby and verify remote access, services and a
   second signed image before relocation. Finalize administrative access
   after provisioning. [Remaining acceptance](../plan/ROBERTO.md) ·
   [Access finalization](../skillet/crates/cli-common/README.md#administrative-access)

# Roberto on Raspberry Pi 4

Prepare Fedora CoreOS Ignition on a Linux workstation with the Skillet checkout,
Podman, yq, curl and unzip. Verify publication of the signed ARM64
`ucore-roberto` image before overwriting the SSD. Keep a rescue microSD and local console available.

1. Save any Rupik data you want to migrate and verify the copy. Connect the
   existing SSD through the enclosure you will use on the Pi. Use
   `lsblk -o NAME,TYPE,SIZE,MODEL,SERIAL,MOUNTPOINTS` and
   `ls -l /dev/disk/by-id/` to identify the whole disk. The ID must be the one
   Linux on the Pi will see through that USB bridge.
2. Prepare a private bundle with Ignition and pinned Pi 4 EDK2 firmware.
   Use a fresh password for `giacomo` and point to your Ed25519 public key. Use `--use-fleet-ssh-keys` if you
   intend to authorize the shared fleet keys. The command appears under
   `skillet install --help`.

   ```bash
   install_dir=$(mktemp -d)
   (umask 077; openssl passwd -6 > "$install_dir/bootstrap.hash")
   skillet install prepare-pi roberto \
     --disk /dev/disk/by-id/REPLACE_WITH_WHOLE_SSD_ID \
     --ssh-public-key "$HOME/.ssh/id_ed25519.pub" \
     --password-hash-file "$install_dir/bootstrap.hash" \
     --output "$install_dir/roberto"
   ```

   From the Skillet workspace, `cargo run --bin skillet -- install prepare-pi
   --help` also works. Keep the bootstrap password for finalization and the files
   private. Preparation validates the downloaded firmware and does not access
   the disk.
3. Check the Pi 4 EEPROM and unmount the SSD's partitions. Run the installer
   as root using the same stable whole-disk ID. Check the displayed model,
   serial and capacity before entering the requested confirmation. **This
   overwrites the selected disk.**

   ```bash
   sudo "$(command -v skillet)" install flash-roberto \
     --bundle "$install_dir/roberto" \
     --disk /dev/disk/by-id/REPLACE_WITH_WHOLE_SSD_ID
   ```

   The installer writes Fedora CoreOS through Podman and places the validated
   EDK2 files in the new EFI partition. Reconnect the SSD and boot the Pi in
   ACPI mode. For an SSD you've already installed manually that only needs the
   EDK2 files, use Fedora's firmware-copy procedure without rerunning the disk
   installer. [Fedora's combined-disk procedure](https://raw.githubusercontent.com/coreos/fedora-coreos-docs/main/modules/ROOT/pages/provisioning-raspberry-pi4.adoc#edk2-combined-disk-mode-alternate-machine-disk-preparation).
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

# Joey on Raspberry Pi 5

Use the Fedora Server rescue microSD and the [Pi 5 installer bundle](joey-fcos/README.md).
Keep the rescue card and the previous disk available. The NVMe install erases
the selected drive. The Pi needs Ethernet with DHCP, DNS and access to a
configured Chrony source over UDP port 123 during bootstrap.

1. Boot the rescue card. Use `lsblk -d -o NAME,SIZE,MODEL,SERIAL` and
   `ls -l /dev/disk/by-id/nvme-*` to record the whole-disk NVMe identifier.
   Match the serial to the intended NVMe. Confirm the bundle has the DTBs for
   the pinned CoreOS kernel and the rescue microSD has its EFI partition
   mounted at `/boot/efi`.
2. On the workstation, from `ublue`, generate a fresh private Ignition file.
   The command uses the fleet public keys and prompts locally for the initial
   password, which is set on both bootstrap accounts.

   ```bash
   install_dir=$(mktemp -d)
   (umask 077; openssl passwd -6 > "$install_dir/bootstrap.hash")
   butane/bin/prepare-joey-pi5 /dev/disk/by-id/nvme-REPLACE_WITH_TARGET "$install_dir/bootstrap.hash" "$install_dir/joey.ign"
   install -m 0755 butane/joey-fcos/install-joey-fcos "$install_dir/install-joey-fcos"
   ```

3. Copy both files to the existing installer bundle directory on the Pi.
   Replace `RESCUE_USER@RESCUE_IP` with the rescue SSH login. The DTBs should
   already be in that directory. The installer reads the rescue EFI boot
   files automatically.

   ```bash
   scp "$install_dir/joey.ign" "$install_dir/install-joey-fcos" RESCUE_USER@RESCUE_IP:~/joey-fcos/
   ```

   On the Pi, use the whole NVMe device you verified in step 1.

   ```bash
   cd ~/joey-fcos
   ./install-joey-fcos /dev/nvme0n1 ./joey.ign
   ```

4. Shut down the rescue system, remove the microSD and boot from NVMe.
   The bootstrap waits for clock synchronization before each registry pull.
   If Chrony has yet to synchronize, bootstrap resolves the Fedora NTP pool
   through system DNS and supplies the returned IPv4 addresses to Chrony.
   Expect CoreOS, an initial uCore deployment that installs the image's
   signature policy, and then signed uCore. Leave it to reboot by itself.
   Check the DHCP leases for the current address. If synchronization fails,
   inspect `chronyc sources -v` and `journalctl -b -u chronyd -u ucore-bootstrap`
   on the Pi. Keep automatic update activation disabled for this rehearsal.
5. Check the booted image and base service on Joey.

   ```bash
   rpm-ostree status
   /usr/bin/skillet --version
   systemctl show skillet-apply.service -p Result
   findmnt /var/lib/data
   ```

   From the workstation, run `skillet secrets check --host joey` and then
   `skillet apply joey --target core@CURRENT_IP --no-deploy` with the vault
   unlocked. Verify the signed image includes the native networking opt-in
   before applying. Reboot with a console available, check the wired static
   address, then verify Wi-Fi separately.

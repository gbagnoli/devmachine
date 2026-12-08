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
   password for `giacomo`.

   ```bash
   install_dir=$(mktemp -d)
   (umask 077; openssl passwd -6 > "$install_dir/bootstrap.hash")
   skillet install prepare-pi joey \
     --disk /dev/disk/by-id/nvme-REPLACE_WITH_TARGET \
     --use-fleet-ssh-keys \
     --password-hash-file "$install_dir/bootstrap.hash" \
     --output "$install_dir/joey.ign"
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
   systemctl show brew-install.service dotfiles-install.service -p Id -p Result
   ```

   From the workstation, run `skillet secrets check --host joey` and then
   `skillet apply joey --target core@CURRENT_IP --no-deploy` with the vault
   unlocked. Verify the signed image includes the native networking opt-in
   before applying. Reboot with a console available, check the wired static
   address, then verify Wi-Fi separately.

## Repair an existing install

Early Pi 5 Ignition omitted the shared Homebrew and dotfiles fragment. Copy
the unit definitions from your workstation checkout to a private directory on
Joey. Replace `JOEY` with its verified SSH target.

```bash
units=$(mktemp -d)
for unit in brew-install.service dotfiles-install.service; do
  UNIT="$unit" yq -r '.systemd.units[] | select(.name == strenv(UNIT)) | .contents' butane/includes/brew.bu > "$units/$unit"
done
ssh JOEY 'install -d -m 0700 ~/.local/state/skillet/joey-user-bootstrap'
scp "$units/"*.service JOEY:~/.local/state/skillet/joey-user-bootstrap/
rm -- "$units/"*.service
rmdir "$units"
```

On Joey, run as `giacomo`. If either unit already exists, use
`systemctl cat UNIT` to inspect it before replacing it.

```bash
sudo install -d -m 0755 -o giacomo -g giacomo /home/linuxbrew
sudo install -d -m 0750 -o giacomo -g giacomo /home/giacomo/.local /home/giacomo/.local/src
sudo install -m 0644 "$HOME/.local/state/skillet/joey-user-bootstrap/"*.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable brew-install.service dotfiles-install.service
sudo systemctl start dotfiles-install.service
```

Starting dotfiles also starts Homebrew first. Check the user environment after
both services finish, then start a new shell to load the dotfiles.

```bash
systemctl show brew-install.service dotfiles-install.service -p Id -p Result
/home/linuxbrew/.linuxbrew/bin/brew --version
git -C ~/.local/src/dotfiles config --get skillet.lastInstalledCommit
```

If either unit fails, inspect `journalctl -b -u brew-install.service -u dotfiles-install.service`.

# Joey on stock MicroOS

Use the openSUSE MicroOS Container Host VM image for rehearsal and the Raspberry
Pi Container Host image for hardware. The Combustion profile runs in the first
boot transaction and prepares Joey's base phase. See the [Joey plan](../plan/JOEY-MIGRATION.md)
and [Combustion config-drive documentation](https://github.com/openSUSE/combustion#config-drive).

## Prepare the Combustion inputs

1. Obtain matching static `skillet` and `skillet-joey` binaries for the **guest**
   architecture. The ARM64 release archive contains both. For an x86_64 VM,
   use the corresponding workspace build.
2. On a filesystem labelled `combustion`, create a directory named
   `combustion` and copy this directory's `script`, `firewalld-ready.conf` and
   two `.service` files into it. Add the binaries as `skillet` and
   `skillet-joey`. After verifying
   their build provenance, run `sha256sum skillet skillet-joey > SHA256SUMS`
   in that directory.
3. Add a dedicated SSH public key as `authorized_keys`. For a disposable VM,
   add a unique hostname on one line in `hostname`. It defaults to `joey`.
   The bootstrap key grants root SSH access. Keep the corresponding private
   key on the workstation.
4. Attach the config drive to the fresh guest and boot with DHCP and access to
   the MicroOS package repositories. For QEMU, an ext4 filesystem image made
   with `mkfs.ext4 -L combustion -d SEED_DIR SEED_IMAGE` can be attached as a
   second read-only drive. `SEED_DIR` is the parent of the `combustion` directory,
   and `SEED_IMAGE` is a new image file sized to contain the inputs. First boot
   under ARM64 software emulation can take more than ten minutes while
   packages are installed and SELinux labels are applied.

## Verify the base phase

After login, check the installed binaries, storage and boot service.

```sh
/usr/bin/skillet --version
/usr/bin/skillet-joey --version
findmnt --mountpoint /var/lib/data --output TARGET,FSTYPE,FSROOT,UUID
systemctl show skillet-apply.service -p Requires -p Result
journalctl -b -u combustion.service -u skillet-apply.service --no-pager
```

The mount should be Btrfs with filesystem root `/data`. The base service should
report success and depend on `skillet-data-prepare.service` and firewalld.
Service credentials are delivered separately through Skillet. Full service
provisioning is tracked in the Joey plan, including the MicroOS package source
for btrbk and Eternal Terminal.

## Prepare and flash Raspberry Pi media with Skillet

From `ublue/skillet`, prepare a new bundle using a published ARM64 release:

```bash
bundle="${XDG_DATA_HOME:-$HOME/.local/share}/skillet/joey-install"
cargo run --release -p skillet -- install prepare-joey --release skillet-v0.4.0 --output "$bundle" --ssh-public-key "$HOME/.ssh/id_ed25519.pub"
```

Preparation downloads the official Raspberry Pi Container Host image, checks
its published SHA-256, and assembles the Combustion files. It writes no block
devices. On a separate mounted USB filesystem labelled `combustion`, copy
the seed using the actual mountpoint:

```bash
target/x86_64-unknown-linux-musl/release/skillet install copy-combustion --bundle "$bundle" --mount /path/to/mounted/usb
```

Select the spare boot disk by its whole-disk `/dev/disk/by-id` entry. Unmount
any of its partitions. Run the flash separately and check the displayed
model, serial, and short name before confirming the erase:

```bash
sudo target/x86_64-unknown-linux-musl/release/skillet install flash-joey --bundle "$bundle" --disk /dev/disk/by-id/REPLACE_WITH_SPARE_DISK
```

The flash takes the disk exclusively and verifies the image checksum again.
The workstation commands need `ssh-keygen`, `tar`, `findmnt`, `lsblk` and
`xz` as applicable. Connect the two prepared media and wired Ethernet to
the Pi and follow the base checks above.

To create the seed filesystem and populate it in one step, use `--disk`
instead of `--mount`. This **erases** the confirmed device. Unmount existing
partitions first. Use a whole-disk path such as `/dev/sda`, or a path under
`/dev/disk/by-label/` or `/dev/disk/by-id/`. A path to an existing partition
formats that partition. Skillet mounts the new ext4 filesystem temporarily
and unmounts it after copying.

```bash
sudo target/x86_64-unknown-linux-musl/release/skillet install copy-combustion --bundle "$bundle" --disk /dev/sda
```

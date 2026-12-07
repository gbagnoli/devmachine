# Joey Pi 5 initial boot bundle

This directory in `devmachine` owns the physical installer and its pinned
CoreOS kernel inputs. [ucore-images](https://github.com/gbagnoli/ucore-images)
owns per-deployment device trees for later uCore boots. See the
[installation guide](../JOEY-PI5.md) for the full rehearsal.

The installer uses Fedora CoreOS `45.20261118.3.1` on aarch64 and expects the
initial kernel to be `7.3.4-300.fc45.aarch64`. It downloads the CoreOS disk
image through `coreos-installer` with signature verification enabled.

## Assemble the bundle

Use `~/joey-fcos` on the rescue system. For an existing installation bundle,
rename the directory once:

```bash
mv -T -- ~/joey-fcos-test ~/joey-fcos
```

Copy the tracked installer and its checksum file from this directory. Keep
both DTBs named in [SHA256SUMS](dtb-7.3.4-300.fc45.aarch64/SHA256SUMS) next
to that file. For a fresh bundle, extract the DTBs from
`lib/modules/7.3.4-300.fc45.aarch64/dtb/broadcom/` in the matching Fedora
ARM64 kernel packages after verifying their RPM signatures.

Generate a fresh private `joey.ign` for the whole-disk NVMe by-id path.
Keep the Ignition, password hash and generated bundle outside Git.

The installer snapshots the Pi boot files from the Fedora Server rescue
microSD at `/boot/efi` before it prompts to erase the NVMe. It checks the
mount and the required files and preserves CoreOS's EFI executables.
If the rescue EFI partition lacks the Pi boot files, pass an explicit third
argument pointing to a trusted archive from a verified Fedora 45 Pi 5 EFI
filesystem. Create it with
`tar -C /path/to/mounted/EFI -cf joey-fedora45-boot.tar .`.

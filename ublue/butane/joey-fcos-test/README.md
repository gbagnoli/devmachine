# Joey Pi 5 initial boot bundle

This directory in `devmachine` owns the physical installer and its pinned
CoreOS kernel inputs. [ucore-images](https://github.com/gbagnoli/ucore-images)
owns per-deployment device trees for later uCore boots. See the
[installation guide](../JOEY-PI5.md) for the full rehearsal.

The installer uses Fedora CoreOS `45.20261118.3.1` on aarch64 and expects the
initial kernel to be `7.3.4-300.fc45.aarch64`. It downloads the CoreOS disk
image through `coreos-installer` with signature verification enabled.

## Assemble the bundle

The original rehearsal inputs live in `~/joey-fcos-test`. If that directory
still exists on the rescue system, copy the version-controlled
`install-joey-fcos` and `dtb-7.3.4-300.fc45.aarch64/SHA256SUMS` from here
into it. Otherwise copy this directory to the rescue system and supply:

- `joey-fedora45-boot.tar` from the EFI filesystem of a verified Fedora 45
  Pi 5 image. Mount that filesystem and run
  `tar -C /path/to/mounted/EFI -cf joey-fedora45-boot.tar .`. The top level
  must contain `config.txt`, `rpi-u-boot.bin` and `bcm2712-rpi-5-b.dtb`.
  The installer keeps the CoreOS EFI executables.
- Both DTBs named in
  [SHA256SUMS](dtb-7.3.4-300.fc45.aarch64/SHA256SUMS). Extract them from
  `lib/modules/7.3.4-300.fc45.aarch64/dtb/broadcom/` in the matching
  Fedora ARM64 kernel packages after verifying the RPM signatures. Place
  them next to `SHA256SUMS`. The installer verifies the recorded hashes.
- A fresh private `joey.ign` for the whole-disk NVMe by-id path, generated
  as described in the installation guide. Keep the Ignition, password hash
  and generated bundle outside Git.

The original Fedora 45 ESP archive used in the rehearsal has SHA-256
`28abdeefa0063744d107792d29d3360a3cf63cd33980820a903d43e10096baea`.
A freshly packed archive can differ because of tar metadata. Keep a copy of
the verified boot assets with the rescue media.

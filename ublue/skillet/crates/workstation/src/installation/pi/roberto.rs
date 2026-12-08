//! Own the combined Fedora `CoreOS` and EDK2 USB SSD installation.
use super::super::{microos::confirm_device, reject_symlinks, run, write_private, Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{
    fs,
    io::Write as _,
    os::unix::fs::{FileTypeExt as _, MetadataExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
    process::Command,
};

const FIRMWARE_URL: &str =
    "https://github.com/pftf/RPi4/releases/download/v1.54-rc/RPi4_UEFI_Firmware_v1.54-rc.zip";
const FIRMWARE_SHA256: &str = "33243ecc0120a071eb57c4242570dbcdb38b020344f96189bd67cdef394e6057";
const INSTALLER_IMAGE: &str = "quay.io/coreos/coreos-installer:release";
const FIRMWARE_FILES: [&str; 4] = ["config.txt", "start4.elf", "fixup4.dat", "RPI_EFI.fd"];

#[derive(Serialize, Deserialize)]
struct Bundle {
    disk: String,
    ignition_sha256: String,
}

pub(super) fn publish(staging: &Path, ignition: &Path, output: &Path, disk: &str) -> Result<()> {
    let firmware = staging.join("firmware.zip");
    let mut download = Command::new("curl");
    download
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--output",
        ])
        .arg(&firmware)
        .arg(FIRMWARE_URL);
    run(download, "Pi 4 firmware download")?;
    verify_firmware(&firmware)?;
    let manifest = Bundle {
        disk: disk.into(),
        ignition_sha256: hash(&fs::read(ignition)?),
    };
    let metadata = staging.join("bundle.json");
    write_private(
        &metadata,
        &serde_json::to_vec(&manifest).map_err(skillet_vm::Error::from)?,
    )?;
    fs::create_dir(output)?;
    fs::set_permissions(output, fs::Permissions::from_mode(0o700))?;
    fs::rename(ignition, output.join("roberto.ign"))?;
    fs::rename(firmware, output.join("firmware.zip"))?;
    fs::rename(metadata, output.join("bundle.json"))?;
    Ok(())
}

pub fn install(bundle: &Path, disk: &str) -> Result<()> {
    skillet_vm::install::validate_physical_disk(disk)?;
    let bundle = fs::canonicalize(bundle)?;
    let (ignition, firmware) = checked_bundle(&bundle, disk)?;
    let staging = tempfile::tempdir()?;
    fs::set_permissions(staging.path(), fs::Permissions::from_mode(0o700))?;
    let config = staging.path().join("roberto.ign");
    write_private(&config, &ignition)?;
    let archive = staging.path().join("firmware.zip");
    write_private(&archive, &firmware)?;
    let firmware_dir = staging.path().join("firmware");
    fs::create_dir(&firmware_dir)?;
    let mut unzip = Command::new("unzip");
    unzip.arg("-q").arg(&archive).arg("-d").arg(&firmware_dir);
    run(unzip, "extract verified Pi 4 firmware")?;
    for file in FIRMWARE_FILES {
        if fs::metadata(firmware_dir.join(file))?.len() == 0 {
            return Err(Error::Invalid(format!(
                "empty bundled firmware file {file}"
            )));
        }
    }
    let mut pull = Command::new("podman");
    pull.args(["pull", INSTALLER_IMAGE]);
    run(pull, "pull CoreOS Installer image")?;

    let by_id = Path::new(disk);
    let (device, exclusive) = confirm_device(by_id, &["disk"])?;
    let device_number = exclusive.metadata()?.rdev();
    let mut installer = Command::new("podman");
    installer
        .args([
            "run",
            "--pull=never",
            "--privileged",
            "--rm",
            "-v",
            "/dev:/dev",
            "-v",
            "/run/udev:/run/udev",
            "-v",
        ])
        .arg(format!("{}:/config.ign:ro", config.display()))
        .args([
            INSTALLER_IMAGE,
            "install",
            "--architecture",
            "aarch64",
            "--stream",
            "stable",
            "--ignition-file",
            "/config.ign",
        ])
        .arg(by_id);
    verify_device(by_id, &device, device_number)?;
    // CoreOS Installer needs its own exclusive open and uses the confirmed stable ID.
    drop(exclusive);
    run(installer, "Fedora CoreOS installation")?;
    let mut settle = Command::new("udevadm");
    settle.arg("settle");
    run(settle, "partition discovery")?;
    verify_device(by_id, &device, device_number)?;

    let esp = find_esp(&device)?;
    install_firmware(&firmware_dir, &esp)?;
    verify_device(by_id, &device, device_number)?;
    Ok(())
}

fn checked_bundle(bundle: &Path, disk: &str) -> Result<(Vec<u8>, Vec<u8>)> {
    let metadata = bundle.join("bundle.json");
    let config = bundle.join("roberto.ign");
    let firmware = bundle.join("firmware.zip");
    for path in [&metadata, &config, &firmware] {
        reject_symlinks(path)?;
        if !fs::metadata(path)?.is_file() {
            return Err(Error::Invalid(
                "expected regular Roberto bundle files".into(),
            ));
        }
    }
    let manifest: Bundle =
        serde_json::from_slice(&fs::read(metadata)?).map_err(skillet_vm::Error::from)?;
    let ignition = fs::read(config)?;
    if manifest.disk != disk || manifest.ignition_sha256 != hash(&ignition) {
        return Err(Error::Invalid(
            "bundle disk or Ignition digest does not match".into(),
        ));
    }
    let config: serde_json::Value =
        serde_json::from_slice(&ignition).map_err(skillet_vm::Error::from)?;
    if config["storage"]["disks"][0]["device"].as_str() != Some(disk) {
        return Err(Error::Invalid("Ignition targets a different disk".into()));
    }
    Ok((ignition, verify_firmware(&firmware)?))
}

fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn verify_firmware(path: &Path) -> Result<Vec<u8>> {
    let bytes = fs::read(path)?;
    if hash(&bytes) != FIRMWARE_SHA256 {
        return Err(Error::Invalid(
            "Pi 4 firmware digest does not match the pinned release".into(),
        ));
    }
    Ok(bytes)
}

fn verify_device(by_id: &Path, device: &Path, device_number: u64) -> Result<()> {
    let metadata = fs::metadata(by_id)?;
    if !metadata.file_type().is_block_device()
        || metadata.rdev() != device_number
        || fs::canonicalize(by_id)? != device
    {
        return Err(Error::Invalid("selected SSD identity changed".into()));
    }
    Ok(())
}

#[derive(Deserialize)]
struct Device {
    path: PathBuf,
    #[serde(rename = "type")]
    kind: String,
    fstype: Option<String>,
    label: Option<String>,
    #[serde(default)]
    children: Vec<Self>,
}

#[derive(Deserialize)]
struct Inventory {
    blockdevices: Vec<Device>,
}

fn find_esp(device: &Path) -> Result<PathBuf> {
    let output = Command::new("lsblk")
        .args(["--json", "--tree", "--output", "PATH,TYPE,FSTYPE,LABEL"])
        .arg(device)
        .output()?;
    if !output.status.success() {
        return Err(Error::Invalid(
            "cannot inspect partitions on the selected SSD".into(),
        ));
    }
    let inventory: Inventory =
        serde_json::from_slice(&output.stdout).map_err(skillet_vm::Error::from)?;
    if let [root] = inventory.blockdevices.as_slice() {
        let mut matching = root.children.iter().filter(|part| {
            root.path == device
                && part.kind == "part"
                && part.fstype.as_deref() == Some("vfat")
                && part.label.as_deref() == Some("EFI-SYSTEM")
        });
        if let (Some(esp), None) = (matching.next(), matching.next()) {
            return Ok(esp.path.clone());
        }
    }
    Err(Error::Invalid(
        "expected one FAT EFI-SYSTEM partition on the confirmed SSD".into(),
    ))
}

fn install_firmware(firmware: &Path, esp: &Path) -> Result<()> {
    let mount = tempfile::tempdir()?;
    let mut mount_command = Command::new("mount");
    mount_command
        .args(["-t", "vfat", "-o", "nosuid,nodev,noexec"])
        .arg(esp)
        .arg(mount.path());
    run(mount_command, "mount installed EFI partition")?;
    let copied = (|| {
        let bootloader = mount.path().join("EFI/BOOT/BOOTAA64.EFI");
        if !bootloader.is_file() {
            return Err(Error::Invalid(
                "installed EFI partition is missing Fedora's ARM64 loader".into(),
            ));
        }
        copy_firmware(firmware, mount.path())
    })();
    let mut unmount = Command::new("umount");
    unmount.arg(mount.path());
    if let Err(error) = run(unmount, "unmount installed EFI partition") {
        let path = mount.keep();
        return Err(Error::Invalid(format!(
            "EFI partition still mounted at {}: {error}",
            path.display()
        )));
    }
    copied
}

fn copy_firmware(source: &Path, destination: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_firmware(&entry.path(), &target)?;
        } else if kind.is_file() {
            let bytes = fs::read(entry.path())?;
            fs::File::create_new(&target)?.write_all(&bytes)?;
            if fs::read(&target)? != bytes {
                return Err(Error::Invalid(format!(
                    "firmware readback failed at {}",
                    target.display()
                )));
            }
        } else {
            return Err(Error::Invalid(
                "unexpected file type in Pi 4 firmware".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "roberto/tests.rs"]
mod tests;

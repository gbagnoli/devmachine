//! Prepare Joey's stock Raspberry Pi image and Combustion inputs.
use super::{resolve_output, run, Error, Result};
use nix::libc::O_EXCL;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Read as _, Seek, Write},
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const IMAGE: &str = "openSUSE-MicroOS.aarch64-ContainerHost-RaspberryPi.raw.xz";
const IMAGE_BASE: &str = "https://download.opensuse.org/ports/aarch64/tumbleweed/appliances";
const ARCHIVE: &str = "skillet-aarch64-unknown-linux-musl.tar.gz";
const INPUTS: [&str; 7] = [
    "script",
    "firewalld-ready.conf",
    "skillet-apply.service",
    "skillet-data-prepare.service",
    "skillet",
    "skillet-joey",
    "authorized_keys",
];

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

pub fn prepare(source: &Path, output: &Path, public_key: &Path, release: &str) -> Result<()> {
    if !release.strip_prefix("skillet-v").is_some_and(|version| {
        let parts: Vec<_> = version.split('.').collect();
        parts.len() == 3 && parts.iter().all(|part| part.parse::<u32>().is_ok())
    }) {
        return Err(invalid(
            "provide an exact Skillet release tag, such as skillet-v0.4.0",
        ));
    }
    let output = resolve_output(output)?;
    let parent = output
        .parent()
        .ok_or_else(|| invalid("output needs a parent"))?;
    fs::create_dir_all(parent)?;
    let staging = tempfile::tempdir_in(parent)?;
    let path = staging.path();
    let seed = path.join("combustion");
    fs::create_dir(&seed)?;
    for name in &INPUTS[..4] {
        fs::copy(source.join(name), seed.join(name))?;
    }
    fs::copy(public_key, seed.join("authorized_keys"))?;
    let mut key = Command::new("ssh-keygen");
    key.args(["-l", "-f"]).arg(seed.join("authorized_keys"));
    run(key, "validate Combustion public key")?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_mins(30))
        .build()
        .map_err(|error| invalid(format!("build download client: {error}")))?;
    let download = |url: &str, file: &Path| -> Result<()> {
        let mut response = client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| invalid(format!("download failed: {error}")))?;
        io::copy(&mut response, &mut File::create_new(file)?)?;
        Ok(())
    };
    download(
        &format!("{IMAGE_BASE}/{IMAGE}.sha256"),
        &path.join("image.sha256"),
    )?;
    download(&format!("{IMAGE_BASE}/{IMAGE}"), &path.join(IMAGE))?;
    checked_image(path)?;
    download(
        &format!("https://github.com/gbagnoli/devmachine/releases/download/{release}/{ARCHIVE}"),
        &path.join(ARCHIVE),
    )?;
    let mut extract = Command::new("tar");
    extract
        .arg("-xzf")
        .arg(path.join(ARCHIVE))
        .arg("-C")
        .arg(&seed)
        .args(["--", "skillet", "skillet-joey"]);
    run(extract, "extract ARM64 Skillet release")?;
    fs::remove_file(path.join(ARCHIVE))?;
    let mut checksums = File::create_new(seed.join("SHA256SUMS"))?;
    for name in ["skillet", "skillet-joey"] {
        let file = seed.join(name);
        let mut binary = File::open(&file)?;
        let mut header = [0; 20];
        binary.read_exact(&mut header)?;
        if header[..6] != *b"\x7fELF\x02\x01" || header[18..20] != [183, 0] {
            return Err(invalid(
                "Skillet release does not contain ARM64 ELF binaries",
            ));
        }
        binary.rewind()?;
        writeln!(checksums, "{}  {name}", sha256(&mut binary)?)?;
        fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
    }
    // Reserve the destination atomically. Rename the private payload inside it.
    fs::DirBuilder::new().mode(0o700).create(&output)?;
    fs::rename(staging.keep(), output.join("media"))?;
    Ok(())
}

fn sha256(file: &mut File) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(file, &mut hash)?;
    Ok(hex::encode(hash.finalize()))
}

fn checked_image(media: &Path) -> Result<File> {
    let checksum = fs::read_to_string(media.join("image.sha256"))?;
    let expected = checksum.split_ascii_whitespace().next().unwrap_or_default();
    let mut image = File::open(media.join(IMAGE))?;
    if !image.metadata()?.is_file() || sha256(&mut image)? != expected.to_ascii_lowercase() {
        return Err(invalid("MicroOS image checksum mismatch"));
    }
    image.rewind()?;
    Ok(image)
}

pub fn copy_combustion(media: &Path, mount: &Path) -> Result<()> {
    let mount = fs::canonicalize(mount)?;
    let output = Command::new("findmnt")
        .args(["-n", "-o", "LABEL", "--mountpoint"])
        .arg(&mount)
        .output()?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != "combustion" {
        return Err(invalid(
            "target must be the mountpoint of a filesystem labelled combustion",
        ));
    }
    copy_seed(media, &mount)
}

fn copy_seed(media: &Path, mount: &Path) -> Result<()> {
    let destination = mount.join("combustion");
    fs::create_dir(&destination)?;
    for name in INPUTS.into_iter().chain(["SHA256SUMS"]) {
        let source = media.join("combustion").join(name);
        let mut input = File::open(&source)?;
        let mut output = File::create_new(destination.join(name))?;
        io::copy(&mut input, &mut output)?;
        fs::set_permissions(destination.join(name), input.metadata()?.permissions())?;
        output.sync_all()?;
    }
    File::open(&destination)?.sync_all()?;
    File::open(mount)?.sync_all()?;
    Ok(())
}

pub fn format_combustion(media: &Path, disk: &Path) -> Result<()> {
    if !matches!(
        disk.parent().and_then(Path::to_str),
        Some("/dev" | "/dev/disk/by-id" | "/dev/disk/by-label")
    ) {
        return Err(invalid(
            "select a device under /dev, /dev/disk/by-id or /dev/disk/by-label",
        ));
    }
    let seed = media.join("combustion");
    for name in INPUTS.into_iter().chain(["SHA256SUMS"]) {
        if !fs::symlink_metadata(seed.join(name))?.is_file() {
            return Err(invalid(format!(
                "Combustion input is not a regular file: {name}"
            )));
        }
    }
    let mut verify = Command::new("sha256sum");
    verify
        .current_dir(&seed)
        .args(["--strict", "--check", "SHA256SUMS"]);
    run(verify, "verify Combustion binary checksums")?;

    let (device, target) = confirm_device(disk, &["disk", "part"])?;
    let mount = tempfile::tempdir()?;
    // mke2fs performs its own in-use check. Release our preflight claim so
    // it can open the same device, and never override its mounted-device guard.
    drop(target);
    let mut format = Command::new("mkfs.ext4");
    format
        .args(["-F", "-L", "combustion"])
        .arg(&device)
        .stdin(Stdio::null());
    run(format, "format Combustion USB")?;
    let mut attach = Command::new("mount");
    attach
        .args(["-t", "ext4", "-o", "nosuid,nodev,noexec"])
        .arg(&device)
        .arg(mount.path());
    run(attach, "mount Combustion USB")?;
    let copied = copy_seed(media, mount.path());
    let mut detach = Command::new("umount");
    detach.arg(mount.path());
    if let Err(error) = run(detach, "unmount Combustion USB") {
        let path = mount.keep();
        return Err(invalid(format!(
            "USB is still mounted at {}: {error}",
            path.display()
        )));
    }
    copied
}

pub fn flash(media: &Path, disk: &Path) -> Result<()> {
    if disk.parent() != Some(Path::new("/dev/disk/by-id")) {
        return Err(invalid(
            "select a whole disk using its /dev/disk/by-id path",
        ));
    }
    let image = checked_image(media)?;
    let (_, target) = confirm_device(disk, &["disk"])?;
    let status = Command::new("xz")
        .args(["-dc"])
        .stdin(Stdio::from(image))
        .stdout(Stdio::from(target.try_clone()?))
        .status()?;
    if !status.success() {
        return Err(invalid("image write failed; the target may be incomplete"));
    }
    target.sync_all()?;
    Ok(())
}

pub(super) fn confirm_device(
    disk: &Path,
    allowed_types: &[&str],
) -> Result<(std::path::PathBuf, File)> {
    if !io::stdin().is_terminal() {
        return Err(invalid("writing a disk requires interactive confirmation"));
    }
    let device = fs::canonicalize(disk)?;
    let metadata = fs::metadata(&device)?;
    if !metadata.file_type().is_block_device() {
        return Err(invalid("selected path is not a block device"));
    }
    let details = Command::new("lsblk")
        .args(["--nodeps", "--noheadings", "--output", "TYPE"])
        .arg(&device)
        .output()?;
    if !details.status.success()
        || !allowed_types.contains(&String::from_utf8_lossy(&details.stdout).trim())
    {
        return Err(invalid(
            "selected device type is not supported for this operation",
        ));
    }
    let mut details = Command::new("lsblk");
    details
        .args(["--output", "NAME,SIZE,MODEL,SERIAL,TYPE,MOUNTPOINTS"])
        .arg(&device);
    if !details.status()?.success() {
        return Err(invalid("could not display the target disk"));
    }
    let name = device
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| invalid("invalid disk name"))?;
    eprint!(
        "This will erase {}. Type {name} to continue: ",
        disk.display()
    );
    io::stderr().flush()?;
    let mut confirmation = String::new();
    io::stdin().read_line(&mut confirmation)?;
    if confirmation.trim() != name {
        return Err(invalid("disk confirmation did not match"));
    }
    if fs::canonicalize(disk)? != device {
        return Err(invalid("the selected disk changed during confirmation"));
    }
    // Linux rejects an exclusive open for a mounted/in-use block device.
    let target = OpenOptions::new()
        .write(true)
        .custom_flags(O_EXCL)
        .open(&device)?;
    let opened = target.metadata()?;
    if !opened.file_type().is_block_device() || opened.rdev() != metadata.rdev() {
        return Err(invalid("the selected disk changed before opening it"));
    }
    Ok((device, target))
}

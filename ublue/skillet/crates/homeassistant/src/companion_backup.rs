//! Capture native service backups and publish only encrypted archives.
use crate::{zigbee, Error};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd as _,
        unix::fs::{MetadataExt as _, OpenOptionsExt as _},
    },
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime},
};
use zeroize::Zeroizing;

const MAX_ARTIFACT_BYTES: usize = 32 * 1024 * 1024;
const MAX_ZIGBEE_ENTRIES: usize = 1024;

pub const SERVICE: &str = "skillet-homeassistant-companion-backup.service";
pub const TIMER: &str = "skillet-homeassistant-companion-backup.timer";
const RESUME: &str = "/run/skillet-homeassistant-companion-backup/resume";

pub fn image_units() -> Vec<skillet_core::vendor_units::Unit> {
    let credential = crate::backup::CREDENTIAL;
    vec![
        skillet_core::vendor_units::Unit {
            name: SERVICE,
            content: format!(
                "[Unit]\nDescription=Back up Mosquitto and Zigbee2MQTT\nRequiresMountsFor=/var/lib/data\nConditionPathExists=/etc/credstore.encrypted/skillet/{credential}.cred\n[Service]\nType=oneshot\nRuntimeDirectory=skillet-homeassistant-companion-backup\nUMask=0077\nLoadCredentialEncrypted={credential}:/etc/credstore.encrypted/skillet/{credential}.cred\nExecStart=/usr/bin/skillet homeassistant companion-backup --scheduled\nExecStopPost=/usr/bin/skillet homeassistant companion-backup-resume\nTimeoutStartSec=180\nTimeoutStopSec=120\n"
            ),
        },
        skillet_core::vendor_units::Unit {
            name: TIMER,
            content: "[Unit]\nDescription=Back up Mosquitto and Zigbee2MQTT daily\n[Timer]\nOnCalendar=*-*-* 04:30:00 Europe/Paris\nPersistent=false\n[Install]\nWantedBy=timers.target\n".into(),
        },
    ]
}

pub fn capture_scheduled(
    files_root: &Path,
    uid: u32,
    gid: u32,
    passphrase: &str,
) -> Result<Option<PathBuf>, Error> {
    if !valid_passphrase(passphrase) {
        return Err(invalid("invalid backup passphrase"));
    }
    let active = Command::new("systemctl")
        .args(["is-active", "--quiet", "zigbee2mqtt.service"])
        .status()?;
    match active.code() {
        Some(0) => {}
        Some(3 | 4) => return Ok(None),
        _ => return Err(invalid("could not inspect Zigbee2MQTT activity")),
    }
    broker_instance()?;
    File::create_new(RESUME)?;
    zigbee_service_command("stop")?;
    let result = capture_inner(files_root, uid, gid, passphrase, false);
    let resumed = resume_scheduled();
    if let Err(error) = &resumed {
        eprintln!("Zigbee2MQTT recovery will retry during unit cleanup: {error}");
    }
    let archive = result?;
    resumed?;
    Ok(Some(archive))
}

pub fn resume_scheduled() -> Result<(), Error> {
    resume_if_armed(Path::new(RESUME), || zigbee_service_command("start"))
}

fn resume_if_armed(marker: &Path, start: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
    if marker.try_exists()? {
        start()?;
        fs::remove_file(marker)?;
    }
    Ok(())
}

fn zigbee_service_command(action: &str) -> Result<(), Error> {
    if !Command::new("systemctl")
        .args([action, "zigbee2mqtt.service"])
        .status()?
        .success()
    {
        return Err(invalid("could not stop or resume Zigbee2MQTT"));
    }
    Ok(())
}

pub fn capture(files_root: &Path, uid: u32, gid: u32, passphrase: &str) -> Result<PathBuf, Error> {
    capture_inner(files_root, uid, gid, passphrase, true)
}

fn capture_inner(
    files_root: &Path,
    uid: u32,
    gid: u32,
    passphrase: &str,
    require_mask: bool,
) -> Result<PathBuf, Error> {
    if !valid_passphrase(passphrase) {
        return Err(invalid("invalid backup passphrase"));
    }
    require_zigbee_offline(require_mask)?;
    let instance = broker_instance()?;
    let database = snapshot_database(
        &Path::new(zigbee::MQTT_DATA).join("mosquitto.db"),
        Duration::from_secs(15),
        || {
            podman(&["kill", "--signal", "USR1", "mosquitto"])?;
            Ok(())
        },
    )?;
    let zigbee = zigbee_files(Path::new(zigbee::ZIGBEE_DATA))?;
    require_zigbee_offline(require_mask)?;
    if broker_instance()? != instance {
        return Err(invalid("Mosquitto changed during capture"));
    }
    let mut artifacts = vec![Artifact {
        name: "mosquitto.db",
        image: &instance.image,
        bytes: &database,
    }];
    artifacts.extend(zigbee.iter().map(|(name, bytes)| Artifact {
        name,
        image: zigbee::ZIGBEE_IMAGE,
        bytes,
    }));
    let destination = open_export_dir(files_root, uid, gid)?;
    let anchored = PathBuf::from(format!("/proc/self/fd/{}", destination.as_raw_fd()));
    let archive = publish(
        &anchored,
        uid,
        gid,
        passphrase,
        SystemTime::now(),
        &artifacts,
    )?;
    let name = archive
        .file_name()
        .ok_or_else(|| invalid("invalid backup archive name"))?;
    Ok(files_root.join("backups/home-automation").join(name))
}

#[must_use]
pub fn valid_passphrase(value: &str) -> bool {
    (24..=256).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
}

fn invalid(message: &'static str) -> Error {
    Error::CompanionBackup(message)
}

#[derive(serde::Deserialize, Eq, PartialEq)]
struct Instance {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "Image")]
    image: String,
}

fn podman(arguments: &[&str]) -> Result<Vec<u8>, Error> {
    let output = Command::new("podman").args(arguments).output()?;
    if !output.status.success() {
        return Err(invalid(
            "Podman could not inspect or signal the companion services",
        ));
    }
    Ok(output.stdout)
}

fn broker_instance() -> Result<Instance, Error> {
    #[derive(serde::Deserialize)]
    struct State {
        #[serde(flatten)]
        instance: Instance,
        #[serde(rename = "State")]
        state: RunState,
    }
    #[derive(serde::Deserialize)]
    struct RunState {
        #[serde(rename = "Running")]
        running: bool,
    }
    let output = podman(&["container", "inspect", "mosquitto"])?;
    let [broker]: [State; 1] = serde_json::from_slice(&output)
        .map_err(|_| invalid("unexpected Mosquitto container state"))?;
    if !broker.state.running {
        return Err(invalid("Mosquitto must be running"));
    }
    Ok(broker.instance)
}

fn require_zigbee_offline(require_mask: bool) -> Result<(), Error> {
    let state = Command::new("systemctl")
        .args([
            "show",
            "zigbee2mqtt.service",
            "-p",
            "LoadState",
            "-p",
            "ActiveState",
            "-p",
            "Job",
        ])
        .output()?;
    if !state.status.success() {
        return Err(invalid("could not inspect Zigbee2MQTT service state"));
    }
    let state = std::str::from_utf8(&state.stdout)
        .map_err(|_| invalid("could not validate Zigbee2MQTT quiescence"))?;
    if (require_mask && !state.lines().any(|line| line == "LoadState=masked"))
        || !state.lines().any(|line| line == "ActiveState=inactive")
        || state
            .lines()
            .any(|line| line.starts_with("Job=") && line != "Job=" && line != "Job=0")
    {
        return Err(invalid(
            "Zigbee2MQTT must be stopped and manual backups require a runtime mask",
        ));
    }
    // A Quadlet normally removes its stopped container. Refuse a container
    // still present under this name, including one started outside systemd.
    let exists = Command::new("podman")
        .args(["container", "exists", "zigbee2mqtt"])
        .status()?;
    if exists.code() != Some(1) {
        return Err(invalid(
            "Zigbee2MQTT container must be absent after a clean stop",
        ));
    }
    Ok(())
}

type ZigbeeFiles = Vec<(String, Zeroizing<Vec<u8>>)>;

fn zigbee_files(root: &Path) -> Result<ZigbeeFiles, Error> {
    use rustix::fs::{openat2, Mode, OFlags, ResolveFlags, CWD};
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let root = File::from(
        openat2(
            CWD,
            root,
            flags | OFlags::DIRECTORY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )
        .map_err(io::Error::from)?,
    );
    let mut pending = vec![PathBuf::new()];
    let mut entries = 0;
    let mut remaining = MAX_ARTIFACT_BYTES;
    let mut backups = Vec::new();
    while let Some(dir) = pending.pop() {
        let directory = File::from(
            openat2(
                &root,
                if dir.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    &dir
                },
                flags | OFlags::DIRECTORY,
                Mode::empty(),
                ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
            )
            .map_err(io::Error::from)?,
        );
        for entry in fs::read_dir(format!("/proc/self/fd/{}", directory.as_raw_fd()))? {
            let entry = entry?;
            let name = entry.file_name();
            let relative = dir.join(&name);
            if dir.as_os_str().is_empty()
                && matches!(name.to_str(), Some("log" | "ota" | "skillet-mqtt.yaml"))
            {
                continue;
            }
            entries += 1;
            if entries > MAX_ZIGBEE_ENTRIES || relative.components().count() > 16 {
                return Err(invalid(
                    "Zigbee2MQTT state exceeds the entry or depth limit",
                ));
            }
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                pending.push(relative);
            } else if file_type.is_file() {
                let file = File::from(
                    openat2(
                        &root,
                        &relative,
                        flags,
                        Mode::empty(),
                        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
                    )
                    .map_err(io::Error::from)?,
                );
                if !file.metadata()?.is_file() {
                    return Err(invalid("Zigbee2MQTT state changed during capture"));
                }
                let mut bytes = Zeroizing::new(Vec::new());
                file.take(remaining as u64 + 1).read_to_end(&mut bytes)?;
                remaining = remaining
                    .checked_sub(bytes.len())
                    .ok_or_else(|| invalid("Zigbee2MQTT state exceeds the size limit"))?;
                let name = relative
                    .to_str()
                    .ok_or_else(|| invalid("invalid Zigbee2MQTT state filename"))?;
                backups.push((format!("zigbee2mqtt/{name}"), bytes));
            } else {
                return Err(invalid(
                    "Zigbee2MQTT state contains a link or nonregular file",
                ));
            }
        }
    }
    for name in [
        "configuration.yaml",
        "database.db",
        "coordinator_backup.json",
    ] {
        if !backups
            .iter()
            .any(|(path, data)| path.strip_prefix("zigbee2mqtt/") == Some(name) && !data.is_empty())
        {
            return Err(invalid(
                "Zigbee2MQTT configuration, database or coordinator backup is missing",
            ));
        }
    }
    backups.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(backups)
}

fn database_identity(metadata: &Metadata) -> (u64, u64) {
    (metadata.dev(), metadata.ino())
}

fn snapshot_database(
    path: &Path,
    timeout: Duration,
    signal: impl FnOnce() -> Result<(), Error>,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    // Keep the old inode pinned so it cannot be recycled by a subsequent save.
    let before = open_database(path)?;
    let before_identity = before
        .as_ref()
        .map(File::metadata)
        .transpose()?
        .as_ref()
        .map(database_identity);
    signal()?;
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(file) = open_database(path)? {
            let metadata = file.metadata()?;
            if Some(database_identity(&metadata)) != before_identity {
                let mut bytes = Zeroizing::new(Vec::new());
                file.take(MAX_ARTIFACT_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)?;
                if bytes.len() > MAX_ARTIFACT_BYTES || !bytes.starts_with(b"\0\xb5\0mosquitto db") {
                    return Err(invalid("invalid or oversized Mosquitto database"));
                }
                return Ok(bytes);
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(invalid(
                "Mosquitto did not publish a fresh persistence database",
            ));
        }
        std::thread::sleep(remaining.min(Duration::from_millis(100)));
    }
}

fn open_database(path: &Path) -> Result<Option<File>, Error> {
    match OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) if file.metadata()?.is_file() => Ok(Some(file)),
        Ok(_) => Err(invalid("Mosquitto persistence is not a regular file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

struct Artifact<'a> {
    name: &'a str,
    image: &'a str,
    bytes: &'a [u8],
}

fn open_export_dir(files_root: &Path, uid: u32, gid: u32) -> Result<File, Error> {
    use rustix::{
        fs::{fchown, mkdirat, openat, openat2, Mode, OFlags, ResolveFlags, CWD},
        io::Errno,
    };
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let mut parent = File::from(
        openat2(
            CWD,
            files_root,
            flags,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )
        .map_err(io::Error::from)?,
    );
    for name in ["backups", "home-automation"] {
        let created = match mkdirat(&parent, name, Mode::from_raw_mode(0o700)) {
            Ok(()) => true,
            Err(Errno::EXIST) => false,
            Err(error) => return Err(io::Error::from(error).into()),
        };
        let directory = File::from(
            openat(&parent, name, flags | OFlags::NOFOLLOW, Mode::empty())
                .map_err(io::Error::from)?,
        );
        if created {
            fchown(
                &directory,
                Some(rustix::fs::Uid::from_raw(uid)),
                Some(rustix::fs::Gid::from_raw(gid)),
            )
            .map_err(io::Error::from)?;
            directory.sync_all()?;
            parent.sync_all()?;
        }
        parent = directory;
    }
    Ok(parent)
}

fn publish(
    destination: &Path,
    uid: u32,
    gid: u32,
    passphrase: &str,
    now: SystemTime,
    artifacts: &[Artifact<'_>],
) -> Result<PathBuf, Error> {
    let timestamp = chrono::DateTime::<chrono::Utc>::from(now);
    let target = destination.join(format!(
        "home-automation-{}-{}.tar.age",
        timestamp.format("%Y%m%dT%H%M%SZ"),
        uuid::Uuid::new_v4().simple(),
    ));
    let mut temporary = tempfile::Builder::new()
        .prefix(".syncthing.home-automation-")
        .suffix(".tmp")
        .tempfile_in(destination)?;
    let encryptor = age::Encryptor::with_user_passphrase(age::secrecy::SecretString::from(
        passphrase.to_owned(),
    ));
    let mut encrypted = encryptor.wrap_output(&mut temporary)?;
    write_archive(&mut encrypted, timestamp.timestamp(), artifacts)?;
    encrypted.finish()?;
    temporary.as_file().sync_all()?;
    nix::unistd::fchown(
        temporary.as_file().as_raw_fd(),
        Some(nix::unistd::Uid::from_raw(uid)),
        Some(nix::unistd::Gid::from_raw(gid)),
    )
    .map_err(io::Error::from)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist_noclobber(&target)
        .map_err(|error| error.error)?;
    File::open(destination)?.sync_all()?;
    Ok(target)
}

fn write_archive(
    output: impl Write,
    timestamp: i64,
    artifacts: &[Artifact<'_>],
) -> Result<(), Error> {
    let members = artifacts
        .iter()
        .map(|item| {
            serde_json::json!({
                "name": item.name,
                "image": item.image,
                "bytes": item.bytes.len(),
                "sha256": hex::encode(Sha256::digest(item.bytes)),
            })
        })
        .collect::<Vec<_>>();
    let manifest = serde_json::to_vec(&serde_json::json!({
        "version": 1, "created_unix": timestamp, "artifacts": members
    }))
    .map_err(|_| invalid("could not encode companion backup manifest"))?;
    let mut archive = tar::Builder::new(output);
    for (name, data) in std::iter::once(("manifest.json", manifest.as_slice())).chain(
        artifacts
            .iter()
            .map(|artifact| (artifact.name, artifact.bytes)),
    ) {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_mode(0o600);
        header.set_size(data.len() as u64);
        archive.append_data(&mut header, name, data)?;
    }
    archive.finish()?;
    Ok(())
}

#[cfg(test)]
#[path = "companion_backup/tests.rs"]
mod tests;

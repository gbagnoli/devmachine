//! Consistent stopped-service archives, with a key-bound native data restore.
use crate::{Config, Error, KEY_RECEIPT};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::Read,
    os::unix::fs::{chown, OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
pub const UNIT: &str = "skillet-partiu-backup.service";
pub const TIMER: &str = "skillet-partiu-backup.timer";
const KEEP: usize = 7;

pub fn lock() -> std::io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open("/run/skillet-partiu.lock")?;
    file.lock()?;
    Ok(file)
}

fn active() -> Result<bool, Error> {
    match Command::new("systemctl")
        .args(["is-active", "--quiet", "partiu.service"])
        .status()?
        .code()
    {
        Some(0) => Ok(true),
        Some(3) => Ok(false),
        _ => Err(Error::Invalid("service state")),
    }
}
fn service(operation: &str) -> Result<(), Error> {
    if Command::new("systemctl")
        .args([operation, "partiu.service"])
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(Error::Invalid("service operation"))
    }
}
fn stamp() -> Result<u128, Error> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Invalid("time"))?
        .as_nanos())
}
fn key_binding(config: Config) -> Result<String, Error> {
    let path = Path::new(config.state_path).join(KEY_RECEIPT);
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(Error::KeyBinding);
    }
    let key = fs::read_to_string(path)?;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::KeyBinding);
    }
    Ok(key)
}
fn manifest(config: Config) -> Result<Value, Error> {
    Ok(json!({"format":1,"kind":"skillet-partiu","key_binding":key_binding(config)?}))
}
fn validate_data(data: &Path) -> Result<(), Error> {
    if !fs::symlink_metadata(data)?.is_dir()
        || !fs::symlink_metadata(data.join("partiu.db"))?.is_file()
    {
        return Err(Error::Invalid("native data"));
    }
    Ok(())
}
fn append_tree(builder: &mut tar::Builder<File>, source: &Path, name: &Path) -> Result<(), Error> {
    if !fs::symlink_metadata(source)?.is_dir() {
        return Err(Error::Invalid("data directory"));
    }
    builder.append_dir(name, source)?;
    for item in fs::read_dir(source)? {
        let item = item?;
        let kind = item.file_type()?;
        let target = name.join(item.file_name());
        if kind.is_dir() {
            append_tree(builder, &item.path(), &target)?;
        } else if kind.is_file() {
            builder.append_file(target, &mut File::open(item.path())?)?;
        } else {
            return Err(Error::Invalid("data entry"));
        }
    }
    Ok(())
}
fn create_stopped(config: Config, uid: u32, gid: u32) -> Result<PathBuf, Error> {
    let data = Path::new(config.state_path).join("data");
    validate_data(&data)?;
    let root = Path::new(config.backup_path);
    let id = stamp()?;
    let pending = root.join(format!(".syncthing.partiu-{id}.tmp"));
    let archive = root.join(format!("partiu-{id}.tar"));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&pending)?;
    let result = (|| {
        chown(&pending, Some(uid), Some(gid))?;
        let mut builder = tar::Builder::new(file);
        let bytes = serde_json::to_vec(&manifest(config)?)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        builder.append_data(&mut header, "manifest.json", bytes.as_slice())?;
        append_tree(&mut builder, &data, Path::new("data"))?;
        builder.into_inner()?.sync_all()?;
        fs::hard_link(&pending, &archive)?;
        File::open(root)?.sync_all()?;
        Ok(archive)
    })();
    let _ = fs::remove_file(pending);
    result
}
fn archive_stamp(path: &Path) -> Option<u128> {
    path.file_name()?
        .to_str()?
        .strip_prefix("partiu-")?
        .strip_suffix(".tar")?
        .parse()
        .ok()
}
fn read_manifest<R: Read>(entry: &mut tar::Entry<'_, R>) -> Result<Value, Error> {
    if entry.path()?.as_ref() != Path::new("manifest.json")
        || !entry.header().entry_type().is_file()
        || entry.size() > 4096
    {
        return Err(Error::Invalid("backup manifest"));
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
fn archive_manifest(path: &Path) -> Result<Value, Error> {
    let mut reader = tar::Archive::new(File::open(path)?);
    let mut entries = reader.entries()?;
    read_manifest(&mut entries.next().ok_or(Error::Invalid("backup manifest"))??)
}
fn prune(config: Config) -> Result<(), Error> {
    let expected = manifest(config)?;
    let mut archives = Vec::new();
    for entry in fs::read_dir(config.backup_path)? {
        let entry = entry?;
        let Some(id) = archive_stamp(&entry.path()) else {
            continue;
        };
        if !entry.file_type()?.is_file() {
            continue;
        }
        if archive_manifest(&entry.path()).is_ok_and(|value| value == expected) {
            archives.push((id, entry.path()));
        }
    }
    archives.sort();
    let remove = archives.len().saturating_sub(KEEP);
    for (_, path) in archives.into_iter().take(remove) {
        fs::remove_file(path)?;
    }
    Ok(())
}
fn extract(config: Config, path: &Path, stage: &Path, uid: u32, gid: u32) -> Result<(), Error> {
    let root = fs::canonicalize(config.backup_path)?;
    if archive_stamp(path).is_none()
        || !fs::symlink_metadata(path)?.is_file()
        || fs::canonicalize(path)?.parent() != Some(root.as_path())
    {
        return Err(Error::Invalid("backup path"));
    }
    let fd = rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NOFOLLOW,
        rustix::fs::Mode::empty(),
    )
    .map_err(std::io::Error::from)?;
    let mut reader = tar::Archive::new(File::from(fd));
    let mut entries = reader.entries()?;
    if read_manifest(&mut entries.next().ok_or(Error::Invalid("backup manifest"))??)?
        != manifest(config)?
    {
        return Err(Error::KeyBinding);
    }
    let mut seen = BTreeSet::new();
    for entry in entries {
        let mut entry = entry?;
        let name = entry.path()?.into_owned();
        let kind = entry.header().entry_type();
        if !seen.insert(name.clone())
            || !name.starts_with("data")
            || name
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            || (!kind.is_dir() && !kind.is_file())
        {
            return Err(Error::Invalid("archive entry"));
        }
        let dest = stage.join(name);
        if kind.is_dir() {
            fs::create_dir(&dest)?;
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o700))?;
        } else {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(&dest)?;
            std::io::copy(&mut entry, &mut file)?;
            file.sync_all()?;
        }
        chown(&dest, Some(uid), Some(gid))?;
    }
    validate_data(&stage.join("data"))?;
    File::open(stage)?.sync_all()?;
    Ok(())
}
fn exchange(a: &Path, b: &Path) -> Result<(), Error> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        a,
        rustix::fs::CWD,
        b,
        rustix::fs::RenameFlags::EXCHANGE,
    )
    .map_err(std::io::Error::from)?;
    Ok(())
}
pub fn create(config: Config, uid: u32, gid: u32) -> Result<PathBuf, Error> {
    config.validate()?;
    let _lock = lock()?;
    let active = active()?;
    if active {
        service("stop")?;
    }
    let result = create_stopped(config, uid, gid).and_then(|path| {
        prune(config)?;
        Ok(path)
    });
    if active {
        service("start")?;
    }
    result
}
pub fn restore(config: Config, archive: &Path, uid: u32, gid: u32) -> Result<PathBuf, Error> {
    config.validate()?;
    let _lock = lock()?;
    let root = Path::new(config.state_path);
    let stage = root.join(format!(".restore-{}", stamp()?));
    fs::create_dir(&stage)?;
    fs::set_permissions(&stage, fs::Permissions::from_mode(0o700))?;
    if let Err(error) = extract(config, archive, &stage, uid, gid) {
        let _ = fs::remove_dir_all(&stage);
        return Err(error);
    }
    let was_active = active()?;
    if was_active {
        service("stop")?;
    }
    let data = root.join("data");
    let staged = stage.join("data");
    let result = create_stopped(config, uid, gid).and_then(|recovery| {
        exchange(&data, &staged)?;
        if let Err(error) = File::open(root).and_then(|directory| directory.sync_all()) {
            exchange(&data, &staged)?;
            return Err(error.into());
        }
        Ok(recovery)
    });
    let recovery = match result {
        Ok(path) => path,
        Err(error) => {
            if was_active {
                service("start")?;
            }
            return Err(error);
        }
    };
    if was_active {
        if let Err(error) = service("start") {
            service("stop")?;
            exchange(&data, &staged)?;
            File::open(root)?.sync_all()?;
            service("start")?;
            return Err(error);
        }
    }
    fs::remove_dir_all(stage)?;
    prune(config)?;
    Ok(recovery)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn backup_roundtrip_preserves_native_bytes_and_refuses_other_key() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let backups = temp.path().join("backups");
        fs::create_dir_all(state.join("data")).unwrap();
        fs::create_dir_all(state.join("data/logs")).unwrap();
        fs::create_dir_all(state.join("data/.partiu.db.parser-samples/42/sample-1")).unwrap();
        fs::create_dir_all(state.join("data/images/trips")).unwrap();
        fs::create_dir(&backups).unwrap();
        fs::write(state.join(KEY_RECEIPT), "a".repeat(64)).unwrap();
        fs::write(state.join("data/partiu.db"), b"fixture database").unwrap();
        fs::write(state.join("data/attachment"), b"fixture attachment").unwrap();
        fs::write(
            state.join("data/logs/email-sync.jsonl"),
            b"{\"event\":\"sync.complete\",\"count\":1}\n",
        )
        .unwrap();
        fs::write(
            state.join("data/.partiu.db.parser-samples/42/sample-1/sanitized.json"),
            b"{\"subject\":\"[redacted]\",\"body\":\"[sanitized]\"}",
        )
        .unwrap();
        fs::write(
            state.join("data/images/trips/fixture-trip.webp"),
            b"fixture webp",
        )
        .unwrap();
        let config = Config {
            state_path: Box::leak(state.to_string_lossy().into_owned().into_boxed_str()),
            backup_path: Box::leak(backups.to_string_lossy().into_owned().into_boxed_str()),
            backup_subvolume: "/var/lib/data/syncthing",
            owner: "data",
            group: "data",
            openai_email_fallback: false,
        };
        let metadata = fs::metadata(temp.path()).unwrap();
        let archive = create_stopped(config, metadata.uid(), metadata.gid()).unwrap();
        assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
        let restored = temp.path().join("restore");
        fs::create_dir(&restored).unwrap();
        extract(config, &archive, &restored, metadata.uid(), metadata.gid()).unwrap();
        assert_eq!(
            fs::read(restored.join("data/partiu.db")).unwrap(),
            b"fixture database"
        );
        assert_eq!(
            fs::read(restored.join("data/attachment")).unwrap(),
            b"fixture attachment"
        );
        assert_eq!(
            fs::read(restored.join("data/logs/email-sync.jsonl")).unwrap(),
            b"{\"event\":\"sync.complete\",\"count\":1}\n"
        );
        assert_eq!(
            fs::read(restored.join("data/.partiu.db.parser-samples/42/sample-1/sanitized.json"))
                .unwrap(),
            b"{\"subject\":\"[redacted]\",\"body\":\"[sanitized]\"}"
        );
        assert_eq!(
            fs::read(restored.join("data/images/trips/fixture-trip.webp")).unwrap(),
            b"fixture webp"
        );
        fs::write(state.join(KEY_RECEIPT), "b".repeat(64)).unwrap();
        let foreign = temp.path().join("foreign");
        fs::create_dir(&foreign).unwrap();
        assert!(matches!(
            extract(config, &archive, &foreign, metadata.uid(), metadata.gid()),
            Err(Error::KeyBinding)
        ));
        assert_eq!(fs::read_dir(foreign).unwrap().count(), 0);
    }
}

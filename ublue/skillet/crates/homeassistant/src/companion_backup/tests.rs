use super::*;
use std::collections::BTreeMap;

#[test]
fn zigbee_tree_requires_coordinator_state_and_excludes_logs_and_mqtt_secret() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::write(root.join("configuration.yaml"), "fixture").unwrap();
    fs::write(root.join("database.db"), "fixture").unwrap();
    assert!(zigbee_files(&root).is_err());
    fs::write(root.join("coordinator_backup.json"), "{}").unwrap();
    fs::write(root.join("skillet-mqtt.yaml"), "password: fixture").unwrap();
    fs::create_dir(root.join("log")).unwrap();
    fs::write(root.join("log/log.txt"), "fixture").unwrap();
    let captured = zigbee_files(&root).unwrap();
    assert_eq!(
        captured
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        [
            "zigbee2mqtt/configuration.yaml",
            "zigbee2mqtt/coordinator_backup.json",
            "zigbee2mqtt/database.db"
        ]
    );
    std::os::unix::fs::symlink("/etc/passwd", root.join("link")).unwrap();
    assert!(zigbee_files(&root).is_err());
}

#[test]
fn only_a_fresh_atomically_replaced_database_is_accepted() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("mosquitto.db");
    fs::write(&db, b"\0\xb5\0mosquitto dbold").unwrap();
    assert!(snapshot_database(&db, Duration::ZERO, || Ok(())).is_err());
    let fresh = b"\0\xb5\0mosquitto dbnew";
    let result = snapshot_database(&db, Duration::ZERO, || {
        let staged = db.with_extension("db.new");
        fs::write(&staged, fresh)?;
        fs::rename(staged, &db)?;
        Ok(())
    })
    .unwrap();
    assert_eq!(result.as_slice(), fresh);
}

#[test]
fn publication_encrypts_only_the_native_artifacts_and_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().canonicalize().unwrap();
    let preserve = target.join("existing.tar.age");
    fs::write(&preserve, b"existing").unwrap();
    let passphrase = "a unique synthetic test passphrase";
    let source = [Artifact {
        name: "mosquitto.db",
        image: "fixture",
        bytes: b"private state",
    }];
    let dir = open_export_dir(
        &target,
        nix::unistd::getuid().as_raw(),
        nix::unistd::getgid().as_raw(),
    )
    .unwrap();
    let anchored = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
    let archive = publish(
        &anchored,
        nix::unistd::getuid().as_raw(),
        nix::unistd::getgid().as_raw(),
        passphrase,
        SystemTime::UNIX_EPOCH,
        &source,
    )
    .unwrap();
    let bytes = fs::read(archive).unwrap();
    assert!(bytes.starts_with(b"age-encryption.org/v1"));
    assert!(!bytes.windows(13).any(|window| window == b"private state"));
    let identity =
        age::scrypt::Identity::new(age::secrecy::SecretString::from(passphrase.to_owned()));
    let archive = age::Decryptor::new(bytes.as_slice())
        .unwrap()
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .unwrap();
    let members = tar::Archive::new(archive)
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(members.len(), 2);
    assert_eq!(members[Path::new("mosquitto.db")], b"private state");
    let manifest: serde_json::Value =
        serde_json::from_slice(&members[Path::new("manifest.json")]).unwrap();
    assert_eq!(
        manifest["artifacts"][0]["sha256"],
        hex::encode(Sha256::digest(b"private state"))
    );
    assert_eq!(fs::read(preserve).unwrap(), b"existing");
}

#[test]
fn destination_refuses_links_and_creates_real_directories() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let backups = root.join("backups");
    fs::create_dir(&backups).unwrap();
    std::os::unix::fs::symlink(&root, backups.join("home-automation")).unwrap();
    let uid = nix::unistd::getuid().as_raw();
    let gid = nix::unistd::getgid().as_raw();
    assert!(open_export_dir(&root, uid, gid).is_err());
    fs::remove_file(backups.join("home-automation")).unwrap();
    assert!(open_export_dir(&root, uid, gid).is_ok());
    assert!(backups.join("home-automation").is_dir());
}

#[test]
fn scheduled_recovery_only_restarts_an_armed_bridge_and_can_retry() {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("resume");
    resume_if_armed(&marker, || panic!("unarmed bridge must stay stopped")).unwrap();

    File::create_new(&marker).unwrap();
    assert!(resume_if_armed(&marker, || Err(invalid("restart failed"))).is_err());
    assert!(marker.exists());
    resume_if_armed(&marker, || Ok(())).unwrap();
    assert!(!marker.exists());
}

#[test]
fn daily_timer_runs_after_the_native_export_and_recovers_after_failure() {
    let units = image_units();
    assert!(units[0]
        .content
        .contains("ExecStopPost=/usr/bin/skillet homeassistant companion-backup-resume"));
    assert!(units[0]
        .content
        .contains("LoadCredentialEncrypted=homeassistant_backup:"));
    assert!(units[1]
        .content
        .contains("OnCalendar=*-*-* 04:30:00 Europe/Paris"));
    assert!(units[1].content.contains("Persistent=false"));
}

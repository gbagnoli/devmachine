use super::*;

#[test]
fn rejects_changed_disk_or_ignition_before_using_firmware() {
    let dir = tempfile::tempdir().unwrap();
    let disk = "/dev/disk/by-id/usb-fixture";
    let ignition = br#"{"storage":{"disks":[{"device":"/dev/disk/by-id/usb-fixture"}]}}"#;
    let metadata = Bundle {
        disk: disk.into(),
        ignition_sha256: hash(ignition),
    };
    fs::write(
        dir.path().join("bundle.json"),
        serde_json::to_vec(&metadata).unwrap(),
    )
    .unwrap();
    fs::write(dir.path().join("roberto.ign"), ignition).unwrap();
    fs::write(dir.path().join("firmware.zip"), b"fixture").unwrap();

    let other = checked_bundle(dir.path(), "/dev/disk/by-id/usb-other").unwrap_err();
    assert!(other.to_string().contains("disk or Ignition digest"));
    let bad_firmware = checked_bundle(dir.path(), disk).unwrap_err();
    assert!(bad_firmware.to_string().contains("firmware digest"));
    fs::write(dir.path().join("roberto.ign"), b"changed").unwrap();
    let changed = checked_bundle(dir.path(), disk).unwrap_err();
    assert!(changed.to_string().contains("disk or Ignition digest"));
}

#[test]
fn firmware_copy_preserves_an_existing_file() {
    let firmware = tempfile::tempdir().unwrap();
    let efi = tempfile::tempdir().unwrap();
    fs::write(firmware.path().join("config.txt"), b"firmware").unwrap();
    let target = efi.path().join("config.txt");
    fs::write(&target, b"existing").unwrap();
    assert!(copy_firmware(firmware.path(), efi.path()).is_err());
    assert_eq!(fs::read(target).unwrap(), b"existing");
}

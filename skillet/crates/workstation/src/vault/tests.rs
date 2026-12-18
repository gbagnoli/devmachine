use super::{
    cache_clear, cache_read, cache_store, database_path_from, lookup, Vault, VaultError,
    CACHE_LIFETIME,
};
use keepass::{Database, DatabaseKey};

#[test]
fn entry_inventory_returns_only_paths_without_password_fields() {
    let mut database = Database::new();
    super::create_entry(
        &mut database,
        "skillet/datadog/api-key",
        "private-do-not-display",
    )
    .unwrap();
    super::create_entry(
        &mut database,
        "personal/account/password",
        "another-private-value",
    )
    .unwrap();
    let vault = Vault {
        path: std::path::PathBuf::new(),
        original: Vec::new(),
        database,
        password: "unlock-value".into(),
        password_cached: false,
    };
    assert_eq!(
        vault.entry_paths(),
        ["personal/account/password", "skillet/datadog/api-key"]
    );
}

#[test]
fn exact_entry_lookup_preserves_whitespace_and_reports_absence() {
    let mut database = Database::new();
    let mut root = database.root_mut();
    let mut skillet = root.add_group();
    skillet.name = "skillet".to_string();
    let mut hosts = skillet.add_group();
    hosts.name = "hosts".to_string();
    let mut clamps = hosts.add_group();
    clamps.name = "clamps".to_string();
    let mut pihole = clamps.add_group();
    pihole.name = "pihole".to_string();
    let mut entry = pihole.add_entry();
    entry.set_unprotected("Title", "web-password");
    entry.set_protected("Password", " value\n");
    assert_eq!(
        lookup(&database, "skillet/hosts/clamps/pihole/web-password")
            .unwrap()
            .as_deref(),
        Some(" value\n")
    );
    assert_eq!(
        lookup(&database, "skillet/hosts/other/pihole/web-password").unwrap(),
        None
    );
}

#[test]
fn xdg_vault_path_uses_data_home_and_absolute_home_fallback() {
    let xdg = std::path::Path::new("/tmp/xdg-data");
    let home = std::path::Path::new("/tmp/user-home");
    assert_eq!(
        database_path_from(Some(xdg), Some(home)).unwrap(),
        xdg.join("skillet/secrets.kdbx")
    );
    assert_eq!(
        database_path_from(Some(std::path::Path::new("relative")), Some(home)).unwrap(),
        home.join(".local/share/skillet/secrets.kdbx")
    );
    assert!(matches!(
        database_path_from(None, None),
        Err(VaultError::Invalid(_))
    ));
}

#[test]
fn kdbx_round_trip_requires_the_correct_password() {
    let mut database = Database::new();
    let mut root = database.root_mut();
    let mut group = root.add_group();
    group.name = "skillet".to_string();
    let mut entry = group.add_entry();
    entry.set_unprotected("Title", "fixture");
    entry.set_protected("Password", "dummy only");
    let mut encrypted = Vec::new();
    database
        .save(
            &mut encrypted,
            DatabaseKey::new().with_password("fixture unlock"),
        )
        .unwrap();
    assert!(Database::open(
        &mut encrypted.as_slice(),
        DatabaseKey::new().with_password("wrong")
    )
    .is_err());
    let opened = Database::open(
        &mut encrypted.as_slice(),
        DatabaseKey::new().with_password("fixture unlock"),
    )
    .unwrap();
    assert_eq!(
        lookup(&opened, "skillet/fixture").unwrap().as_deref(),
        Some("dummy only")
    );
}

#[test]
fn verified_save_updates_symlink_target_and_keeps_recovery_copy() {
    let dir = tempfile::tempdir().unwrap();
    let database_path = dir.path().join("synced.kdbx");
    let link_path = dir.path().join("secrets.kdbx");
    let database = Database::new();
    let password = "fixture unlock";
    let mut original = Vec::new();
    database
        .save(&mut original, DatabaseKey::new().with_password(password))
        .unwrap();
    std::fs::write(&database_path, &original).unwrap();
    std::os::unix::fs::symlink(&database_path, &link_path).unwrap();
    let mut vault = Vault {
        path: std::fs::canonicalize(&link_path).unwrap(),
        original,
        database,
        password: password.to_string(),
        password_cached: false,
    };
    let entry_path = "skillet/hosts/clamps/pihole/web-password";
    vault.insert(entry_path, "generated test value").unwrap();
    vault
        .set_field(entry_path, "luks-uuid", "fixture-volume")
        .unwrap();
    vault
        .set_field(entry_path, "recovery-state", "pending")
        .unwrap();
    vault
        .save_verified(None, entry_path, "generated test value")
        .unwrap();
    assert!(link_path.is_symlink());
    let changed = std::fs::read(&database_path).unwrap();
    let reopened = Database::open(
        &mut changed.as_slice(),
        DatabaseKey::new().with_password(password),
    )
    .unwrap();
    assert_eq!(
        lookup(&reopened, entry_path).unwrap().as_deref(),
        Some("generated test value")
    );
    assert_eq!(
        super::lookup_field(&reopened, entry_path, "luks-uuid")
            .unwrap()
            .as_deref(),
        Some("fixture-volume")
    );
    assert_eq!(
        super::lookup_field(&reopened, entry_path, "recovery-state")
            .unwrap()
            .as_deref(),
        Some("pending")
    );
    assert!(std::fs::read_dir(dir.path()).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".bak")));
}

#[test]
fn verified_save_refuses_a_concurrent_vault_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("secrets.kdbx");
    let database = Database::new();
    let password = "fixture unlock";
    let mut original = Vec::new();
    database
        .save(&mut original, DatabaseKey::new().with_password(password))
        .unwrap();
    std::fs::write(&path, &original).unwrap();
    let mut vault = Vault {
        path: path.clone(),
        original,
        database,
        password: password.to_string(),
        password_cached: false,
    };
    vault.insert("skillet/new-token", "dummy").unwrap();
    std::fs::write(&path, b"external update").unwrap();
    assert!(vault
        .save_verified(None, "skillet/new-token", "dummy")
        .is_err());
}

#[test]
fn session_password_cache_uses_three_hour_expiry_and_can_be_cleared() {
    assert_eq!(CACHE_LIFETIME, std::time::Duration::from_hours(3));
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("secrets.kdbx");
    let cached = cache_store(&database, "dummy vault password").unwrap();
    assert_eq!(
        cache_read(&database).unwrap().as_deref(),
        cached.then_some("dummy vault password")
    );
    cache_clear(&database).unwrap();
    assert_eq!(cache_read(&database).unwrap(), None);
}

#[test]
fn missing_vault_fails_before_password_prompt() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("secrets.kdbx");
    let Err(error) = Vault::open(&path, None) else {
        panic!("missing vault unexpectedly opened");
    };
    assert!(error.to_string().contains("missing or unreadable"));
    assert!(error.to_string().contains("secrets.kdbx"));
}

#[test]
fn exact_field_lookup_supports_standard_protected_and_custom_fields() {
    let mut db = Database::new();
    let mut root = db.root_mut();
    let mut group = root.add_group();
    group.name = "skillet".into();
    let mut entry = group.add_entry();
    entry.set_unprotected("Title", "smtp");
    entry.set_protected("UserName", "fixture-user");
    entry.set_protected("Username", "stale-legacy-user");
    entry.set_protected("Password", "fixture-password");
    entry.set_unprotected("host", "smtp.example.com");
    entry.set_protected("tls", "starttls");
    for (field, expected) in [
        ("UserName", "fixture-user"),
        ("Username", "fixture-user"),
        ("Password", "fixture-password"),
        ("host", "smtp.example.com"),
        ("tls", "starttls"),
    ] {
        assert_eq!(
            super::lookup_field(&db, "skillet/smtp", field)
                .unwrap()
                .as_deref(),
            Some(expected)
        );
    }
    assert!(super::lookup_field(&db, "skillet/smtp", "port")
        .unwrap()
        .is_none());
    assert!(super::lookup_field(&db, "skillet/missing", "Password")
        .unwrap()
        .is_none());
    let mut legacy_root = db.root_mut();
    let mut group = legacy_root.add_group();
    group.name = "legacy".into();
    let mut entry = group.add_entry();
    entry.set_unprotected("Title", "application");
    entry.set_protected("UserName", "");
    entry.set_protected("Username", "legacy-user");
    assert_eq!(
        super::lookup_field(&db, "legacy/application", "Username").unwrap(),
        Some("legacy-user".into())
    );
    let mut root = db.root_mut();
    let mut group = root.add_group();
    group.name = "skillet".into();
    let mut entry = group.add_entry();
    entry.set_unprotected("Title", "smtp");
    assert!(matches!(
        super::lookup_field(&db, "skillet/smtp", "host"),
        Err(VaultError::Invalid(_))
    ));
}

#[test]
fn recovery_store_round_trips_pending_and_verified_metadata_without_rotation() {
    use crate::root_recovery::{Record, RecoveryStore, VaultStore};
    use zeroize::Zeroizing;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("fixture.kdbx");
    let database = Database::new();
    let mut bytes = Vec::new();
    database
        .save(
            &mut bytes,
            DatabaseKey::new().with_password("fixture unlock"),
        )
        .unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut vault = Vault {
        path: path.clone(),
        original: bytes,
        database,
        password: "fixture unlock".into(),
        password_cached: false,
    };
    let mut store = VaultStore {
        vault: &mut vault,
        key_file: None,
    };
    let entry = "skillet/hosts/clamps/storage/root-recovery-key";
    let mut record = Record {
        key: Zeroizing::new("b".repeat(128)),
        volume: "12345678-1234-1234-1234-123456789abc".into(),
        verified: false,
        header: None,
    };
    store.save(entry, &record).unwrap();
    assert!(!store.load(entry).unwrap().unwrap().verified);
    record.verified = true;
    record.header = Some(Zeroizing::new(b"sensitive binary header fixture".to_vec()));
    store.save(entry, &record).unwrap();
    assert_eq!(store.load(entry).unwrap().unwrap().header, record.header);
    // Refresh an existing header: replacing the binary must survive KDBX reopen.
    record.header = Some(Zeroizing::new(b"refreshed binary header fixture".to_vec()));
    store.save(entry, &record).unwrap();
    assert_eq!(store.load(entry).unwrap().unwrap().header, record.header);
    let before = std::fs::read(&path).unwrap();
    store
        .vault
        .set_attachment(
            entry,
            crate::root_recovery::HEADER_ATTACHMENT,
            b"wrong attachment",
        )
        .unwrap();
    assert!(store
        .vault
        .save_verified_attachment(
            None,
            entry,
            &record.key,
            crate::root_recovery::HEADER_ATTACHMENT,
            record.header.as_ref().unwrap()
        )
        .is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let encrypted = std::fs::read(path).unwrap();
    assert!(!encrypted
        .windows(b"sensitive binary header fixture".len())
        .any(|chunk| chunk == b"sensitive binary header fixture"));
    let reopened = Database::open(
        &mut encrypted.as_slice(),
        DatabaseKey::new().with_password("fixture unlock"),
    )
    .unwrap();
    assert_eq!(
        super::lookup_field(&reopened, entry, "Password")
            .unwrap()
            .unwrap(),
        *record.key
    );
    assert_eq!(
        super::lookup_field(&reopened, entry, "recovery-state")
            .unwrap()
            .as_deref(),
        Some("verified")
    );
    assert_eq!(
        super::lookup_field(&reopened, entry, "luks-uuid")
            .unwrap()
            .unwrap(),
        record.volume
    );
}

#[test]
fn attachment_refresh_preserves_other_binaries_across_reopen_and_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("fixture.kdbx");
    let password = "fixture unlock";
    let database = Database::new();
    let mut original = Vec::new();
    database
        .save(&mut original, DatabaseKey::new().with_password(password))
        .unwrap();
    std::fs::write(&path, &original).unwrap();
    let mut vault = Vault {
        path: path.clone(),
        original,
        database,
        password: password.into(),
        password_cached: false,
    };
    let entry = "skillet/hosts/clamps/storage/root-recovery-key";
    let other = "personal/attachment-fixture";
    vault.insert(entry, "fixture recovery key").unwrap();
    vault.insert(other, "unrelated credential").unwrap();
    vault
        .set_attachment(entry, "root-luks.header", b"old header")
        .unwrap();
    vault
        .set_attachment(entry, "notes.txt", b"unrelated notes")
        .unwrap();
    vault
        .set_attachment(other, "other.bin", &[0, 255, 7])
        .unwrap();
    vault
        .save_verified_attachment(
            None,
            entry,
            "fixture recovery key",
            "root-luks.header",
            b"old header",
        )
        .unwrap();

    for header in [b"new header".as_slice(), b"next header", b"next header"] {
        vault
            .set_attachment(entry, "root-luks.header", header)
            .unwrap();
        vault
            .save_verified_attachment(
                None,
                entry,
                "fixture recovery key",
                "root-luks.header",
                header,
            )
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let reopened = Database::open(
            &mut bytes.as_slice(),
            DatabaseKey::new().with_password(password),
        )
        .unwrap();
        assert_eq!(reopened.num_attachments(), 3);
        vault.database = reopened;
        assert_eq!(
            vault
                .get_attachment(entry, "root-luks.header")
                .unwrap()
                .unwrap()
                .as_slice(),
            header
        );
        assert_eq!(
            vault
                .get_attachment(entry, "notes.txt")
                .unwrap()
                .unwrap()
                .as_slice(),
            b"unrelated notes"
        );
        assert_eq!(
            vault
                .get_attachment(other, "other.bin")
                .unwrap()
                .unwrap()
                .as_slice(),
            &[0, 255, 7]
        );
        assert_eq!(
            vault.get(other).unwrap().as_deref(),
            Some("unrelated credential")
        );
    }
}

#[test]
fn attachment_refresh_refuses_to_destroy_historical_binary_references() {
    let mut database = Database::new();
    let entry = "skillet/hosts/clamps/storage/root-recovery-key";
    super::create_entry(&mut database, entry, "fixture recovery key").unwrap();
    let id = super::find_entry(&database, entry).unwrap().unwrap().id();
    database.entry_mut(id).unwrap().add_attachment(
        "root-luks.header",
        keepass::db::Value::protected(b"old header".to_vec()),
    );
    database
        .entry_mut(id)
        .unwrap()
        .edit_tracking(|tracked| tracked.set_unprotected("notes", "retained history"));
    let mut bytes = Vec::new();
    database
        .save(
            &mut bytes,
            DatabaseKey::new().with_password("fixture unlock"),
        )
        .unwrap();
    let database = Database::open(
        &mut bytes.as_slice(),
        DatabaseKey::new().with_password("fixture unlock"),
    )
    .unwrap();
    let mut vault = Vault {
        path: std::path::PathBuf::new(),
        original: bytes,
        database,
        password: "fixture unlock".into(),
        password_cached: false,
    };
    // Identical content is a no-op, even when it is shared with history.
    vault
        .set_attachment(entry, "root-luks.header", b"old header")
        .unwrap();
    let error = vault
        .set_attachment(entry, "root-luks.header", b"new header")
        .unwrap_err();
    assert!(error.to_string().contains("entry history"));
    let current = super::find_entry(&vault.database, entry).unwrap().unwrap();
    assert_eq!(
        current
            .attachment_by_name("root-luks.header")
            .unwrap()
            .data
            .as_slice(),
        b"old header"
    );
    assert_eq!(
        current
            .historical(0)
            .unwrap()
            .attachment_by_name("root-luks.header")
            .unwrap()
            .data
            .as_slice(),
        b"old header"
    );
}

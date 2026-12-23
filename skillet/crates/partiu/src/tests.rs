use super::*;
use skillet_core::{
    system::AccountResource,
    test_utils::{MockFiles, MockSystem},
};

#[test]
fn private_runtime_uses_native_secret_names_and_protects_key_on_reapply() {
    let system = MockSystem::new();
    system.ensure_group("data", Some(3001)).unwrap();
    system.ensure_user("data", Some(2001), Some(3001)).unwrap();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    files.record_btrfs_subvolume(Path::new("/var/lib/data/syncthing"));
    let config = Config {
        state_path: "/var/lib/data/partiu",
        backup_path: "/var/lib/data/syncthing/data/backups/partiu",
        backup_subvolume: "/var/lib/data/syncthing",
        owner: "data",
        group: "data",
    };
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: Some("fixture-carto-private".into()),
        aviationstack_api_key: None,
        ai_suggestions: None,
        oidc: None,
    };
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    let unit = files.files.lock().unwrap()["/etc/containers/systemd/partiu.container"].clone();
    let unit = String::from_utf8_lossy(&unit);
    for expected in [
        IMAGE,
        "Network=fixture-partiu.network",
        "User=2001:3001",
        "target=SECRET_KEY",
        "target=CARTO_API_KEY",
        "Environment=SECURE_COOKIES=true",
        "Requires=skillet-partiu-proxy.service",
    ] {
        assert!(unit.contains(expected), "{expected}");
    }
    assert!(!unit.contains("fixture-carto-private"));
    assert!(!unit.contains(&settings.secret_key));
    assert!(!unit.contains("PublishPort="));
    settings.carto_api_key = None;
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert!(!String::from_utf8_lossy(
        &files.files.lock().unwrap()["/etc/containers/systemd/partiu.container"]
    )
    .contains("CARTO_API_KEY"));
    settings.secret_key = "cd".repeat(32);
    assert!(matches!(
        apply(&system, &files, config, "fixture-partiu", &settings),
        Err(Error::KeyBinding)
    ));
}

#[test]
fn ai_keys_require_explicit_supported_provider() {
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: None,
        aviationstack_api_key: None,
        ai_suggestions: Some(AiSuggestions {
            provider: "openai".into(),
            model: None,
            base_url: None,
            api_key: Some("fixture".into()),
        }),
        oidc: None,
    };
    assert!(settings.validate().is_err());
    settings.ai_suggestions.as_mut().unwrap().model = Some("gpt-model".into());
    assert!(settings.validate().is_ok());
}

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
        openai_email_fallback: false,
    };
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: Some("fixture-carto-private".into()),
        aviationstack_api_key: None,
        unsplash_access_key: None,
        ai_suggestions: None,
        oidc: None,
        shared_admin: None,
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
        "Environment=IMAGE_SEARCH_PROVIDER=commons",
        "Environment=EMAIL_LOG_LEVEL=DEBUG",
        "Environment=EMAIL_LOG_MAX_BYTES=10485760",
        "Environment=EMAIL_LOG_BACKUP_COUNT=5",
        "Environment=EMAIL_LOG_INCLUDE_SUBJECT=false",
        "Environment=PARSER_SAMPLES_ENABLED=true",
        "Environment=PARSER_SAMPLES_RETENTION_DAYS=90",
        "Environment=PARSER_SAMPLES_MAX_PER_USER=500",
        "Environment=PARSER_SAMPLES_MAX_STORAGE_MB=250",
        "Environment=AI_EMAIL_MODE=disabled",
        "Environment=SECURE_COOKIES=true",
        "Requires=skillet-partiu-proxy.service",
    ] {
        assert!(unit.contains(expected), "{expected}");
    }
    assert!(!unit.contains("fixture-carto-private"));
    assert!(!unit.contains(&settings.secret_key));
    assert!(!unit.contains("PublishPort="));
    settings.unsplash_access_key = Some("fixture-unsplash-private".into());
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    let updated = files.files.lock().unwrap();
    let unit = String::from_utf8_lossy(&updated["/etc/containers/systemd/partiu.container"]);
    assert!(unit.contains("Environment=IMAGE_SEARCH_PROVIDER=unsplash"));
    assert!(unit.contains("target=UNSPLASH_ACCESS_KEY"));
    assert!(!unit.contains("fixture-unsplash-private"));
    assert!(!updated
        .values()
        .any(|bytes| String::from_utf8_lossy(bytes).contains("fixture-unsplash-private")));
    let unsplash_secret = system
        .podman_secret_id("partiu_unsplash_access_key")
        .unwrap();
    drop(updated);
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert_eq!(
        system
            .podman_secret_id("partiu_unsplash_access_key")
            .unwrap(),
        unsplash_secret
    );
    settings.unsplash_access_key = None;
    settings.carto_api_key = None;
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert!(!String::from_utf8_lossy(
        &files.files.lock().unwrap()["/etc/containers/systemd/partiu.container"]
    )
    .contains("CARTO_API_KEY"));
    assert!(system
        .podman_secret_id("partiu_unsplash_access_key")
        .is_err());
    assert!(String::from_utf8_lossy(
        &files.files.lock().unwrap()["/etc/containers/systemd/partiu.container"]
    )
    .contains("Environment=IMAGE_SEARCH_PROVIDER=commons"));
    settings.secret_key = "cd".repeat(32);
    assert!(matches!(
        apply(&system, &files, config, "fixture-partiu", &settings),
        Err(Error::KeyBinding)
    ));
}

#[test]
fn openai_email_fallback_is_host_opt_in_and_reuses_the_existing_key() {
    fn rendered(
        openai_email_fallback: bool,
        provider: &str,
        base_url: Option<&str>,
    ) -> (String, Vec<u8>) {
        let (system, files, mut config) = fixture();
        config.openai_email_fallback = openai_email_fallback;
        let settings = Settings {
            secret_key: "ab".repeat(32),
            carto_api_key: None,
            aviationstack_api_key: None,
            unsplash_access_key: None,
            ai_suggestions: Some(AiSuggestions {
                provider: provider.into(),
                model: Some("fixture-model".into()),
                base_url: base_url.map(str::to_owned),
                api_key: Some("ab".repeat(32)),
            }),
            oidc: None,
            shared_admin: None,
        };
        apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
        let stored = files.files.lock().unwrap();
        let unit = String::from_utf8_lossy(&stored["/etc/containers/systemd/partiu.container"])
            .into_owned();
        let all_files = stored
            .values()
            .flat_map(|bytes| bytes.iter().copied())
            .collect();
        (unit, all_files)
    }

    let (enabled, files) = rendered(true, "openai", None);
    assert!(enabled.contains("Environment=AI_EMAIL_MODE=review"));
    assert!(enabled.contains("Environment=AI_EMAIL_PROVIDER=openai"));
    assert!(enabled.contains("Environment=AI_EMAIL_MODEL=fixture-model"));
    assert!(enabled.contains("Environment=AI_EMAIL_USE_SUGGESTIONS_CREDENTIALS=true"));
    assert!(enabled.contains("Environment=AI_EMAIL_DAILY_LIMIT=20"));
    assert!(enabled.contains("Environment=AI_EMAIL_MAX_OUTPUT_TOKENS=4096"));
    assert!(enabled.contains("Environment=AI_EMAIL_TIMEOUT=90"));
    assert!(!enabled.contains("AI_EMAIL_CONSENT"));
    assert!(enabled.contains("AI_SUGGESTIONS_API_KEY"));
    assert!(!String::from_utf8_lossy(&files)
        .contains("abababababababababababababababababababababababababababababababab"));

    for (enabled, provider, url) in [
        (false, "openai", None),
        (
            true,
            "openai-compatible",
            Some("https://example.invalid/v1"),
        ),
        (true, "ollama", Some("https://ollama.example.invalid/v1")),
        (true, "anthropic", None),
        (true, "openai", Some("https://example.invalid/v1")),
    ] {
        let (unit, files) = rendered(enabled, provider, url);
        assert!(unit.contains("Environment=AI_EMAIL_MODE=disabled"));
        assert!(!unit.contains("Environment=AI_EMAIL_PROVIDER=openai"));
        assert!(!String::from_utf8_lossy(&files)
            .contains("abababababababababababababababababababababababababababababababab"));
    }

    for url in ["https://api.openai.com/v1", "https://api.openai.com/v1/"] {
        let (unit, _) = rendered(true, "openai", Some(url));
        assert!(unit.contains("Environment=AI_EMAIL_PROVIDER=openai"));
        assert!(unit.contains("Environment=AI_EMAIL_BASE_URL=https://api.openai.com/v1"));
    }
}

#[test]
fn ai_keys_require_explicit_supported_provider() {
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: None,
        aviationstack_api_key: None,
        unsplash_access_key: None,
        ai_suggestions: Some(AiSuggestions {
            provider: "openai".into(),
            model: None,
            base_url: None,
            api_key: Some("fixture".into()),
        }),
        oidc: None,
        shared_admin: None,
    };
    assert!(settings.validate().is_err());
    settings.ai_suggestions.as_mut().unwrap().model = Some("gpt-model".into());
    assert!(settings.validate().is_ok());
    settings.unsplash_access_key = Some("invalid access key".into());
    assert!(settings.validate().is_err());
}

fn fixture() -> (MockSystem, MockFiles, Config) {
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
        openai_email_fallback: false,
    };
    (system, files, config)
}

#[test]
fn shared_admin_is_secret_mapped_changed_repeatable_and_removed() {
    use sha2::{Digest as _, Sha256};

    let (system, files, config) = fixture();
    let first = SharedAdmin {
        user_id: 17,
        logins: vec!["one@example.invalid".into(), "two@example.invalid".into()],
    };
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: None,
        aviationstack_api_key: None,
        unsplash_access_key: None,
        ai_suggestions: None,
        oidc: None,
        shared_admin: Some(first.clone()),
    };
    let proxy_json = serde_json::to_string(&first).unwrap();
    assert_eq!(
        proxy_json,
        r#"{"user_id":17,"logins":["one@example.invalid","two@example.invalid"]}"#
    );
    let digest = format!("{:x}", Sha256::digest(proxy_json.as_bytes()));

    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert_eq!(
        system.podman_secret_id("partiu_proxy_admin").unwrap(),
        digest
    );
    let unit_path = "/etc/containers/systemd/partiu.container";
    let unit = String::from_utf8_lossy(&files.files.lock().unwrap()[unit_path]).into_owned();
    assert!(unit.contains("target=PARTIU_PROXY_ADMIN"));
    assert!(!unit.contains("one@example.invalid"));
    assert!(!unit.contains("two@example.invalid"));
    assert!(!unit.contains(&proxy_json));

    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert_eq!(
        system.podman_secret_id("partiu_proxy_admin").unwrap(),
        digest
    );
    assert_eq!(
        String::from_utf8_lossy(&files.files.lock().unwrap()[unit_path]),
        unit
    );

    settings.shared_admin.as_mut().unwrap().user_id = 18;
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    let changed_json = serde_json::to_string(settings.shared_admin.as_ref().unwrap()).unwrap();
    assert_ne!(
        system.podman_secret_id("partiu_proxy_admin").unwrap(),
        digest
    );
    assert_eq!(
        system.podman_secret_id("partiu_proxy_admin").unwrap(),
        format!("{:x}", Sha256::digest(changed_json.as_bytes()))
    );

    settings.shared_admin = None;
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
    assert!(
        !String::from_utf8_lossy(&files.files.lock().unwrap()[unit_path])
            .contains("PARTIU_PROXY_ADMIN")
    );
    assert!(system.podman_secret_id("partiu_proxy_admin").is_err());
    apply(&system, &files, config, "fixture-partiu", &settings).unwrap();
}

#[test]
fn shared_admin_rejects_native_oidc_and_retained_old_settings_decode() {
    let mut settings = Settings {
        secret_key: "ab".repeat(32),
        carto_api_key: None,
        aviationstack_api_key: None,
        unsplash_access_key: None,
        ai_suggestions: None,
        oidc: Some(OidcSettings {
            client_id: "client".into(),
            client_secret: "secret".into(),
            redirect_uri: "https://partiu.example.invalid/api/auth/oidc/callback".into(),
        }),
        shared_admin: Some(SharedAdmin {
            user_id: 1,
            logins: vec!["one@example.invalid".into(), "two@example.invalid".into()],
        }),
    };
    assert!(settings.validate().is_err());
    settings.oidc = None;
    assert!(settings.validate().is_ok());

    let old_payload = format!(
        r#"{{"secret_key":"{}","carto_api_key":null,"aviationstack_api_key":null,"ai_suggestions":null,"oidc":null}}"#,
        "ab".repeat(32)
    );
    let retained: Settings = serde_json::from_str(&old_payload).unwrap();
    assert!(retained.shared_admin.is_none());
    assert!(retained.unsplash_access_key.is_none());
    assert!(retained.validate().is_ok());
    assert!(!serde_json::to_string(&retained)
        .unwrap()
        .contains("unsplash_access_key"));
}

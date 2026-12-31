use super::*;
use skillet_core::test_utils::{MockFiles, MockSystem};

#[test]
fn application_and_connector_share_only_the_intended_instance_storage() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    for slot in [Slot::Primary, Slot::Secondary] {
        let instance = Instance {
            slot,
            origin: "https://fit.example.invalid",
            uid: 1234,
            gid: 1234,
            admin_username: "admin",
        };
        let name = slot.container_name();
        let account = GarminAccount {
            email: "fixture@example.invalid",
            password: "fixture-password",
        };
        apply(
            &system,
            &files,
            &instance,
            &format!("fixture-{name}"),
            &Credentials {
                app_secret: &"a".repeat(32),
                admin_password_hash: &format!("$2y$12${}", "A".repeat(53)),
                google_oidc: None,
            },
            Some(&account),
        )
        .unwrap();
        apply_enrolled_garmin(
            &system,
            &files,
            &instance,
            &format!("fixture-{name}-egress"),
            "-30d",
            Some(&account),
        )
        .unwrap();
        let data = files.files.lock().unwrap();
        let read = |suffix: &str| {
            let path = format!("/etc/containers/systemd/{name}{suffix}.container");
            std::str::from_utf8(&data[&path]).unwrap()
        };
        let app = read("");
        let daemon = read("-daemon");
        let garmin = read("-garmin");
        let root = instance.root();
        for service in [app, daemon] {
            assert!(service.contains(&format!(
                "Volume={root}/database:/var/www/storage/database:z"
            )));
            assert!(service.contains(&format!("Volume={root}/watch:/var/www/watch:z")));
            assert!(!service.contains("PublishPort="));
            assert!(!service.contains("GARMIN_"));
        }
        assert!(app.contains(&format!("ContainerName={name}\n")));
        assert!(daemon.contains(&format!("ContainerName={name}-daemon\n")));
        assert!(garmin.contains(&format!("ContainerName={name}-garmin\n")));
        assert!(app
            .lines()
            .any(|line| line == "Image=ghcr.io/dreeveapp/dreeve:latest"));
        assert!(daemon
            .lines()
            .any(|line| line == "Image=ghcr.io/dreeveapp/dreeve:latest"));
        assert!(garmin
            .lines()
            .any(|line| line == "Image=ghcr.io/dreeveapp/dreeve-garmin-connector:latest"));
        for unit in [app, daemon, garmin] {
            assert!(!unit.contains("AutoUpdate=registry"));
            assert!(!unit.contains("Pull=always"));
        }
        assert!(daemon.contains("Exec=bin/console app:daemon:run"));
        assert!(garmin.contains(&format!("Volume={root}/watch:/watch:z")));
        assert!(garmin.contains(&format!("Volume={root}/garmin-tokens:/tokens:Z")));
        assert!(garmin.contains("GARMIN_EMAIL_FILE=/run/secrets/garmin-email"));
        assert!(!garmin.contains("GARMIN_PASSWORD"));
        assert!(!garmin.contains("fixture@example.invalid"));
        assert!(!garmin.contains("/var/www/storage/database"));
    }
}

#[test]
fn absent_primary_fails_and_absent_secondary_creates_no_units() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    let credentials = Credentials {
        app_secret: &"a".repeat(32),
        admin_password_hash: &format!("$2y$12${}", "A".repeat(53)),
        google_oidc: None,
    };
    let mut instance = Instance {
        slot: Slot::Primary,
        origin: "https://fit.example.invalid",
        uid: 1234,
        gid: 1234,
        admin_username: "admin",
    };
    let web = apply(&system, &files, &instance, "fixture", &credentials, None);
    let garmin = apply_enrolled_garmin(&system, &files, &instance, "fixture", "-30d", None);
    for result in [web, garmin] {
        assert!(matches!(
            result,
            Err(Error::MissingGarminAccount("skillet/dreeve/garmin/primary"))
        ));
    }
    instance.slot = Slot::Secondary;
    apply(&system, &files, &instance, "fixture", &credentials, None).unwrap();
    apply_enrolled_garmin(&system, &files, &instance, "fixture", "-30d", None).unwrap();
    assert!(files.files.lock().unwrap().is_empty());
}

#[test]
fn google_oidc_can_disable_password_without_rendering_client_secret() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    let instance = Instance {
        slot: Slot::Primary,
        origin: "https://fit.example.invalid",
        uid: 1234,
        gid: 1234,
        admin_username: "admin",
    };
    let oidc = GoogleOidc {
        client_id: "fixture.apps.googleusercontent.com".into(),
        client_secret: "test-client-secret".into(),
        allowed_email: "owner@example.invalid".into(),
    };
    let mut credentials = Credentials {
        app_secret: &"a".repeat(32),
        admin_password_hash: "",
        google_oidc: None,
    };
    assert!(apply_web(&system, &files, &instance, "fixture", &credentials).is_err());
    credentials.google_oidc = Some(&oidc);
    apply_web(&system, &files, &instance, "fixture", &credentials).unwrap();
    let generated = files.files.lock().unwrap();
    let web = std::str::from_utf8(&generated["/etc/containers/systemd/dreeve-primary.container"])
        .unwrap();
    assert!(web.contains("Environment=ADMIN_PASSWORD_HASH=\n"));
    assert!(web.contains("Environment=OIDC_ALLOWED_USERS=owner@example.invalid"));
    assert!(web.contains("type=env,target=OIDC_CLIENT_SECRET"));
    assert!(!web.contains("test-client-secret"));
}

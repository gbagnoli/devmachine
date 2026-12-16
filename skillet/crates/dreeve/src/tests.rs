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
        apply(
            &system,
            &files,
            &instance,
            &format!("fixture-{name}"),
            &Credentials {
                app_secret: &"a".repeat(32),
                admin_password_hash: &format!("$2y$12${}", "A".repeat(53)),
            },
        )
        .unwrap();
        apply_enrolled_garmin(
            &system,
            &files,
            &instance,
            &format!("fixture-{name}-egress"),
            &GarminSync {
                email: "fixture@example.invalid",
                since: "-30d",
            },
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
        assert!(daemon.contains("Exec=bin/console app:daemon:run"));
        assert!(garmin.contains(&format!("Volume={root}/watch:/watch:z")));
        assert!(garmin.contains(&format!("Volume={root}/garmin-tokens:/tokens:Z")));
        assert!(garmin.contains("GARMIN_EMAIL_FILE=/run/secrets/garmin-email"));
        assert!(!garmin.contains("GARMIN_PASSWORD"));
        assert!(!garmin.contains("fixture@example.invalid"));
        assert!(!garmin.contains("/var/www/storage/database"));
    }
}

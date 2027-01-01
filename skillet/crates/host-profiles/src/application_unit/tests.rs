use super::*;
use skillet_core::system::ServiceResource as _;
use skillet_core::test_utils::{MockFiles, MockSystem};

#[test]
fn retained_units_reset_obsolete_prerequisites_and_use_current_consumers() {
    for profile in crate::declared_profiles()
        .into_iter()
        .filter(HostProfile::requires_full_apply_credentials)
    {
        let system = MockSystem::new();
        let files = MockFiles::new();
        install(&system, &files, &profile).unwrap();
        let content = render(&profile);
        assert!(content.contains("[Unit]\nConditionPathExists=\n"));
        assert!(content.contains("[Service]\nLoadCredentialEncrypted=\n"));
        assert!(content.contains("LoadCredentialEncrypted=tailscale_auth_key:"));
        assert!(!content.contains("pihole_web_password"));
        install(&system, &files, &profile).unwrap();
    }
}

#[test]
fn interrupted_unit_reload_is_retried_and_native_callers_keep_their_credential() {
    use std::sync::atomic::Ordering;
    let mut profile = crate::profile_for_name("clamps").unwrap();
    for service in &mut profile.services {
        if matches!(service.config, crate::ServiceConfig::Pihole(_)) {
            service.ui = None;
        }
    }
    assert!(render(&profile).contains("LoadCredentialEncrypted=pihole_web_password:"));
    let system = MockSystem::new();
    let files = MockFiles::new();
    system.fail_reload_once.store(true, Ordering::SeqCst);
    assert!(install(&system, &files, &profile).is_err());
    assert!(!files
        .files
        .lock()
        .unwrap()
        .contains_key("/etc/systemd/system/skillet-full-apply.service.d/credentials.applied"));
    install(&system, &files, &profile).unwrap();
    assert!(system
        .services
        .lock()
        .unwrap()
        .contains_key("daemon-reload"));
}

#[test]
fn full_apply_remains_explicitly_startable_and_retires_its_boot_link_after_convergence() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    let profile = crate::profile_for_name("joey").expect("Joey profile");

    install(&system, &files, &profile).unwrap();
    let unit_path = "/etc/systemd/system/skillet-full-apply.service";
    let contents = String::from_utf8(files.files.lock().unwrap()[unit_path].clone()).unwrap();
    assert!(contents
        .contains("ExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase full"));
    assert!(!contents.contains("WantedBy=multi-user.target"));
    assert!(!system
        .services
        .lock()
        .unwrap()
        .contains_key("skillet-full-apply.service"));

    system.service_enable("skillet-full-apply.service").unwrap();
    crate::apply_units::retire_full_boot(&system).unwrap();
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get("skillet-full-apply.service"),
        Some(&"disabled".to_string())
    );
}

#[test]
fn joplin_apply_unit_loads_only_its_password_and_caddy_site_credentials() {
    let profile = crate::profile_for_name("donbot").expect("Donbot profile");
    let system = MockSystem::new();
    let files = MockFiles::new();
    install(&system, &files, &profile).unwrap();
    let units = files.files.lock().unwrap();
    let content =
        String::from_utf8(units["/etc/systemd/system/skillet-joplin-apply.service"].clone())
            .unwrap();
    assert!(content.contains(
        "LoadCredentialEncrypted=caddy_sites:/etc/credstore.encrypted/skillet/caddy_sites.cred"
    ));
    assert!(content.contains("LoadCredentialEncrypted=joplin_postgres_password:/etc/credstore.encrypted/skillet/joplin_postgres_password.cred"));
    assert!(content
        .contains("ExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase joplin"));
    assert!(units.contains_key("/etc/systemd/system/skillet-joplin-apply.service"));
    assert!(system
        .services
        .lock()
        .unwrap()
        .contains_key("skillet-joplin-apply.service"));
}

#[test]
fn airtrail_apply_unit_loads_database_integration_and_caddy_credentials() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    let profile = crate::profile_for_name("donbot").expect("Donbot profile");
    install(&system, &files, &profile).unwrap();
    let units = files.files.lock().unwrap();
    let content =
        String::from_utf8(units["/etc/systemd/system/skillet-airtrail-apply.service"].clone())
            .unwrap();
    assert!(content.contains("airtrail_postgres_password"));
    assert!(content.contains("airtrail_integrations"));
    assert!(content.contains("caddy_sites"));
    assert!(content.contains(
        "ExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase airtrail"
    ));
}

#[test]
fn selected_application_units_are_ordered_without_pulling_in_skipped_jobs() {
    const APPLICATIONS: [&str; 7] = [
        "joplin", "airtrail", "media", "plex", "partiu", "gokapi", "dreeve",
    ];

    for profile in crate::declared_profiles() {
        let system = MockSystem::new();
        let files = MockFiles::new();
        install(&system, &files, &profile).unwrap();
        let units = files.files.lock().unwrap();

        for (index, name) in APPLICATIONS.iter().enumerate() {
            let path = format!("/etc/systemd/system/skillet-{name}-apply.service");
            if !profile.supports_service(name) {
                assert!(
                    !units.contains_key(&path),
                    "{} unexpectedly selected {name}",
                    profile.id.as_str()
                );
                continue;
            }
            let unit = String::from_utf8(units[&path].clone()).unwrap();
            for earlier in APPLICATIONS[..index]
                .iter()
                .filter(|earlier| profile.supports_service(earlier))
            {
                assert!(
                    unit.contains(&format!("After=skillet-{earlier}-apply.service\n")),
                    "{} {name} is missing ordering after selected {earlier}",
                    profile.id.as_str()
                );
                assert!(
                    !unit.contains(&format!("Requires=skillet-{earlier}-apply.service")),
                    "{name} must not pull {earlier} into its transaction"
                );
            }
            assert!(unit.contains("Requires=skillet-apply.service\n"));
            assert!(unit.contains(&format!("--phase {name}\n")));
        }
    }
}

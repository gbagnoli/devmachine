use super::has_interactive_session;

#[test]
fn loginctl_classes_distinguish_interactive_from_background_sessions() {
    for class in [
        "user",
        "user-early",
        "user-incomplete",
        "greeter",
        "lock-screen",
    ] {
        let sessions = serde_json::json!([{"class": class}]);
        assert!(has_interactive_session(&sessions).unwrap(), "{class}");
    }

    for class in ["background", "manager"] {
        let sessions = serde_json::json!([{"class": class}]);
        assert!(!has_interactive_session(&sessions).unwrap(), "{class}");
    }

    assert!(!has_interactive_session(&serde_json::json!([])).unwrap());
}

#[test]
fn malformed_loginctl_sessions_fail_closed() {
    for sessions in [
        serde_json::json!({"sessions": []}),
        serde_json::json!([{}]),
        serde_json::json!([{"class": null}]),
    ] {
        assert!(has_interactive_session(&sessions).is_err());
    }
}

#[test]
fn normal_reboot_explicitly_disables_kexec_and_soft_reboot_fallbacks() {
    let command = super::normal_reboot_command();
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["--check-inhibitors=yes", "reboot"]
    );
    let environment = command
        .get_envs()
        .collect::<std::collections::BTreeMap<_, _>>();
    for key in [
        "SYSTEMCTL_SKIP_AUTO_KEXEC",
        "SYSTEMCTL_SKIP_AUTO_SOFT_REBOOT",
    ] {
        assert_eq!(
            environment[std::ffi::OsStr::new(key)],
            Some(std::ffi::OsStr::new("1"))
        );
    }
}

#[test]
fn update_only_mode_accepts_only_boolean_values_and_defaults_off() {
    assert!(!super::update_only_value(None).unwrap());
    assert!(!super::update_only_value(Some("0")).unwrap());
    assert!(super::update_only_value(Some("1")).unwrap());
    for malformed in ["", "true", "yes", "2", " 1"] {
        assert!(
            super::update_only_value(Some(malformed)).is_err(),
            "{malformed}"
        );
    }
}

#[test]
fn file_load_policy_requires_kernel_value_zero() {
    assert!(super::file_load_enabled("0\n"));
    for disabled in ["1", "", "unknown", "0 1"] {
        assert!(!super::file_load_enabled(disabled), "{disabled}");
    }
}

#[test]
fn shutdown_inhibitor_check_blocks_only_explicit_block_modes() {
    assert!(super::inhibitor_blocks_shutdown(&serde_json::json!([
        {"what": "shutdown:sleep", "mode": "block"}
    ]))
    .unwrap());
    assert!(super::inhibitor_blocks_shutdown(&serde_json::json!([
        {"what": "shutdown", "mode": "block-weak"}
    ]))
    .unwrap());
    assert!(!super::inhibitor_blocks_shutdown(&serde_json::json!([
        {"what": "shutdown", "mode": "delay"},
        {"what": "sleep", "mode": "block"},
        {"what": "shutdown-extra", "mode": "block"}
    ]))
    .unwrap());
    assert!(super::inhibitor_blocks_shutdown(&serde_json::json!([
        {"what": "shutdown"}
    ]))
    .is_err());
}

#[test]
fn backup_idle_gate_covers_donbot_backup_services() {
    for service in [
        "skillet-btrbk.service",
        "skillet-homeassistant-backup.service",
        "skillet-homeassistant-companion-backup.service",
        "dreeve-primary-backup.service",
        "dreeve-secondary-backup.service",
        "skillet-partiu-backup.service",
        "skillet-airtrail-backup.service",
        "skillet-gokapi-backup.service",
        "skillet-postgres-joplin-backup.service",
        "skillet-unifi-backup.service",
    ] {
        assert!(super::BACKUP_UNITS.contains(&service));
    }
}

#[test]
fn loaded_kernel_state_fails_closed_for_malformed_values() {
    assert!(!super::parse_armed("0\n").unwrap());
    assert!(super::parse_armed("1\n").unwrap());
    for malformed in ["", "2", "false"] {
        assert!(super::parse_armed(malformed).is_err(), "{malformed}");
    }
}

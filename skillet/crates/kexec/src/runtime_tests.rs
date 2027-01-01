use super::has_interactive_session;
use std::path::Path;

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

#[test]
fn manual_transient_service_uses_same_executable_for_worker_and_cleanup() {
    let command = super::transient_service_command(Path::new("/usr/bin/skillet"), false).unwrap();
    let args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect();
    assert_eq!(command.get_program(), "systemd-run");
    assert!(args.contains(&"--unit=skillet-kexec-now.service"));
    assert!(args.contains(&"--service-type=exec"));
    assert!(args.contains(&"--property=DefaultDependencies=no"));
    assert!(args.contains(&"--property=After=local-fs.target"));
    assert!(args.contains(&"--property=PrivateMounts=yes"));
    assert!(args.contains(&"--property=RuntimeMaxSec=30min"));
    assert!(args.contains(&"--property=TimeoutStopSec=20s"));
    assert!(args.contains(&"--property=Restart=no"));
    assert!(args.contains(&"--collect"));
    assert!(args.contains(&"--wait"));
    assert!(args.contains(&"--quiet"));
    assert!(args.contains(&"--pipe"));
    assert!(args.contains(&"/usr/bin/skillet"));
    assert!(args.contains(&"supervised"));
    assert!(args
        .iter()
        .any(|arg| arg == &"--property=ExecStopPost=/usr/bin/skillet kexec cleanup"));
    assert!(!args.contains(&"--force"));
}

#[test]
fn force_is_passed_only_to_supervised_worker_and_keeps_mandatory_preflight() {
    let command = super::transient_service_command(Path::new("/usr/bin/skillet"), true).unwrap();
    assert!(command.get_args().any(|arg| arg == "--force"));
    assert!(!super::ReadinessPolicy::Forced.checks_optional());
    assert!(super::ReadinessPolicy::Manual.checks_optional());
    assert!(super::ReadinessPolicy::Strict.checks_optional());
    assert!(!super::ReadinessPolicy::Manual.check_logins());
    assert!(!super::ReadinessPolicy::Forced.check_logins());
    assert!(super::ReadinessPolicy::Strict.check_logins());
}

#[test]
fn unsafe_systemd_executable_paths_are_rejected() {
    for path in [
        Path::new("relative/skillet"),
        Path::new("/usr/bin/skillet bad"),
        Path::new("/usr/bin/../bin/skillet"),
    ] {
        assert!(super::transient_service_command(path, false).is_err());
    }
}

#[test]
fn readiness_errors_point_operators_to_status_and_staging() {
    let no_update = serde_json::json!({"transaction": null, "deployments": [
        {"checksum": "current", "staged": false, "booted": true, "timestamp": 20}
    ]});
    let error = super::eligible_activation_target(&no_update)
        .unwrap_err()
        .to_string();
    assert!(error.contains("rpm-ostree status"));
    assert!(error.contains("staging"));

    let active_transaction = serde_json::json!({"transaction": ["update"], "deployments": [
        {"checksum": "next", "staged": true, "booted": false, "timestamp": 30},
        {"checksum": "current", "staged": false, "booted": true, "timestamp": 20}
    ]});
    let error = super::eligible_activation_target(&active_transaction)
        .unwrap_err()
        .to_string();
    assert!(error.contains("transaction is active"));
}

#[test]
fn backup_blocker_identifies_the_unit_and_next_inspection_command() {
    assert_eq!(
        super::backup_unit_blocker("backup.service", true, "inactive\n"),
        None
    );
    let error = super::backup_unit_blocker("backup.service", true, "activating\n").unwrap();
    assert!(error.contains("backup.service"));
    assert!(error.contains("systemctl status backup.service"));
    assert!(super::backup_unit_blocker("backup.service", false, "inactive").is_some());
}

#[test]
fn manual_handoff_uses_explicit_inhibitor_preflight_while_legacy_run_keeps_systemd_check() {
    assert_eq!(
        super::handoff_arguments(Some(false)),
        ["--check-inhibitors=no", "kexec"]
    );
    assert_eq!(
        super::handoff_arguments(Some(true)),
        ["--check-inhibitors=no", "kexec"]
    );
    assert_eq!(
        super::handoff_arguments(None),
        ["--check-inhibitors=yes", "kexec"]
    );
}

use super::*;
use skillet_core::{
    files::FileReadResource,
    test_utils::{MockFiles, MockSystem},
};
use std::sync::atomic::Ordering;

#[test]
fn image_migration_retires_overrides_and_disables_legacy_timers() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let binary = "/var/usrlocal/bin/skillet-fixture";
    apply(&system, &files, binary).unwrap();
    for unit in image_units().unwrap() {
        files.files.lock().unwrap().insert(
            format!("/usr/lib/systemd/system/{}", unit.name),
            unit.content.into_bytes(),
        );
    }
    apply(&system, &files, binary).unwrap();
    assert!(files.read_regular_file(Path::new(PATH)).unwrap().is_none());
    assert_eq!(
        files
            .read_regular_file(Path::new(HANDOFF_DROPIN))
            .unwrap()
            .as_deref(),
        Some(b"[Service]\nRuntimeMaxSec=30min\n".as_slice())
    );
    assert!(files
        .read_regular_file(Path::new(
            "/etc/systemd/system/skillet-kexec-activate.service.skillet-legacy"
        ))
        .unwrap()
        .is_some());
    assert!(!system.service_is_active(UNIT).unwrap());
    assert!(!system
        .service_is_active("skillet-firmware-reboot.service")
        .unwrap());
    assert!(!system.service_is_active(TIMER).unwrap());
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(TIMER)
            .map(String::as_str),
        Some("disabled")
    );
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(REBOOT_TIMER)
            .map(String::as_str),
        Some("disabled")
    );
    assert!(
        String::from_utf8(files.read_file(Path::new(UPDATE_DROPIN)).unwrap().unwrap())
            .unwrap()
            .contains("OnSuccess=skillet-kexec-activate.service")
    );
    assert!(!system.service_is_active(REBOOT_TIMER).unwrap());
    apply(&system, &files, binary).unwrap();
}

#[test]
fn handoff_timeout_retries_reload_and_preserves_operator_edits() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    system.fail_reload_once.store(true, Ordering::SeqCst);
    assert!(converge_handoff_timeout(&system, &files).is_err());
    let receipt = Path::new(HANDOFF_RECEIPT);
    assert!(files.read_file(receipt).unwrap().is_none());
    converge_handoff_timeout(&system, &files).unwrap();
    let path = Path::new(HANDOFF_DROPIN);
    assert_eq!(
        files.read_file(receipt).unwrap(),
        files.read_file(path).unwrap()
    );
    system.services.lock().unwrap().clear();
    converge_handoff_timeout(&system, &files).unwrap();
    assert!(!system
        .services
        .lock()
        .unwrap()
        .contains_key("daemon-reload"));
    files.files.lock().unwrap().insert(
        HANDOFF_DROPIN.into(),
        b"[Service]\nRuntimeMaxSec=1h\n".to_vec(),
    );
    assert!(matches!(
        converge_handoff_timeout(&system, &files),
        Err(Error::UnownedConfiguration(HANDOFF_DROPIN))
    ));
    assert_eq!(system.start_count.load(Ordering::SeqCst), 0);
}

#[test]
fn apply_only_installs_and_preserves_definition_on_repeat() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let binary = "/var/usrlocal/bin/skillet-fixture";
    apply(&system, &files, binary).unwrap();
    let first = files.read_file(Path::new(PATH)).unwrap().unwrap();
    assert!(String::from_utf8_lossy(&first).contains("skillet-fixture kexec run"));
    assert!(!String::from_utf8_lossy(&first).contains("[Install]"));
    let daily = files
        .read_file(Path::new(
            "/etc/systemd/system/skillet-kexec-activate.timer",
        ))
        .unwrap()
        .unwrap();
    let daily = String::from_utf8(daily).unwrap();
    assert!(daily.contains("OnCalendar=Mon..Sat *-*-01..07 05:30:00 Europe/Paris"));
    assert!(daily.contains("OnCalendar=*-*-08..31 05:30:00 Europe/Paris"));
    assert!(daily.contains("Persistent=false"));
    let monthly = files
        .read_file(Path::new(
            "/etc/systemd/system/skillet-firmware-reboot.timer",
        ))
        .unwrap()
        .unwrap();
    assert!(String::from_utf8(monthly)
        .unwrap()
        .contains("OnCalendar=Sun *-*-01..07 05:30:00 Europe/Paris"));
    assert!(system
        .services
        .lock()
        .unwrap()
        .contains_key("daemon-reload"));
    system.services.lock().unwrap().clear();
    let restarts = system.restart_count.load(Ordering::SeqCst);
    apply(&system, &files, binary).unwrap();
    assert_eq!(files.read_file(Path::new(PATH)).unwrap().unwrap(), first);
    assert_eq!(system.start_count.load(Ordering::SeqCst), 0);
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
    assert!(!system.services.lock().unwrap().contains_key(UNIT));
}

#[test]
fn unsafe_unit_executable_is_rejected() {
    for binary in [
        "relative",
        "/bin/tool\nExecStart=other",
        "/bin/%H",
        "/bin/a b",
    ] {
        assert!(render(binary).is_err());
    }
}

#[test]
fn interrupted_reload_is_retried_even_when_the_definition_already_exists() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    converge_update_timer(&system, &files, UPDATE_CALENDAR).unwrap();
    system.fail_reload_once.store(true, Ordering::SeqCst);
    let binary = "/var/usrlocal/bin/skillet-fixture";
    assert!(apply(&system, &files, binary).is_err());
    assert!(files.read_file(Path::new(PATH)).unwrap().is_some());
    assert!(files
        .read_file(Path::new("/var/lib/skillet/kexec/definition.applied"))
        .unwrap()
        .is_none());
    apply(&system, &files, binary).unwrap();
    assert!(system
        .services
        .lock()
        .unwrap()
        .contains_key("daemon-reload"));
    assert_eq!(system.start_count.load(Ordering::SeqCst), 0);
}

#[test]
fn staging_schedule_retries_interrupted_reload_without_activating_kexec() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    system.fail_reload_once.store(true, Ordering::SeqCst);
    assert!(converge_update_timer(&system, &files, UPDATE_CALENDAR).is_err());
    let receipt = Path::new("/var/lib/skillet/kexec/update-timer.applied");
    assert!(files.read_file(receipt).unwrap().is_none());
    converge_update_timer(&system, &files, UPDATE_CALENDAR).unwrap();
    let content = String::from_utf8(
        files
            .read_file(Path::new(UPDATE_TIMER_DROPIN))
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    for directive in [
        "OnBootSec=\n",
        "OnUnitActiveSec=\n",
        "OnUnitInactiveSec=\n",
        "OnCalendar=\n",
        "OnCalendar=*-*-* 06:30:00 Europe/Paris\n",
        "RandomizedDelaySec=0\n",
        "Persistent=false\n",
    ] {
        assert!(content.contains(directive), "missing {directive}");
    }
    assert!(files.read_file(receipt).unwrap().is_some());
    assert_eq!(system.restart_count.load(Ordering::SeqCst), 1);
    converge_update_timer(&system, &files, UPDATE_CALENDAR).unwrap();
    assert_eq!(system.restart_count.load(Ordering::SeqCst), 1);
    assert!(!system.service_is_active(UNIT).unwrap());
}

#[test]
fn normal_mode_replaces_kexec_hook_without_starting_a_reboot_and_retries_reload() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let binary = "/usr/bin/skillet";
    let mode = RebootMode::Normal {
        staging_calendar: UPDATE_CALENDAR,
    };
    apply_with_mode(&system, &files, binary, mode).unwrap();
    apply(&system, &files, binary).unwrap();
    system.fail_reload_once.store(true, Ordering::SeqCst);
    assert!(apply_with_mode(&system, &files, binary, mode).is_err());
    apply_with_mode(&system, &files, binary, mode).unwrap();
    let trigger = files.read_file(Path::new(UPDATE_DROPIN)).unwrap().unwrap();
    assert_eq!(
        String::from_utf8(trigger.clone()).unwrap(),
        "[Unit]\nConditionPathExists=!/boot/grub2/skillet-trial.env\nConditionPathExists=!/var/lib/skillet/boot-trial-quarantine\nOnSuccess=\nOnSuccess=skillet-reboot-activate.service\n"
    );
    assert_eq!(
        files
            .read_file(Path::new("/var/lib/skillet/kexec/trigger.applied"))
            .unwrap()
            .unwrap(),
        trigger
    );
    let unit = files
        .read_file(&Path::new("/etc/systemd/system").join(NORMAL_UNIT))
        .unwrap()
        .unwrap();
    let unit = String::from_utf8(unit).unwrap();
    assert_eq!(
        files
            .read_file(Path::new(
                "/etc/systemd/system/skillet-reboot-activate.service.d/50-skillet-staged-only.conf"
            ))
            .unwrap()
            .as_deref(),
        Some(STAGED_REBOOT_GUARD.as_bytes())
    );
    assert!(unit.contains("SYSTEMCTL_SKIP_AUTO_KEXEC=1"));
    assert!(unit.contains("SYSTEMCTL_SKIP_AUTO_SOFT_REBOOT=1"));
    assert!(!unit.contains("ExecStart=/usr/bin/skillet kexec run"));
    assert!(!system.service_is_active(NORMAL_UNIT).unwrap());
    assert!(!system.service_is_active(UNIT).unwrap());
    assert!(!system.service_is_active(TIMER).unwrap());
    assert!(!system.service_is_active(REBOOT_TIMER).unwrap());
    assert_eq!(system.start_count.load(Ordering::SeqCst), 0);
}

#[test]
fn weekly_reboot_runs_only_on_its_timer_and_requires_a_staged_deployment() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let stage = "*-*-* 05:30:00 Europe/Madrid";
    let reboot = "Tue *-*-* 06:30:00 Europe/Madrid";
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Firmware).unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Firmware).unwrap();
    let read =
        |path| String::from_utf8(files.read_file(Path::new(path)).unwrap().unwrap()).unwrap();
    assert!(read(UPDATE_TIMER_DROPIN).contains(&format!("OnCalendar={stage}")));
    assert!(
        read("/etc/systemd/system/skillet-weekly-update-reboot.timer")
            .contains(&format!("OnCalendar={reboot}"))
    );
    assert!(read(
        "/etc/systemd/system/skillet-reboot-activate.service.d/50-skillet-staged-only.conf"
    )
    .contains("ConditionPathExists=/run/ostree/staged-deployment"));
    assert!(files.read_file(Path::new(UPDATE_DROPIN)).unwrap().is_none());
    assert!(system.service_is_active(WEEKLY_TIMER).unwrap());
    assert!(!system.service_is_active(NORMAL_UNIT).unwrap());
}

#[test]
fn weekly_kexec_uses_shared_checked_unit_and_keeps_staging_separate() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let stage = "*-*-* 05:30:00 Europe/Madrid";
    let reboot = "Tue *-*-* 06:30:00 Europe/Madrid";
    files
        .ensure_file(
            Path::new(AUTO_REBOOT_MARKER),
            b"operator approved automatic reboot",
            Some(0o600),
            &Ownership::named(Some("root"), Some("root")),
        )
        .unwrap();

    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();

    let read =
        |path| String::from_utf8(files.read_file(Path::new(path)).unwrap().unwrap()).unwrap();
    let timer = read("/etc/systemd/system/skillet-weekly-update-reboot.timer");
    assert!(timer.contains(&format!("OnCalendar={reboot}")));
    assert!(timer.contains(&format!("ConditionPathExists={AUTO_REBOOT_MARKER}")));
    assert!(timer.contains(&format!("Unit={UNIT}")));
    assert!(timer.contains("Persistent=false"));
    assert!(!timer.contains(NORMAL_UNIT));
    let update_timer = read(UPDATE_TIMER_DROPIN);
    assert!(update_timer.contains(&format!("OnCalendar={stage}")));
    assert!(!update_timer.contains("OnSuccess=skillet-kexec-activate.service"));
    assert_eq!(read(UPDATE_DROPIN), WEEKLY_TRIGGER_CONTENT);
    let kexec = read(PATH);
    assert!(kexec.contains("/usr/bin/skillet kexec run"));
    assert!(kexec.contains("/usr/bin/skillet kexec cleanup"));
    assert_eq!(read(HANDOFF_DROPIN), "[Service]\nRuntimeMaxSec=30min\n");
    let dropin = read(WEEKLY_KEXEC_DROPIN);
    for directive in [
        "ConditionPathExists=|/etc/skillet/allow-automatic-reboot",
        "ConditionPathExists=|/run/skillet-kexec-once",
        "Environment=SKILLET_KEXEC_UPDATE_ONLY=1",
        "ExecCondition=/usr/bin/skillet kexec check",
        "ExecStartPre=/usr/bin/rm -f /run/skillet-kexec-once",
    ] {
        assert!(dropin.contains(directive), "missing {directive}");
    }
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(WEEKLY_TIMER)
            .map(String::as_str),
        Some("started")
    );
    assert!(!system.service_is_active(UNIT).unwrap());
    assert!(!system.service_is_active(NORMAL_UNIT).unwrap());
    assert!(!system.service_is_active(TIMER).unwrap());
    assert!(!system.service_is_active(REBOOT_TIMER).unwrap());
    assert!(!system
        .services
        .lock()
        .unwrap()
        .contains_key("skillet-boot-trial-complete.service"));
}

#[test]
fn weekly_kexec_honors_manual_hold_and_reconciles_disabled_timer_on_reapply() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let stage = "*-*-* 05:30:00 Europe/Madrid";
    let reboot = "Tue *-*-* 06:30:00 Europe/Madrid";

    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();
    assert!(!system.service_is_active(WEEKLY_TIMER).unwrap());
    assert_eq!(system.start_count.load(Ordering::SeqCst), 0);
    let held = String::from_utf8(
        files
            .read_file(Path::new(
                "/etc/systemd/system/skillet-weekly-update-reboot.timer",
            ))
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(held.contains(&format!("ConditionPathExists={AUTO_REBOOT_MARKER}")));

    files
        .ensure_file(
            Path::new(AUTO_REBOOT_MARKER),
            b"operator approved automatic reboot",
            Some(0o600),
            &Ownership::named(Some("root"), Some("root")),
        )
        .unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();
    assert!(system.service_is_active(WEEKLY_TIMER).unwrap());
    let starts = system.start_count.load(Ordering::SeqCst);

    system.service_disable(WEEKLY_TIMER).unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();
    assert!(system.service_is_active(WEEKLY_TIMER).unwrap());
    assert_eq!(system.start_count.load(Ordering::SeqCst), starts + 1);
    assert!(!system.service_is_active(UNIT).unwrap());

    files.delete_file(Path::new(AUTO_REBOOT_MARKER)).unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();
    assert!(!system.service_is_active(WEEKLY_TIMER).unwrap());
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(WEEKLY_TIMER)
            .map(String::as_str),
        Some("disabled")
    );
}

#[test]
fn weekly_kexec_transitions_from_firmware_and_clears_its_policy_for_daily_mode() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let stage = "*-*-* 05:30:00 Europe/Madrid";
    let reboot = "Tue *-*-* 06:30:00 Europe/Madrid";
    files
        .ensure_file(
            Path::new(AUTO_REBOOT_MARKER),
            b"operator approved automatic reboot",
            Some(0o600),
            &Ownership::named(Some("root"), Some("root")),
        )
        .unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Firmware).unwrap();
    assert!(!system.service_is_active(NORMAL_UNIT).unwrap());

    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();
    let timer = String::from_utf8(
        files
            .read_file(Path::new(
                "/etc/systemd/system/skillet-weekly-update-reboot.timer",
            ))
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(timer.contains(&format!("Unit={UNIT}")));
    assert!(!timer.contains(NORMAL_UNIT));

    apply_with_mode(&system, &files, "/usr/bin/skillet", RebootMode::Kexec).unwrap();
    assert!(files
        .read_file(Path::new(WEEKLY_KEXEC_DROPIN))
        .unwrap()
        .is_none());
    assert!(files
        .read_file(Path::new(
            "/etc/systemd/system/skillet-kexec-activate.service.d/50-skillet-weekly-kexec.conf.skillet-legacy"
        ))
        .unwrap()
        .is_some());
    assert!(files
        .read_file(Path::new(
            "/etc/systemd/system/skillet-weekly-update-reboot.timer"
        ))
        .unwrap()
        .is_none());
    assert!(files
        .read_file(Path::new(
            "/etc/systemd/system/skillet-weekly-update-reboot.timer.skillet-legacy"
        ))
        .unwrap()
        .is_some());
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(WEEKLY_TIMER)
            .map(String::as_str),
        Some("disabled")
    );
    assert_eq!(
        String::from_utf8(files.read_file(Path::new(UPDATE_DROPIN)).unwrap().unwrap()).unwrap(),
        UPDATE_DROPIN_CONTENT
    );
    assert!(!system.service_is_active(UNIT).unwrap());
}

#[test]
fn weekly_kexec_refuses_to_remove_guard_when_timer_changes_without_its_receipt() {
    let files = MockFiles::new();
    let system = MockSystem::new();
    let stage = "*-*-* 05:30:00 Europe/Madrid";
    let reboot = "Tue *-*-* 06:30:00 Europe/Madrid";
    files
        .ensure_file(
            Path::new(AUTO_REBOOT_MARKER),
            b"operator approved automatic reboot",
            Some(0o600),
            &Ownership::named(Some("root"), Some("root")),
        )
        .unwrap();
    apply_weekly(&system, &files, stage, reboot, WeeklyHandoff::Kexec).unwrap();

    let timer_path = Path::new("/etc/systemd/system/skillet-weekly-update-reboot.timer");
    let current = String::from_utf8(files.read_file(timer_path).unwrap().unwrap()).unwrap();
    let changed = current.replace(&format!("ConditionPathExists={AUTO_REBOOT_MARKER}\n"), "");
    files
        .ensure_file(
            timer_path,
            changed.as_bytes(),
            Some(0o644),
            &Ownership::named(Some("root"), Some("root")),
        )
        .unwrap();

    assert!(matches!(
        apply_with_mode(&system, &files, "/usr/bin/skillet", RebootMode::Kexec),
        Err(Error::UnownedConfiguration(WEEKLY_TIMER))
    ));
    assert!(files
        .read_file(Path::new(WEEKLY_KEXEC_DROPIN))
        .unwrap()
        .is_some());
    assert_eq!(
        system
            .services
            .lock()
            .unwrap()
            .get(WEEKLY_TIMER)
            .map(String::as_str),
        Some("started")
    );
}

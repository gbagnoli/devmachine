//! Converge the opt-in activation definition without requesting a reboot.
use skillet_core::{
    files::{FileError, FileMutationResource, FileReadResource, Ownership},
    system::{ServiceResource, SystemError},
};
use std::path::Path;

pub const NORMAL_UNIT: &str = "skillet-reboot-activate.service";
pub const WEEKLY_TIMER: &str = "skillet-weekly-update-reboot.timer";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeeklyHandoff {
    Firmware,
    Kexec,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RebootMode {
    Kexec,
    Normal { staging_calendar: &'static str },
}

pub const UNIT: &str = "skillet-kexec-activate.service";
pub const PATH: &str = "/etc/systemd/system/skillet-kexec-activate.service";
pub const TIMER: &str = "skillet-kexec-activate.timer";
pub const REBOOT_TIMER: &str = "skillet-firmware-reboot.timer";
pub const UPDATE_DROPIN: &str =
    "/etc/systemd/system/rpm-ostreed-automatic.service.d/50-skillet-kexec.conf";
pub const WEEKLY_KEXEC_DROPIN: &str =
    "/etc/systemd/system/skillet-kexec-activate.service.d/50-skillet-weekly-kexec.conf";
const WEEKLY_KEXEC_RECEIPT: &str = "/var/lib/skillet/kexec/weekly-kexec-activation.applied";
const HANDOFF_DROPIN: &str =
    "/etc/systemd/system/skillet-kexec-activate.service.d/50-skillet-handoff-timeout.conf";
const HANDOFF_RECEIPT: &str = "/var/lib/skillet/kexec/handoff-timeout.applied";
const WEEKLY_TIMER_RECEIPT: &str = "/var/lib/skillet/kexec/weekly-timer.applied";
const AUTO_REBOOT_MARKER: &str = "/etc/skillet/allow-automatic-reboot";

const DAILY: &str = "[Unit]\nDescription=Daily Skillet kexec activation except first Sunday\n[Timer]\nOnCalendar=Mon..Sat *-*-01..07 05:30:00 Europe/Paris\nOnCalendar=*-*-08..31 05:30:00 Europe/Paris\nRandomizedDelaySec=0\nPersistent=false\n[Install]\nWantedBy=timers.target\n";
const MONTHLY: &str = "[Unit]\nDescription=Monthly normal firmware reboot\n[Timer]\nOnCalendar=Sun *-*-01..07 05:30:00 Europe/Paris\nRandomizedDelaySec=0\nPersistent=false\n[Install]\nWantedBy=timers.target\n";
pub const UPDATE_TIMER_DROPIN: &str =
    "/etc/systemd/system/rpm-ostreed-automatic.timer.d/50-skillet-schedule.conf";
const UPDATE_CALENDAR: &str = "*-*-* 06:30:00 Europe/Paris";

const STAGED_REBOOT_GUARD: &str =
    "[Unit]\nAfter=rpm-ostreed-automatic.service\nConditionPathExists=/run/ostree/staged-deployment\n";

const UPDATE_DROPIN_CONTENT: &str = "[Unit]\nOnSuccess=skillet-kexec-activate.service\n";
const WEEKLY_TRIGGER_CONTENT: &str = "[Unit]\nOnSuccess=\n";
const WEEKLY_KEXEC_DROPIN_CONTENT: &str = "[Unit]\nConditionPathExists=|/etc/skillet/allow-automatic-reboot\nConditionPathExists=|/run/skillet-kexec-once\n[Service]\nEnvironment=SKILLET_KEXEC_UPDATE_ONLY=1\nExecCondition=/usr/bin/skillet kexec check\nExecStartPre=/usr/bin/rm -f /run/skillet-kexec-once\n";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Vendor(#[from] skillet_core::vendor_units::Error),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    System(#[from] SystemError),
    #[error("activation executable must be an absolute path with safe unit characters")]
    InvalidExecutable,
    #[error("refusing to overwrite an unowned systemd file: {0}")]
    UnownedConfiguration(&'static str),
}

pub fn render(binary: &str) -> Result<String, Error> {
    if !binary.starts_with('/')
        || !binary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
    {
        return Err(Error::InvalidExecutable);
    }
    Ok(format!("[Unit]\nDescription=Controlled Skillet kexec activation\nDefaultDependencies=no\nAfter=local-fs.target\n[Service]\nType=exec\nPrivateMounts=yes\nExecStart={binary} kexec run\nExecStopPost={binary} kexec cleanup\nRuntimeMaxSec=120\nTimeoutStopSec=20\nRestart=no\n"))
}

pub fn image_units() -> Result<Vec<skillet_core::vendor_units::Unit>, Error> {
    units("/usr/bin/skillet")
}

fn units(binary: &str) -> Result<Vec<skillet_core::vendor_units::Unit>, Error> {
    use skillet_core::vendor_units::Unit;
    Ok(vec![
        Unit { name: UNIT, content: render(binary)? },
        Unit { name: TIMER, content: DAILY.into() },
        Unit { name: REBOOT_TIMER, content: MONTHLY.into() },
        Unit { name: "skillet-firmware-reboot.service", content: format!("[Unit]\nDescription=Monthly Skillet firmware reboot\n[Service]\nType=exec\nExecStart={binary} kexec firmware-reboot\nRuntimeMaxSec=120\nRestart=no\n") },
    ])
}

pub fn apply<S, F>(system: &S, files: &F, binary: &str) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    apply_with_mode(system, files, binary, RebootMode::Kexec)
}

pub fn apply_with_mode<S, F>(
    system: &S,
    files: &F,
    binary: &str,
    mode: RebootMode,
) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    render(binary)?;
    retire_weekly_kexec_configuration(system, files)?;
    if matches!(mode, RebootMode::Normal { .. }) {
        install_normal_unit(system, files, binary)?;
        install_trial_completion(system, files, binary)?;
    }
    let staging_calendar = match mode {
        RebootMode::Kexec => UPDATE_CALENDAR,
        RebootMode::Normal { staging_calendar } => staging_calendar,
    };
    let trigger = match mode {
        RebootMode::Kexec => UPDATE_DROPIN_CONTENT.to_owned(),
        RebootMode::Normal { .. } => format!("[Unit]\nConditionPathExists=!/boot/grub2/skillet-trial.env\nConditionPathExists=!{}\nOnSuccess=\nOnSuccess={NORMAL_UNIT}\n", super::boot_trial::QUARANTINE),
    };
    converge_kexec(system, files, binary, staging_calendar, &trigger)?;
    Ok(())
}

fn converge_kexec<S, F>(
    system: &S,
    files: &F,
    binary: &str,
    staging_calendar: &str,
    trigger: &str,
) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    render(binary)?;
    let owner = Ownership::named(Some("root"), Some("root"));
    converge_update_timer(system, files, staging_calendar)?;
    let vendor = image_units()?;
    let legacy = units(binary)?;
    let receipt = skillet_core::vendor_units::LegacyReceipt {
        path: "/var/lib/skillet/kexec/definition.applied".into(),
        revisions: vec![
            legacy
                .iter()
                .flat_map(|unit| unit.content.as_bytes())
                .copied()
                .collect(),
            render(binary)?.into_bytes(),
        ],
    };
    if skillet_core::vendor_units::reconcile(
        system,
        files,
        "kexec",
        &vendor,
        &legacy,
        Some(&receipt),
    )? {
        converge_handoff_timeout(system, files)?;
        converge_update_trigger(system, files, trigger)?;
        converge_timers(system)?;
        return Ok(());
    }
    files.ensure_directory(Path::new("/etc/systemd/system"), Some(0o755), &owner)?;
    let mut changed = false;
    for unit in &legacy {
        changed |= files.ensure_file(
            &Path::new("/etc/systemd/system").join(unit.name),
            unit.content.as_bytes(),
            Some(0o644),
            &owner,
        )?;
    }
    let state = Path::new("/var/lib/skillet/kexec/definition.applied");
    let receipt = legacy
        .iter()
        .map(|unit| unit.content.as_str())
        .collect::<String>();
    let state_changed = files.read_file(state)?.as_deref() != Some(receipt.as_bytes());
    if changed || state_changed {
        system.daemon_reload()?;
        files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &owner)?;
        files.ensure_file(state, receipt.as_bytes(), Some(0o644), &owner)?;
    }
    converge_handoff_timeout(system, files)?;
    converge_update_trigger(system, files, trigger)?;
    converge_timers(system)?;
    Ok(())
}

fn converge_update_trigger<S, F>(system: &S, files: &F, trigger: &str) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let owner = Ownership::named(Some("root"), Some("root"));
    let path = Path::new(UPDATE_DROPIN);
    let receipt = Path::new("/var/lib/skillet/kexec/trigger.applied");
    let current = files.read_regular_file(path)?;
    let previous = files.read_regular_file(receipt)?;
    if let Some(bytes) = &current {
        if bytes != trigger.as_bytes()
            && previous.as_deref() != Some(bytes.as_slice())
            && !known_update_trigger(bytes)
        {
            return Err(Error::UnownedConfiguration(UPDATE_DROPIN));
        }
    }
    files.ensure_directory(
        path.parent().ok_or(Error::InvalidExecutable)?,
        Some(0o755),
        &owner,
    )?;
    files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &owner)?;
    let changed = files.ensure_file(path, trigger.as_bytes(), Some(0o644), &owner)?;
    if changed || previous.as_deref() != Some(trigger.as_bytes()) {
        system.daemon_reload()?;
        files.ensure_file(receipt, trigger.as_bytes(), Some(0o600), &owner)?;
    }
    Ok(())
}

fn known_update_trigger(bytes: &[u8]) -> bool {
    bytes == UPDATE_DROPIN_CONTENT.as_bytes()
        || bytes == WEEKLY_TRIGGER_CONTENT.as_bytes()
        || bytes
            == format!(
                "[Unit]\nConditionPathExists=!/boot/grub2/skillet-trial.env\nConditionPathExists=!{}\nOnSuccess=\nOnSuccess={NORMAL_UNIT}\n",
                super::boot_trial::QUARANTINE
            )
            .as_bytes()
}

/// A normal reboot window independent of daily staging.
pub fn apply_weekly(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
    staging_calendar: &str,
    reboot_calendar: &str,
    handoff: WeeklyHandoff,
) -> Result<(), Error> {
    match handoff {
        WeeklyHandoff::Firmware => {
            retire_weekly_kexec_configuration(system, files)?;
            retire_update_trigger(files)?;
            apply_weekly_firmware(system, files, staging_calendar, reboot_calendar)
        }
        WeeklyHandoff::Kexec => {
            converge_kexec(
                system,
                files,
                "/usr/bin/skillet",
                staging_calendar,
                WEEKLY_TRIGGER_CONTENT,
            )?;
            converge_activation_dropin(
                system,
                files,
                WEEKLY_KEXEC_DROPIN,
                WEEKLY_KEXEC_RECEIPT,
                WEEKLY_KEXEC_DROPIN_CONTENT,
            )?;
            apply_weekly_kexec(system, files, reboot_calendar)
        }
    }
}

fn apply_weekly_firmware(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
    staging_calendar: &str,
    reboot_calendar: &str,
) -> Result<(), Error> {
    const BINARY: &str = "/usr/bin/skillet";
    install_normal_unit(system, files, BINARY)?;
    install_trial_completion(system, files, BINARY)?;
    let timer = format!("[Unit]\nDescription=Weekly activation of a staged OS update\n[Timer]\nOnCalendar={reboot_calendar}\nAccuracySec=1s\nRandomizedDelaySec=0\nPersistent=false\nUnit={NORMAL_UNIT}\n[Install]\nWantedBy=timers.target\n");
    let revision = format!("{STAGED_REBOOT_GUARD}{timer}");
    converge_weekly_timer(system, files, &timer, &revision, None)?;
    converge_update_timer(system, files, staging_calendar)?;
    Ok(())
}

fn apply_weekly_kexec(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
    reboot_calendar: &str,
) -> Result<(), Error> {
    let timer = format!(
        "[Unit]\nDescription=Weekly Kexec handoff for a staged OS update\nConditionPathExists={AUTO_REBOOT_MARKER}\n[Timer]\nOnCalendar={reboot_calendar}\nAccuracySec=1s\nRandomizedDelaySec=0\nPersistent=false\nUnit={UNIT}\n[Install]\nWantedBy=timers.target\n"
    );
    converge_weekly_timer(
        system,
        files,
        &timer,
        &timer,
        Some(Path::new(AUTO_REBOOT_MARKER)),
    )?;
    Ok(())
}

fn converge_weekly_timer<S, F>(
    system: &S,
    files: &F,
    timer: &str,
    revision: &str,
    hold_marker: Option<&Path>,
) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let root = Ownership::named(Some("root"), Some("root"));
    let directory = Path::new("/etc/systemd/system");
    let path = directory.join(WEEKLY_TIMER);
    let receipt = Path::new(WEEKLY_TIMER_RECEIPT);
    let current = files.read_regular_file(&path)?;
    let previous = files.read_regular_file(receipt)?;
    let prior_weekly_receipt_matches = previous.as_deref().is_some_and(|bytes| {
        bytes
            .strip_prefix(STAGED_REBOOT_GUARD.as_bytes())
            .is_some_and(|old_timer| current.as_deref() == Some(old_timer))
    });
    if let Some(bytes) = &current {
        if bytes != timer.as_bytes()
            && previous.as_deref() != Some(bytes.as_slice())
            && !prior_weekly_receipt_matches
        {
            return Err(Error::UnownedConfiguration(WEEKLY_TIMER));
        }
    }
    files.ensure_directory(directory, Some(0o755), &root)?;
    files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &root)?;
    let changed = files.ensure_file(&path, timer.as_bytes(), Some(0o644), &root)?;
    let pending = previous.as_deref() != Some(revision.as_bytes());
    if changed || pending {
        system.daemon_reload()?;
    }

    let automatic_reboot_allowed = match hold_marker {
        Some(marker) => files.read_regular_file(marker)?.is_some(),
        None => true,
    };
    if automatic_reboot_allowed {
        system.service_enable(WEEKLY_TIMER)?;
        if changed || pending {
            if system.service_is_active(WEEKLY_TIMER)? {
                system.service_restart(WEEKLY_TIMER)?;
            } else {
                system.service_start(WEEKLY_TIMER)?;
            }
        } else if !system.service_is_active(WEEKLY_TIMER)? {
            system.service_start(WEEKLY_TIMER)?;
        }
    } else if system.service_is_active(WEEKLY_TIMER)? {
        system.service_stop(WEEKLY_TIMER)?;
        system.service_disable(WEEKLY_TIMER)?;
    } else {
        system.service_disable(WEEKLY_TIMER)?;
    }
    if changed || pending {
        files.ensure_file(receipt, revision.as_bytes(), Some(0o600), &root)?;
    }
    Ok(())
}

fn converge_handoff_timeout(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
) -> Result<(), Error> {
    // Cover existing signed images without changing the exact vendor/legacy unit contract.
    converge_activation_dropin(
        system,
        files,
        HANDOFF_DROPIN,
        HANDOFF_RECEIPT,
        &format!("[Service]\nRuntimeMaxSec={}\n", super::HANDOFF_TIMEOUT),
    )
}

fn converge_activation_dropin<S, F>(
    system: &S,
    files: &F,
    unit_path: &'static str,
    receipt_path: &str,
    content: &str,
) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let owner = Ownership::named(Some("root"), Some("root"));
    let path = Path::new(unit_path);
    let receipt = Path::new(receipt_path);
    let current = files.read_regular_file(path)?;
    let previous = files.read_regular_file(receipt)?;
    if let Some(bytes) = &current {
        if bytes != content.as_bytes() && previous.as_deref() != Some(bytes.as_slice()) {
            return Err(Error::UnownedConfiguration(unit_path));
        }
    }
    files.ensure_directory(
        path.parent().ok_or(Error::InvalidExecutable)?,
        Some(0o755),
        &owner,
    )?;
    files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &owner)?;
    let changed = files.ensure_file(path, content.as_bytes(), Some(0o644), &owner)?;
    if changed || previous.as_deref() != Some(content.as_bytes()) {
        system.daemon_reload()?;
        files.ensure_file(receipt, content.as_bytes(), Some(0o600), &owner)?;
    }
    Ok(())
}

fn retire_weekly_kexec_dropin(
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
) -> Result<(), Error> {
    let path = Path::new(WEEKLY_KEXEC_DROPIN);
    let receipt = Path::new(WEEKLY_KEXEC_RECEIPT);
    let Some(current) = files.read_regular_file(path)? else {
        return Ok(());
    };
    let previous = files.read_regular_file(receipt)?;
    if current != WEEKLY_KEXEC_DROPIN_CONTENT.as_bytes()
        && previous.as_deref() != Some(current.as_slice())
    {
        return Err(Error::UnownedConfiguration(WEEKLY_KEXEC_DROPIN));
    }
    let archive = Path::new(
        "/etc/systemd/system/skillet-kexec-activate.service.d/50-skillet-weekly-kexec.conf.skillet-legacy",
    );
    files.retire_file(path, &current, archive)?;
    Ok(())
}

fn retire_update_trigger(
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
) -> Result<(), Error> {
    let path = Path::new(UPDATE_DROPIN);
    let Some(current) = files.read_regular_file(path)? else {
        return Ok(());
    };
    let previous = files.read_regular_file(Path::new("/var/lib/skillet/kexec/trigger.applied"))?;
    if previous.as_deref() != Some(current.as_slice()) && !known_update_trigger(&current) {
        return Err(Error::UnownedConfiguration(UPDATE_DROPIN));
    }
    files.retire_file(
        path,
        &current,
        Path::new("/etc/systemd/system/rpm-ostreed-automatic.service.d/50-skillet-kexec.conf.skillet-legacy"),
    )?;
    Ok(())
}

fn retire_weekly_kexec_configuration<S, F>(system: &S, files: &F) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let timer_path = Path::new("/etc/systemd/system").join(WEEKLY_TIMER);
    if let Some(current) = files.read_regular_file(&timer_path)? {
        let receipt = files.read_regular_file(Path::new(WEEKLY_TIMER_RECEIPT))?;
        let has_dropin = files
            .read_regular_file(Path::new(WEEKLY_KEXEC_DROPIN))?
            .is_some();
        let has_kexec_unit = current
            .split(|byte| *byte == b'\n')
            .any(|line| line == format!("Unit={UNIT}").as_bytes());
        let has_auto_reboot_condition = current
            .split(|byte| *byte == b'\n')
            .any(|line| line == format!("ConditionPathExists={AUTO_REBOOT_MARKER}").as_bytes());
        let owned = receipt.as_deref() == Some(current.as_slice())
            && has_kexec_unit
            && has_auto_reboot_condition;
        if owned {
            system.service_stop(WEEKLY_TIMER)?;
            system.service_disable(WEEKLY_TIMER)?;
            files.retire_file(
                &timer_path,
                &current,
                Path::new("/etc/systemd/system/skillet-weekly-update-reboot.timer.skillet-legacy"),
            )?;
            system.daemon_reload()?;
        } else if has_dropin || has_kexec_unit || has_auto_reboot_condition {
            return Err(Error::UnownedConfiguration(WEEKLY_TIMER));
        }
    }
    let had_dropin = files
        .read_regular_file(Path::new(WEEKLY_KEXEC_DROPIN))?
        .is_some();
    retire_weekly_kexec_dropin(files)?;
    if had_dropin {
        system.daemon_reload()?;
    }
    Ok(())
}

pub fn normal_image_units() -> Vec<skillet_core::vendor_units::Unit> {
    normal_units("/usr/bin/skillet")
}

fn normal_units(binary: &str) -> Vec<skillet_core::vendor_units::Unit> {
    vec![skillet_core::vendor_units::Unit {
        name: NORMAL_UNIT,
        content: format!("[Unit]\nDescription=Controlled Skillet normal reboot after OS staging\nDefaultDependencies=no\nAfter=local-fs.target\n[Service]\nType=exec\nEnvironment=SYSTEMCTL_SKIP_AUTO_KEXEC=1\nEnvironment=SYSTEMCTL_SKIP_AUTO_SOFT_REBOOT=1\nExecStart={binary} kexec firmware-reboot\nRuntimeMaxSec=120\nTimeoutStopSec=20\nRestart=no\n"),
    }]
}

fn install_trial_completion<S, F>(system: &S, files: &F, binary: &str) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let name = "skillet-boot-trial-complete.service";
    let root = Ownership::named(Some("root"), Some("root"));
    let content = format!(
        "[Unit]\nDescription=Record firmware boot trial outcome\nAfter=network-online.target sshd.service skillet-data-prepare.service\nWants=network-online.target sshd.service skillet-data-prepare.service\nConditionPathExists=/boot/grub2/skillet-trial.env\n[Service]\nType=oneshot\nExecStart={binary} kexec trial-complete\nTimeoutStartSec=6min\n[Install]\nWantedBy=multi-user.target\n"
    );
    let dropin = Path::new("/etc/systemd/system/skillet-reboot-activate.service.d");
    files.ensure_directory(dropin, Some(0o755), &root)?;
    let namespace_changed = files.ensure_file(
        &dropin.join("40-skillet-boot-trial.conf"),
        b"[Service]\nPrivateMounts=yes\n",
        Some(0o644),
        &root,
    )?;
    if files.ensure_file(
        &Path::new("/etc/systemd/system").join(name),
        content.as_bytes(),
        Some(0o644),
        &root,
    )? || namespace_changed
    {
        system.daemon_reload()?;
    }
    system.service_enable(name)?;
    Ok(())
}

fn install_normal_unit<S, F>(system: &S, files: &F, binary: &str) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let root = Ownership::named(Some("root"), Some("root"));
    let dropin = Path::new("/etc/systemd/system").join(format!("{NORMAL_UNIT}.d"));
    files.ensure_directory(&dropin, Some(0o755), &root)?;
    let guard_changed = files.ensure_file(
        &dropin.join("50-skillet-staged-only.conf"),
        STAGED_REBOOT_GUARD.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let state_dir = Path::new("/var/lib/skillet/kexec");
    let guard_receipt = state_dir.join("normal-guard.applied");
    if guard_changed
        || files.read_file(&guard_receipt)?.as_deref() != Some(STAGED_REBOOT_GUARD.as_bytes())
    {
        system.daemon_reload()?;
        files.ensure_directory(state_dir, Some(0o755), &root)?;
        files.ensure_file(
            &guard_receipt,
            STAGED_REBOOT_GUARD.as_bytes(),
            Some(0o600),
            &root,
        )?;
    }
    let units = normal_units(binary);
    let vendor = normal_image_units();
    if skillet_core::vendor_units::reconcile(system, files, "normal-reboot", &vendor, &units, None)?
    {
        return Ok(());
    }
    files.ensure_directory(Path::new("/etc/systemd/system"), Some(0o755), &root)?;
    let changed = files.ensure_file(
        &Path::new("/etc/systemd/system").join(NORMAL_UNIT),
        units[0].content.as_bytes(),
        Some(0o644),
        &root,
    )?;
    files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &root)?;
    let receipt = Path::new("/var/lib/skillet/kexec/normal-unit.applied");
    if changed || files.read_file(receipt)?.as_deref() != Some(units[0].content.as_bytes()) {
        system.daemon_reload()?;
        files.ensure_file(receipt, units[0].content.as_bytes(), Some(0o600), &root)?;
    }
    Ok(())
}

fn converge_update_timer<S, F>(system: &S, files: &F, calendar: &str) -> Result<(), Error>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let root = Ownership::named(Some("root"), Some("root"));
    let directory = Path::new(UPDATE_TIMER_DROPIN)
        .parent()
        .ok_or(Error::InvalidExecutable)?;
    files.ensure_directory(directory, Some(0o755), &root)?;
    let definition = format!("[Timer]\nOnBootSec=\nOnUnitActiveSec=\nOnUnitInactiveSec=\nOnCalendar=\nOnCalendar={calendar}\nRandomizedDelaySec=0\nAccuracySec=1min\nPersistent=false\n");
    let changed = files.ensure_file(
        Path::new(UPDATE_TIMER_DROPIN),
        definition.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let receipt = Path::new("/var/lib/skillet/kexec/update-timer.applied");
    if changed || files.read_file(receipt)?.as_deref() != Some(definition.as_bytes()) {
        system.daemon_reload()?;
        system.service_enable("rpm-ostreed-automatic.timer")?;
        system.service_restart("rpm-ostreed-automatic.timer")?;
        files.ensure_directory(Path::new("/var/lib/skillet/kexec"), Some(0o755), &root)?;
        files.ensure_file(receipt, definition.as_bytes(), Some(0o644), &root)?;
    }
    Ok(())
}

fn converge_timers<S: ServiceResource + ?Sized>(system: &S) -> Result<(), Error> {
    for timer in [TIMER, REBOOT_TIMER] {
        system.service_stop(timer)?;
        system.service_disable(timer)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "service/tests.rs"]
mod tests;

//! Guest-side activation with systemd-owned interruption cleanup.
use super::{select_entry, BootEntry};
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::{fs, io, path::Path, process::Command};

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Environment(#[from] std::env::VarError),
    #[error(transparent)]
    Entry(#[from] super::Error),
}

#[derive(clap::Subcommand, Debug, Clone, Copy)]
pub enum Commands {
    /// Supervised activation worker; invoke through the service
    Run,
    /// Clean up a kernel owned by this service invocation
    Cleanup,
    /// Normal firmware reboot, respecting maintenance exclusion and inhibitors
    FirmwareReboot,
    /// Record the outcome of an armed firmware boot trial
    TrialComplete,
    /// Read-only readiness check for update-only kexec activation
    Check,
    /// Activate a staged OS update now, under a transient systemd service
    Now {
        /// Skip shutdown-inhibitor and backup checks
        #[arg(long)]
        force: bool,
    },
    /// Internal worker for the operator-owned transient activation unit
    #[command(hide = true)]
    Supervised {
        /// Skip shutdown-inhibitor and backup checks
        #[arg(long)]
        force: bool,
    },
}

const OWNER: &str = "/run/skillet-kexec-owner";
const UPDATE_ONLY_ENV: &str = "SKILLET_KEXEC_UPDATE_ONLY";
const MANUAL_UNIT: &str = "skillet-kexec-now.service";
const BACKUP_UNITS: &[&str] = &[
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
];

pub fn dispatch(command: Commands) -> Result<(), RuntimeError> {
    dispatch_inner(command)
}

fn checked(program: &str, args: &[&str]) -> Result<(), RuntimeError> {
    if !Command::new(program).args(args).status()?.success() {
        return Err(io::Error::other(format!("{program} failed")).into());
    }
    Ok(())
}

fn armed() -> io::Result<bool> {
    let value = fs::read_to_string("/sys/kernel/kexec_loaded").map_err(|error| {
        io::Error::other(format!(
            "cannot read /sys/kernel/kexec_loaded; verify kernel kexec support: {error}"
        ))
    })?;
    parse_armed(&value)
}

fn parse_armed(value: &str) -> io::Result<bool> {
    match value.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(io::Error::other(
            "kernel reported an invalid kexec-loaded state",
        )),
    }
}

fn update_only_value(value: Option<&str>) -> Result<bool, RuntimeError> {
    match value {
        None | Some("0") => Ok(false),
        Some("1") => Ok(true),
        Some(_) => Err(io::Error::other("invalid SKILLET_KEXEC_UPDATE_ONLY mode").into()),
    }
}

fn update_only_mode() -> Result<bool, RuntimeError> {
    match std::env::var(UPDATE_ONLY_ENV) {
        Ok(value) => update_only_value(Some(&value)),
        Err(std::env::VarError::NotPresent) => update_only_value(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(io::Error::other("invalid SKILLET_KEXEC_UPDATE_ONLY mode").into())
        }
    }
}

fn file_load_enabled(value: &str) -> bool {
    value.trim() == "0"
}

fn ostree_status() -> Result<serde_json::Value, RuntimeError> {
    let output = Command::new("rpm-ostree")
        .args(["status", "--json"])
        .output()
        .map_err(|error| io::Error::other(format!("could not run rpm-ostree status --json: {error}; install rpm-ostree or inspect its service")))?;
    if !output.status.success() {
        return Err(io::Error::other(
            "rpm-ostree status failed; inspect `rpm-ostree status` and wait for any staging operation to finish",
        )
        .into());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| {
        io::Error::other(format!(
            "rpm-ostree returned invalid status data; inspect `rpm-ostree status`: {error}"
        ))
        .into()
    })
}

fn no_trial_or_quarantine() -> Result<(), RuntimeError> {
    for path in [
        super::boot_trial::ENV,
        super::boot_trial::QUARANTINE,
        super::boot_trial::OPT_IN,
    ] {
        if Path::new(path).try_exists()? {
            return Err(io::Error::other(
                format!("update-only kexec is blocked by {path}; inspect the boot-trial state and logs before retrying"),
            )
            .into());
        }
    }
    Ok(())
}

fn safe_version(target: &serde_json::Value) -> String {
    target["version"]
        .as_str()
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 80
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-+_".contains(&byte))
        })
        .unwrap_or("unknown")
        .to_owned()
}

fn inhibitor_blocks_shutdown(inhibitors: &serde_json::Value) -> Result<bool, RuntimeError> {
    let entries = inhibitors
        .as_array()
        .ok_or_else(|| io::Error::other("systemd returned an invalid inhibitor list"))?;
    entries.iter().try_fold(false, |blocked, entry| {
        let what = entry
            .get("what")
            .or_else(|| entry.get("WHAT"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| io::Error::other("systemd inhibitor entry has no resource list"))?;
        let mode = entry
            .get("mode")
            .or_else(|| entry.get("MODE"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| io::Error::other("systemd inhibitor entry has no mode"))?;
        let shutdown = what.split(':').any(|resource| resource == "shutdown");
        Ok(blocked || (shutdown && matches!(mode, "block" | "block-weak")))
    })
}

fn ensure_no_blocking_shutdown_inhibitor() -> Result<(), RuntimeError> {
    let output = Command::new("systemd-inhibit")
        .args(["--list", "--json=short"])
        .output()
        .map_err(|error| io::Error::other(format!(
            "could not inspect shutdown inhibitors; run `systemd-inhibit --list` before retrying: {error}"
        )))?;
    if !output.status.success() {
        return Err(io::Error::other(
            "systemd inhibitor query failed; inspect `systemd-inhibit --list`",
        )
        .into());
    }
    let blocked = serde_json::from_slice(&output.stdout)
        .map_err(RuntimeError::from)
        .and_then(|inhibitors| inhibitor_blocks_shutdown(&inhibitors))
        .map_err(|error| {
            io::Error::other(format!(
                "cannot verify shutdown inhibitors; inspect `systemd-inhibit --list`: {error}"
            ))
        })?;
    if blocked {
        return Err(io::Error::other(
            "shutdown is blocked; run `systemd-inhibit --list` and wait for the blocking task to finish",
        )
        .into());
    }
    Ok(())
}

fn check_update_only_readiness() -> Result<(), RuntimeError> {
    check_readiness(ReadinessPolicy::Strict).map(|_| ())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadinessPolicy {
    Strict,
    Manual,
    Forced,
}

impl ReadinessPolicy {
    const fn check_logins(self) -> bool {
        matches!(self, Self::Strict)
    }

    const fn checks_optional(self) -> bool {
        !matches!(self, Self::Forced)
    }
}

fn check_readiness(policy: ReadinessPolicy) -> Result<serde_json::Value, RuntimeError> {
    let update_only = update_only_mode()?;
    // systemd always supplies INVOCATION_ID to a service. The standalone
    // operator command remains useful without inheriting the unit environment.
    if policy == ReadinessPolicy::Strict
        && std::env::var_os("INVOCATION_ID").is_some()
        && !update_only
    {
        return Err(io::Error::other("update-only mode is not enabled").into());
    }
    let disabled = fs::read_to_string("/proc/sys/kernel/kexec_load_disabled").map_err(|error| {
        io::Error::other(format!(
            "cannot read /proc/sys/kernel/kexec_load_disabled; verify kernel kexec support: {error}"
        ))
    })?;
    if !file_load_enabled(&disabled) {
        return Err(io::Error::other(
            "kernel kexec loading is disabled by /proc/sys/kernel/kexec_load_disabled; review host kernel policy and arrange a normal reboot if policy changes require it",
        )
        .into());
    }
    if armed()? || Path::new(OWNER).try_exists()? {
        return Err(io::Error::other(
            "an existing kernel load or /run/skillet-kexec-owner marker blocks activation; inspect /sys/kernel/kexec_loaded and the owner marker before retrying",
        )
        .into());
    }
    no_trial_or_quarantine()?;
    let status = ostree_status()?;
    let target = eligible_activation_target(&status)?;
    let state = if target["staged"] == true {
        "staged"
    } else {
        "finalized"
    };
    println!(
        "kexec candidate: eligible {state} OSTree update, version {}",
        safe_version(target)
    );
    if policy.check_logins() && defer_for_logged_in_users()? {
        println!("kexec deferred: an interactive login session is active");
        return Err(io::Error::other(
            "an interactive login session blocks activation; inspect `loginctl list-sessions` and log out for scheduled activation, or use `sudo skillet kexec now` when ready for immediate downtime",
        )
        .into());
    }
    if policy.checks_optional() {
        if let Err(error) = ensure_no_blocking_shutdown_inhibitor() {
            println!("kexec deferred: a shutdown inhibitor or inhibitor query blocks activation");
            return Err(error);
        }
        if let Err(error) = ensure_backups_idle() {
            println!("kexec deferred: backup work is not idle");
            return Err(error);
        }
    }
    println!("kexec ready");
    Ok(status)
}

fn eligible_activation_target(
    status: &serde_json::Value,
) -> Result<&serde_json::Value, RuntimeError> {
    let transaction = status.get("transaction").ok_or_else(|| {
        io::Error::other(
            "missing transaction state; inspect `rpm-ostree status --json` before retrying",
        )
    })?;
    if !transaction.is_null() {
        return Err(io::Error::other(
            "an OSTree transaction is active; inspect `rpm-ostree status` and wait for staging to finish",
        )
        .into());
    }
    match super::has_activation_target(status) {
        Ok(true) => (),
        Ok(false) => {
            return Err(io::Error::other(
                "no eligible OSTree update is pending; inspect `rpm-ostree status` and wait for daily staging",
            )
            .into())
        }
        Err(_) => {
            return Err(io::Error::other(
                "rpm-ostree deployment status is invalid or a transaction is active; inspect `rpm-ostree status` and wait for staging to finish",
            )
            .into())
        }
    }
    super::activation_target(status).map_err(|_| {
        io::Error::other(
            "no valid staged or newer default OSTree target is available; inspect `rpm-ostree status` and wait for staging",
        )
        .into()
    })
}

fn backup_unit_blocker(unit: &str, query_succeeded: bool, state: &str) -> Option<String> {
    if query_succeeded && matches!(state.trim(), "inactive" | "failed") {
        None
    } else {
        Some(format!(
            "maintenance deferred: backup unit {unit} is active or could not be verified; inspect `systemctl status {unit}` and retry when idle"
        ))
    }
}

fn validate_systemd_executable(executable: &Path) -> Result<&str, RuntimeError> {
    let value = executable
        .to_str()
        .filter(|value| {
            executable.is_absolute()
                && !executable.components().any(|component| {
                    matches!(
                        component,
                        std::path::Component::CurDir | std::path::Component::ParentDir
                    )
                })
                && !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte))
        })
        .ok_or_else(|| io::Error::other("current executable path is not systemd-safe"))?;
    Ok(value)
}

fn transient_service_command(executable: &Path, force: bool) -> Result<Command, RuntimeError> {
    let executable = validate_systemd_executable(executable)?;
    let mut command = Command::new("systemd-run");
    command.args([
        "--unit=skillet-kexec-now.service",
        "--service-type=exec",
        "--property=DefaultDependencies=no",
        "--property=After=local-fs.target",
        "--property=PrivateMounts=yes",
        "--property=TimeoutStopSec=20s",
        "--property=Restart=no",
        "--property=Environment=SKILLET_KEXEC_UPDATE_ONLY=1",
        "--pipe",
    ]);
    command.arg(format!(
        "--property=RuntimeMaxSec={}",
        super::HANDOFF_TIMEOUT
    ));
    command.arg(format!(
        "--property=ExecStopPost={executable} kexec cleanup"
    ));
    command.args(["--collect", "--wait", "--quiet", "--"]);
    command.args([executable, "kexec", "supervised"]);
    if force {
        command.arg("--force");
    }
    Ok(command)
}

fn handoff_arguments(manual_force: Option<bool>) -> &'static [&'static str] {
    if manual_force.is_some() {
        &["--check-inhibitors=no", "kexec"]
    } else {
        &["--check-inhibitors=yes", "kexec"]
    }
}

fn manual_now(force: bool) -> Result<(), RuntimeError> {
    let _status = check_readiness(if force {
        ReadinessPolicy::Forced
    } else {
        ReadinessPolicy::Manual
    })?;
    let executable = std::env::current_exe()?;
    let mut command = transient_service_command(&executable, force)?;
    let status = command.status().map_err(|error| {
        io::Error::other(format!(
            "could not start systemd-run for {MANUAL_UNIT}; inspect systemd and retry: {error}"
        ))
    })?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "transient kexec activation service failed; inspect `journalctl -u {MANUAL_UNIT}`"
        ))
        .into());
    }
    Ok(())
}

fn defer_for_logged_in_users() -> Result<bool, RuntimeError> {
    let output = Command::new("loginctl")
        .args(["--json=short", "list-sessions"])
        .output()
        .map_err(|error| io::Error::other(format!(
            "could not query interactive logins with loginctl; retry after verifying logind: {error}"
        )))?;
    if !output.status.success() {
        return Err(io::Error::other(
            "loginctl session query failed; verify logind before retrying activation",
        )
        .into());
    }
    let sessions: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let blocking = has_interactive_session(&sessions)?;
    if blocking {
        tracing::info!("OS activation deferred: an interactive login session is active");
    }
    Ok(blocking)
}

fn has_interactive_session(sessions: &serde_json::Value) -> Result<bool, RuntimeError> {
    let sessions = sessions
        .as_array()
        .ok_or_else(|| io::Error::other("loginctl returned an invalid session list"))?;
    sessions.iter().try_fold(false, |blocking, session| {
        let class = session["class"]
            .as_str()
            .ok_or_else(|| io::Error::other("loginctl session has no class"))?;
        Ok(blocking
            || matches!(
                class,
                "user" | "user-early" | "user-incomplete" | "greeter" | "lock-screen"
            ))
    })
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod tests;

fn dispatch_inner(command: Commands) -> Result<(), RuntimeError> {
    if !nix::unistd::Uid::effective().is_root() {
        return Err(io::Error::other("root is required; rerun the same command with sudo").into());
    }
    if matches!(command, Commands::FirmwareReboot) {
        return request_normal_reboot();
    }
    if matches!(command, Commands::TrialComplete) {
        return super::boot_trial::conclude();
    }
    if matches!(command, Commands::Check) {
        return check_update_only_readiness();
    }
    if let Commands::Now { force } = command {
        return manual_now(force);
    }
    let manual_force = match command {
        Commands::Supervised { force } => Some(force),
        _ => None,
    };
    let update_only = manual_force.is_some() || update_only_mode()?;
    let invocation = std::env::var("INVOCATION_ID")?;
    if invocation.len() != 32 || !invocation.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("missing valid service invocation identity").into());
    }
    let identity = format!(
        "{}:{}",
        fs::read_to_string("/proc/sys/kernel/random/boot_id")?.trim(),
        invocation
    );
    if matches!(command, Commands::Cleanup) {
        cleanup(&identity)?;
        return Ok(());
    }
    let checked_status = if let Some(force) = manual_force {
        Some(check_readiness(readiness_policy(force))?)
    } else {
        None
    };
    let status = match checked_status {
        Some(status) => status,
        None => ostree_status()?,
    };
    dispatch_activation_worker(&identity, update_only, manual_force, &status)
}

fn readiness_policy(force: bool) -> ReadinessPolicy {
    if force {
        ReadinessPolicy::Forced
    } else {
        ReadinessPolicy::Manual
    }
}

fn dispatch_activation_worker(
    identity: &str,
    update_only: bool,
    manual_force: Option<bool>,
    status: &serde_json::Value,
) -> Result<(), RuntimeError> {
    if armed()? || Path::new(OWNER).exists() {
        return Err(io::Error::other("preexisting armed kernel or unresolved attempt").into());
    }
    if update_only {
        no_trial_or_quarantine()?;
        if !file_load_enabled(&fs::read_to_string("/proc/sys/kernel/kexec_load_disabled")?) {
            return Err(io::Error::other("kernel kexec loading is disabled").into());
        }
    }
    let action = if update_only {
        super::update_only_action(status).map_err(|_| {
            io::Error::other(
                "rpm-ostree has no eligible staged or newer default target, or a transaction is active; inspect `rpm-ostree status` and wait for staging",
            )
        })?
    } else {
        super::activation_action(status, time::OffsetDateTime::now_utc())?
    };
    match action {
        super::ActivationAction::NormalReboot => {
            tracing::info!("First Sunday staging run; requesting the monthly normal reboot");
            return request_normal_reboot();
        }
        super::ActivationAction::Noop => {
            tracing::info!("No pending deployment; skipping automatic kexec activation");
            return Ok(());
        }
        super::ActivationAction::Kexec => (),
    }
    // Check before finalizing: systemctl refuses kexec while an interactive
    // user session is open. Leaving the update staged lets the next successful
    // automatic staging check retry without stranding a finalized deployment.
    if manual_force.is_none() && defer_for_logged_in_users()? {
        return Ok(());
    }
    if update_only && manual_force.is_none() {
        ensure_no_blocking_shutdown_inhibitor()?;
    }
    start_kexec_handoff(identity, manual_force)
}

fn start_kexec_handoff(identity: &str, manual_force: Option<bool>) -> Result<(), RuntimeError> {
    let _configuration = skillet_core::maintenance::activation().map_err(|error| {
        io::Error::other(format!(
            "activation is blocked by the Skillet maintenance gate; wait for configuration work to finish or reboot if /etc is finalized: {error}"
        ))
    })?;
    if manual_force != Some(true) {
        ensure_backups_idle()?;
    }
    let mut owner = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(OWNER)?;
    owner.write_all(identity.as_bytes())?;
    owner.sync_all()?;
    checked("mount", &["--bind", "/sysroot", "/sysroot"])?;
    checked("mount", &["-o", "remount,bind,rw", "/sysroot"])?;
    let entry = prepare_target(None, None).map_err(|error| {
        io::Error::other(format!(
            "could not prepare the selected signed boot entry; inspect /boot/loader/entries and verify kexec-tools and OSTree state. If /run/skillet-maintenance/finalized exists, use console recovery or a normal reboot: {error}"
        ))
    })?;
    let loaded = Command::new("kexec")
        .args(["-s", "-l"])
        .arg(&entry.kernel)
        .arg(format!("--initrd={}", entry.initrd.display()))
        .arg(format!("--command-line={}", entry.options))
        .status()
        .map_err(|error| {
            io::Error::other(format!(
                "could not execute kexec-tools to load the signed kernel; install or repair kexec-tools and inspect the kexec service journal: {error}"
            ))
        })?;
    if !loaded.success() || !armed()? {
        return Err(io::Error::other(
            "signed kernel load failed after finalization; inspect `journalctl -k -b` and verify the selected kernel signature. Configuration writes are held until reboot. Arrange a supervised normal reboot with console access if the handoff cannot complete",
        )
        .into());
    }
    if let Some(force) = manual_force {
        if !force {
            ensure_no_blocking_shutdown_inhibitor().map_err(|error| {
                io::Error::other(format!(
                    "shutdown inhibitor blocked kexec after target finalization; inspect the inhibitor and use console recovery or a normal reboot if needed: {error}"
                ))
            })?;
        }
        checked("systemctl", handoff_arguments(Some(force))).map_err(|error| {
            io::Error::other(format!(
                "systemctl kexec failed; inspect `journalctl -u {MANUAL_UNIT}` and use console recovery if the deployment was finalized: {error}"
            ))
        })?;
    } else {
        checked("systemctl", handoff_arguments(None)).map_err(|error| {
            io::Error::other(format!(
                "systemctl kexec failed; inspect the kexec service journal and use console recovery if the deployment was finalized: {error}"
            ))
        })?;
    }
    // Remain alive until shutdown. RuntimeMaxSec makes a cancelled handoff
    // fail and invokes independent ExecStopPost cleanup, including on SIGKILL.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn cleanup(identity: &str) -> Result<(), RuntimeError> {
    match fs::read_to_string(OWNER) {
        Ok(owner) if owner == identity => {
            if armed()? {
                checked("kexec", &["-s", "-u"])?;
            }
            if armed()? {
                return Err(io::Error::other("kernel remains armed").into());
            }
            if Path::new("/run/skillet-maintenance/paused").exists() {
                checked("systemctl", &["unmask", "--runtime", "rpm-ostreed.service"])?;
                fs::remove_file("/run/skillet-maintenance/paused")?;
            }
            fs::remove_file(OWNER)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        _ => {
            return Err(
                io::Error::other("kernel ownership differs; manual intervention required").into(),
            )
        }
    }
    Ok(())
}

fn normal_reboot_command() -> Command {
    let mut command = Command::new("systemctl");
    command
        .args(["--check-inhibitors=yes", "reboot"])
        .env("SYSTEMCTL_SKIP_AUTO_KEXEC", "1")
        .env("SYSTEMCTL_SKIP_AUTO_SOFT_REBOOT", "1");
    command
}

fn request_normal_reboot() -> Result<(), RuntimeError> {
    if defer_for_logged_in_users()? {
        return Ok(());
    }
    let _configuration = skillet_core::maintenance::activation()?;
    ensure_backups_idle()?;
    for path in [super::boot_trial::ENV, super::boot_trial::QUARANTINE] {
        if Path::new(path).try_exists()? {
            return Err(
                io::Error::other("a boot trial or quarantine blocks automatic reboot").into(),
            );
        }
    }
    if Path::new(super::boot_trial::OPT_IN).try_exists()? {
        let status = super::boot_trial::status()?;
        if super::has_activation_target(&status)? {
            let target = super::activation_target(&status)?;
            let previous = status["deployments"]
                .as_array()
                .and_then(|items| items.iter().find(|item| item["booted"] == true))
                .ok_or(super::Error::InvalidDeployment)?;
            super::boot_trial::preflight(target)?;
            checked("mount", &["--bind", "/sysroot", "/sysroot"])?;
            checked("mount", &["-o", "remount,bind,rw", "/sysroot"])?;
            let arm_result = (|| {
                prepare_target(Some(target), Some(previous))?;
                super::boot_trial::arm(previous, target)
            })();
            if let Err(error) = arm_result {
                resume_staging()?;
                return Err(error);
            }
        }
    }
    let reboot = normal_reboot_command().status();
    if !reboot.as_ref().is_ok_and(std::process::ExitStatus::success) {
        resume_staging()?;
        reboot?;
        return Err(io::Error::other("systemctl normal reboot failed").into());
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn resume_staging() -> Result<(), RuntimeError> {
    let marker = Path::new("/run/skillet-maintenance/paused");
    if marker.exists() {
        checked("systemctl", &["unmask", "--runtime", "rpm-ostreed.service"])?;
        fs::remove_file(marker)?;
    }
    Ok(())
}

fn ensure_backups_idle() -> Result<(), RuntimeError> {
    for unit in BACKUP_UNITS {
        let output = Command::new("systemctl")
            .args(["show", "--property=ActiveState", "--value", unit])
            .output()
            .map_err(|error| io::Error::other(format!(
                "could not inspect backup unit {unit}; run `systemctl status {unit}` before retrying: {error}"
            )))?;
        let state = String::from_utf8_lossy(&output.stdout);
        if let Some(message) = backup_unit_blocker(unit, output.status.success(), &state) {
            return Err(io::Error::other(message).into());
        }
    }
    Ok(())
}

fn prepare_target(
    expected: Option<&serde_json::Value>,
    previous: Option<&serde_json::Value>,
) -> Result<BootEntry, RuntimeError> {
    let output = Command::new("rpm-ostree")
        .args(["status", "--json"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("rpm-ostree status failed").into());
    }
    let status: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let item = super::activation_target(&status)?.clone();
    if expected.is_some_and(|expected| expected != &item) {
        return Err(io::Error::other("trial candidate changed before finalization").into());
    }
    // Pause the existing staging owner; do not introduce a second updater.
    // The native lock excludes in-flight OSTree mutations while pausing it.
    let native = sysroot_lock()?;
    let fresh = Command::new("rpm-ostree")
        .args(["status", "--json"])
        .output()?;
    if !fresh.status.success() {
        return Err(io::Error::other("fresh status failed").into());
    }
    let fresh: serde_json::Value = serde_json::from_slice(&fresh.stdout)?;
    if super::activation_target(&fresh)? != &item {
        return Err(io::Error::other("deployment changed before staging exclusion").into());
    }
    if previous.is_some_and(|previous| {
        fresh["deployments"][0] != item || &fresh["deployments"][1] != previous
    }) {
        return Err(io::Error::other(
            "boot trial requires the staged candidate followed by the booted fallback",
        )
        .into());
    }
    let enabled = Command::new("systemctl")
        .args(["is-enabled", "rpm-ostreed.service"])
        .output()?;
    if String::from_utf8_lossy(&enabled.stdout).contains("masked") {
        return Err(io::Error::other("staging daemon was already masked").into());
    }
    fs::write("/run/skillet-maintenance/paused", b"owned")?;
    checked("systemctl", &["mask", "--runtime", "rpm-ostreed.service"])?;
    checked("systemctl", &["stop", "rpm-ostreed.service"])?;
    if let Some(previous) = previous {
        super::boot_trial::guard(previous, &item)?;
    }
    drop(native);
    if item["staged"].as_bool() == Some(true) {
        // Retain this gate even on failure: after finalization, further live
        // /etc writes would not reach the finalized deployment. Reboot clears it.
        fs::write("/run/skillet-maintenance/finalized", b"reboot required")?;
        checked("ostree", &["admin", "finalize-staged"])?;
    } else {
        // A previous activation may have finalized the default deployment but
        // failed at the final kexec request. Reuse that selected deployment.
        fs::write("/run/skillet-maintenance/finalized", b"reboot required")?;
    }
    let _native = sysroot_lock()?;
    let checksum = item["checksum"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing checksum"))?;
    let osname = item["osname"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing osname"))?;
    let serial = item["serial"]
        .as_u64()
        .ok_or_else(|| io::Error::other("missing serial"))?;
    if checksum.len() != 64
        || !checksum.bytes().all(|b| b.is_ascii_hexdigit())
        || !osname
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(io::Error::other("invalid deployment identity").into());
    }
    let expected = fs::canonicalize(format!(
        "/sysroot/ostree/deploy/{osname}/deploy/{checksum}.{serial}"
    ))?;
    let boot = fs::canonicalize("/boot")?;
    let mut contents = Vec::new();
    for file in fs::read_dir("/boot/loader/entries")? {
        let file = file?.path();
        if file.extension().is_none_or(|ext| ext != "conf") {
            continue;
        }
        contents.push(fs::read_to_string(file)?);
    }
    let entry = select_entry(
        contents.iter().map(String::as_str),
        Path::new("/boot"),
        &expected,
        |path| fs::canonicalize(path).ok(),
    )?;
    for artifact in [&entry.kernel, &entry.initrd] {
        let path = fs::canonicalize(artifact)?;
        if !path.starts_with(&boot) || !path.is_file() {
            return Err(io::Error::other("invalid boot artifact").into());
        }
    }
    Ok(entry)
}

fn sysroot_lock() -> io::Result<fs::File> {
    use nix::fcntl::{fcntl, FcntlArg};
    use std::os::fd::AsRawFd as _;
    use std::os::unix::fs::MetadataExt as _;
    loop {
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open("/sysroot/ostree/lock")?;
        let lock = nix::libc::flock {
            l_type: nix::libc::F_WRLCK.try_into().map_err(io::Error::other)?,
            l_whence: nix::libc::SEEK_SET.try_into().map_err(io::Error::other)?,
            l_start: 0,
            l_len: 0,
            l_pid: 0,
        };
        fcntl(file.as_raw_fd(), FcntlArg::F_OFD_SETLK(&lock)).map_err(io::Error::from)?;
        if file.metadata()?.nlink() > 0 {
            return Ok(file);
        }
    }
}

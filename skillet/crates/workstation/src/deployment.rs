//! Verified host identity, authoritative image versions and temporary remote apply.
use skillet_cli_common::promotion::{self, BIN_DIR, IMAGE_ANCESTRY, SELECTION, STATE_DIR};
use skillet_vm::{
    artifacts,
    transport::{GuestCommand, GuestTransport},
    Error as VmError,
};
use std::{
    os::{
        linux::net::SocketAddrExt as _,
        unix::net::{SocketAddr, UnixListener},
    },
    path::Path,
    process::Output,
};

#[derive(Debug, thiserror::Error)]
pub enum DeploymentError {
    #[error("unknown deployment host profile")]
    UnknownProfile,
    #[error("SSH connection/authentication failed (exit {code:?}): {diagnostic}\n{agent_hint}")]
    Connection {
        code: Option<i32>,
        diagnostic: String,
        agent_hint: &'static str,
    },
    #[error(
        "could not read /etc/skillet/host on the guest (exit {code:?}); no credentials delivered"
    )]
    IdentityRead { code: Option<i32> },
    #[error("SSH host identity differs from selected host; no credentials delivered")]
    HostMismatch,
    #[error(transparent)]
    Operation(#[from] VmError),
}
type Result<T> = std::result::Result<T, DeploymentError>;

fn ssh_agent_hint(socket: Option<&std::ffi::OsStr>) -> &'static str {
    if socket.is_some_and(|value| !value.is_empty()) {
        include_str!("help/ssh-agent-present.txt")
    } else {
        include_str!("help/ssh-agent-missing.txt")
    }
}

pub fn verify_host(host: &str, guest: &impl GuestTransport) -> Result<()> {
    if skillet_hosts::profile_for_name(host).is_none() {
        return Err(DeploymentError::UnknownProfile);
    }
    let output = guest.execute(
        &GuestCommand {
            program: "cat",
            arguments: &["/etc/skillet/host"],
        },
        None,
    )?;
    if output.status.code() == Some(255) {
        let diagnostic = String::from_utf8_lossy(&output.stderr)
            .chars()
            .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
            .take(1024)
            .collect::<String>();
        return Err(DeploymentError::Connection {
            code: output.status.code(),
            diagnostic: diagnostic.trim().into(),
            agent_hint: ssh_agent_hint(std::env::var_os("SSH_AUTH_SOCK").as_deref()),
        });
    }
    if !output.status.success() {
        return Err(DeploymentError::IdentityRead {
            code: output.status.code(),
        });
    }
    if std::str::from_utf8(&output.stdout).ok().map(str::trim) != Some(host) {
        return Err(DeploymentError::HostMismatch);
    }
    Ok(())
}

#[derive(Debug)]
pub struct Report {
    pub generic_version: String,
    pub host_version: String,
}

const APPLY_LOCK: &str = "/run/skillet-remote-apply.lock";
const OWNER: &str = "/run/skillet-remote-apply.lock/owner";
const MOTD_DIR: &str = "/run/motd.d";
const RUNNER_MOTD: &str = "/run/motd.d/31-skillet-temporary.motd";
const PENDING_MOTD: &str = "/run/motd.d/.skillet-temporary.pending";

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct LockOwner {
    boot_id: String,
    pid_namespace: u64,
    network_namespace: u64,
    pid: u32,
    start_time: u64,
}

impl LockOwner {
    fn current() -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt as _;
        let boot_id = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
        let stat = std::fs::read_to_string("/proc/self/stat")?;
        let start_time = process_start_time(&stat)
            .ok_or_else(|| std::io::Error::other("could not read workstation process identity"))?;
        Ok(Self {
            boot_id: boot_id.trim().into(),
            pid_namespace: std::fs::metadata("/proc/self/ns/pid")?.ino(),
            network_namespace: std::fs::metadata("/proc/self/ns/net")?.ino(),
            pid: std::process::id(),
            start_time,
        })
    }

    fn exited(&self, current: &Self) -> Option<bool> {
        if self.boot_id != current.boot_id
            || self.pid_namespace != current.pid_namespace
            || self.network_namespace != current.network_namespace
            || self.pid == 0
            || self.start_time == 0
        {
            return None;
        }
        match std::fs::read_to_string(format!("/proc/{}/stat", self.pid)) {
            Ok(stat) => process_start_time(&stat).map(|start| start != self.start_time),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let pid = i32::try_from(self.pid).ok()?;
                (nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None)
                    == Err(nix::errno::Errno::ESRCH))
                .then_some(true)
            }
            Err(_) => None,
        }
    }
}

fn process_start_time(stat: &str) -> Option<u64> {
    // comm (field 2) can contain spaces and parentheses. Field 3 follows its final ')'.
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

fn acquire_apply_lock(guest: &impl GuestTransport, force: bool) -> Result<()> {
    let pending = privileged_output(
        guest,
        &["test", "-e", skillet_cli_common::update_guard::JOURNAL],
    )?;
    match pending.status.code() {
        Some(1) => {
            let link = privileged_output(
                guest,
                &["test", "-L", skillet_cli_common::update_guard::JOURNAL],
            )?;
            if link.status.code() != Some(1) {
                return Err(VmError::Invalid("unsafe release update journal path".into()).into());
            }
            acquire_apply_lock_inner(guest, force)
        }
        Some(0) => {
            Err(VmError::Invalid("release activation needs explicit update recovery".into()).into())
        }
        _ => Err(VmError::Invalid("cannot inspect release update state".into()).into()),
    }
}

fn acquire_apply_lock_inner(guest: &impl GuestTransport, force: bool) -> Result<()> {
    let owner = LockOwner::current().map_err(VmError::from)?;
    let claim = || run_sudo(guest, &["mkdir", "-m", "0700", APPLY_LOCK], None);
    if let Err(error) = claim() {
        if privileged_output(guest, &["test", "-d", APPLY_LOCK])?
            .status
            .code()
            != Some(0)
        {
            return Err(error);
        }
        if !force {
            require_exited_owner(guest, &owner)?;
            inspect_orphaned_overrides(guest)?;
            return Err(VmError::Invalid(
                "remote apply lock is stale; rerun the same command with --force to recover it"
                    .into(),
            )
            .into());
        }
        // Only contenders in this boot, PID and network namespace can verify
        // the same owner. An abstract socket serializes their check-and-remove
        // operation and is automatically released if a contender exits.
        let recovery_address = SocketAddr::from_abstract_name(b"skillet-remote-apply-recovery")
            .map_err(VmError::from)?;
        let _recovery = UnixListener::bind_addr(&recovery_address).map_err(|error| {
            VmError::Invalid(format!(
                "cannot reserve local remote-apply recovery: {error}"
            ))
        })?;
        require_exited_owner(guest, &owner)?;
        cleanup_orphaned_overrides(guest)?;
        release_apply_lock(guest)?;
        claim()?;
    }
    let payload = serde_json::to_vec(&owner)
        .map_err(|error| VmError::Invalid(format!("encoding remote apply owner: {error}")))?;
    if let Err(error) = run_sudo(guest, &["tee", OWNER], Some(&payload)) {
        release_apply_lock(guest).map_err(|cleanup| {
            VmError::Invalid(format!(
                "writing apply owner failed ({error}); releasing the lock failed ({cleanup})"
            ))
        })?;
        return Err(error);
    }
    Ok(())
}

fn require_exited_owner(guest: &impl GuestTransport, current: &LockOwner) -> Result<()> {
    let metadata = privileged_output(guest, &["cat", OWNER])?;
    let owner = metadata
        .status
        .success()
        .then(|| serde_json::from_slice::<LockOwner>(&metadata.stdout).ok())
        .flatten();
    match owner.and_then(|owner| owner.exited(current)) {
        Some(true) => require_no_guest_apply(guest, current),
        Some(false) => Err(VmError::Invalid(
            "another remote apply is running; wait for it to finish".into(),
        ).into()),
        None => Err(VmError::Invalid(
            "remote apply lock owner cannot be verified from this workstation session; recovery requires manual inspection".into(),
        ).into()),
    }
}

fn require_no_guest_apply(guest: &impl GuestTransport, current: &LockOwner) -> Result<()> {
    let jobs = run_sudo(
        guest,
        &["systemctl", "list-jobs", "--no-legend", "--no-pager"],
        None,
    )?;
    let jobs = std::str::from_utf8(&jobs)
        .map_err(|_| VmError::Invalid("invalid guest job listing".into()))?;
    let processes = run_sudo(guest, &["ps", "-ewwo", "pid=,args="], None)?;
    let processes = std::str::from_utf8(&processes)
        .map_err(|_| VmError::Invalid("invalid guest process listing".into()))?;
    if jobs.lines().any(|line| {
        line.split_whitespace()
            .nth(1)
            .is_some_and(|unit| crate::host_apply::temporary_arguments(unit).is_some())
    }) {
        return Err(VmError::Invalid(
            "a guest apply or credential operation is still running; recovery refused".into(),
        )
        .into());
    }
    for line in processes.lines() {
        let Some((pid, command)) = line.trim().split_once(char::is_whitespace) else {
            if line.trim().is_empty() {
                continue;
            }
            return Err(VmError::Invalid("invalid guest process listing".into()).into());
        };
        let pid = pid
            .parse::<u32>()
            .map_err(|_| VmError::Invalid("invalid guest process listing".into()))?;
        if guest_process_is_writer(command)
            && (pid != current.pid || !guest_process_matches_current(guest, pid, current)?)
        {
            return Err(VmError::Invalid(
                "a guest apply or credential operation is still running; recovery refused".into(),
            )
            .into());
        }
    }
    Ok(())
}

fn guest_process_matches_current(
    guest: &impl GuestTransport,
    pid: u32,
    current: &LockOwner,
) -> Result<bool> {
    let boot_id = run_sudo(guest, &["cat", "/proc/sys/kernel/random/boot_id"], None)?;
    let process = format!("/proc/{pid}");
    let pid_namespace = run_sudo(
        guest,
        &["stat", "-Lc", "%i", &format!("{process}/ns/pid")],
        None,
    )?;
    let network_namespace = run_sudo(
        guest,
        &["stat", "-Lc", "%i", &format!("{process}/ns/net")],
        None,
    )?;
    let stat = run_sudo(guest, &["cat", &format!("{process}/stat")], None)?;
    Ok(
        std::str::from_utf8(&boot_id).is_ok_and(|value| value.trim() == current.boot_id)
            && std::str::from_utf8(&pid_namespace)
                .ok()
                .and_then(|value| value.trim().parse::<u64>().ok())
                == Some(current.pid_namespace)
            && std::str::from_utf8(&network_namespace)
                .ok()
                .and_then(|value| value.trim().parse::<u64>().ok())
                == Some(current.network_namespace)
            && std::str::from_utf8(&stat).ok().and_then(process_start_time)
                == Some(current.start_time),
    )
}

fn guest_process_is_writer(command: &str) -> bool {
    let mut fields = command.split_whitespace();
    let Some(binary) = fields.next() else {
        return false;
    };
    let name = Path::new(binary)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let arguments = fields.collect::<Vec<_>>();

    if let Some(token) = name.strip_prefix(".skillet-remote-apply-") {
        let is_tailnet_ui_server =
            promotion::valid_hex(token, 32) && arguments.as_slice() == ["tailnet-ui", "serve"];
        return !is_tailnet_ui_server;
    }

    let is_skillet = name == "skillet" || name.starts_with("skillet-");
    is_skillet
        && (arguments.contains(&"apply")
            || arguments.contains(&"credential")
            || arguments.contains(&"credential-batch"))
}

fn release_apply_lock(guest: &impl GuestTransport) -> Result<()> {
    run_sudo(
        guest,
        &["rm", "-f", "--", RUNNER_MOTD, PENDING_MOTD, OWNER],
        None,
    )?;
    run_sudo(guest, &["rmdir", APPLY_LOCK], None)?;
    Ok(())
}

fn privileged_output(guest: &impl GuestTransport, arguments: &[&str]) -> Result<Output> {
    let mut command = vec!["-n"];
    command.extend_from_slice(arguments);
    Ok(guest.execute(
        &GuestCommand {
            program: "/usr/bin/sudo",
            arguments: &command,
        },
        None,
    )?)
}

/// Reserve the same transaction lock when using the installed image executable.
pub fn prepare_image_apply(guest: &impl GuestTransport, force: bool) -> Result<()> {
    acquire_apply_lock(guest, force)?;
    if let Err(error) = cleanup_orphaned_overrides(guest) {
        finish_image_apply(guest)?;
        return Err(error);
    }
    Ok(())
}

/// Release an acquired image-only apply lock.
pub fn finish_image_apply(guest: &impl GuestTransport) -> Result<()> {
    release_apply_lock(guest)
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemporaryRunner {
    host: String,
    path: String,
    upload: String,
    token: String,
    generic_version: String,
    promotion: Option<Promotion>,
}

impl TemporaryRunner {
    pub(crate) fn host(&self) -> &str {
        &self.host
    }
    pub fn promotion_pending(&self) -> bool {
        self.promotion.is_some()
    }
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn version(&self) -> &str {
        &self.generic_version
    }
}

/// Build and stage the generic CLI for one remote apply transaction. The
/// staged file uses the image executable label and never replaces the
/// authoritative `/usr/bin/skillet` path.
pub fn stage_temporary_runner(
    host: &str,
    workspace: &Path,
    guest: &impl GuestTransport,
    force: bool,
) -> Result<TemporaryRunner> {
    stage_apply_runner(host, workspace, guest, force, false)
}

pub fn stage_apply_runner(
    host: &str,
    workspace: &Path,
    guest: &impl GuestTransport,
    force: bool,
    promote: bool,
) -> Result<TemporaryRunner> {
    verify_host(host, guest)?;
    let target = match run_checked(guest, "uname", &["-m"], None)?.as_slice() {
        b"x86_64\n" => "x86_64-unknown-linux-musl",
        b"aarch64\n" => "aarch64-unknown-linux-musl",
        _ => return Err(VmError::Invalid("unsupported Skillet guest architecture".into()).into()),
    };
    let revision = if promote {
        promotion_revision(workspace, guest)?
    } else {
        None
    };
    let caller = format!("skillet-{host}");
    let mut packages = vec!["skillet"];
    if revision.is_some() {
        packages.push(&caller);
    }
    let built = artifacts::build(&artifacts::BuildRequest {
        workspace,
        packages: &packages,
        target,
        profile: "release",
    })?;
    let binary = built
        .get("skillet")
        .ok_or_else(|| VmError::Invalid("missing generic apply artifact".into()))?;
    if let Some(revision) = &revision {
        if clean_revision(workspace)? != *revision {
            return Err(VmError::Invalid(
                "workstation source changed during the promotion build".into(),
            )
            .into());
        }
    }
    stage_prebuilt_runner(
        host,
        guest,
        force,
        binary,
        built.get(&caller).map(std::path::PathBuf::as_path),
        revision,
    )
}

/// Stage a caller-verified release through the same deployment owner as remote apply.
/// Provenance verification must complete before calling this entry point.
pub fn stage_prebuilt_runner(
    host: &str,
    guest: &impl GuestTransport,
    force: bool,
    binary: &Path,
    caller_binary: Option<&Path>,
    revision: Option<String>,
) -> Result<TemporaryRunner> {
    stage_release_runner(host, guest, force, binary, caller_binary, revision, &|_| {
        Ok(())
    })
}

/// Record ownership under the shared lock before a release mutates staging paths.
pub fn stage_release_runner(
    host: &str,
    guest: &impl GuestTransport,
    force: bool,
    binary: &Path,
    caller_binary: Option<&Path>,
    revision: Option<String>,
    record: &impl Fn(&TemporaryRunner) -> Result<()>,
) -> Result<TemporaryRunner> {
    verify_host(host, guest)?;
    if revision
        .as_ref()
        .is_some_and(|value| !promotion::valid_hex(value, 40))
    {
        return Err(VmError::Invalid("invalid release source revision".into()).into());
    }
    let token = uuid::Uuid::new_v4().simple().to_string();
    let mut runner = TemporaryRunner {
        host: host.into(),
        path: format!("/var/usrlocal/bin/.skillet-remote-apply-{token}"),
        upload: format!("/var/tmp/skillet-remote-apply-{token}.upload"),
        token,
        generic_version: String::new(),
        promotion: None,
    };
    acquire_apply_lock(guest, force)?;
    let staged = (|| {
        record(&runner)?;
        cleanup_orphaned_overrides(guest)?;
        stage_one(guest, binary, &runner.upload, &runner.path)?;
        runner.generic_version = staged_version(guest, binary, &runner.path)?;
        if let Some(revision) = revision {
            let caller_binary = caller_binary
                .ok_or_else(|| VmError::Invalid("missing host promotion artifact".into()))?;
            stage_promotion(guest, &mut runner, binary, caller_binary, revision)?;
        }
        publish_runner_motd(guest, &runner.generic_version)
    })();
    if let Err(error) = staged {
        let cleanup = (|| {
            if let Some(promotion) = &runner.promotion {
                discard_promotion(guest, host, &promotion.generation)?;
            }
            run_sudo(guest, &["rm", "-f", &runner.path, &runner.upload], None)?;
            release_apply_lock(guest)
        })();
        if let Err(cleanup_error) = cleanup {
            return Err(VmError::Invalid(format!(
                "temporary runner staging failed ({error}); cleanup also failed ({cleanup_error})"
            ))
            .into());
        }
        return Err(error);
    }
    Ok(runner)
}

fn override_unit(path: &str) -> Option<&str> {
    let (directory, filename) = path.strip_prefix("/run/systemd/system/")?.split_once('/')?;
    let unit = directory.strip_suffix(".d")?;
    let token = filename
        .strip_prefix("zzzz-skillet-remote-apply-")?
        .strip_suffix(".conf")?;
    (unit.starts_with("skillet-")
        && unit.ends_with(".service")
        && unit
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        && token.len() == 32
        && token.bytes().all(|byte| byte.is_ascii_hexdigit()))
    .then_some(unit)
}

fn inspect_orphaned_overrides(guest: &impl GuestTransport) -> Result<Vec<String>> {
    let output = run_sudo(
        guest,
        &[
            "find",
            "/run/systemd/system",
            "-mindepth",
            "2",
            "-maxdepth",
            "2",
            "-type",
            "f",
            "-name",
            "zzzz-skillet-remote-apply-*.conf",
            "-print0",
        ],
        None,
    )?;
    let paths = std::str::from_utf8(&output)
        .map_err(|_| VmError::Invalid("invalid runtime apply override listing".into()))?;
    let mut found = Vec::new();
    for path in paths.split_terminator('\0') {
        let Some(unit) = override_unit(path) else {
            return Err(VmError::Invalid("unexpected runtime apply override path".into()).into());
        };
        let state = run_sudo(
            guest,
            &[
                "systemctl",
                "show",
                "--property=ActiveState",
                "--property=Job",
                "--value",
                unit,
            ],
            None,
        )?;
        let state = std::str::from_utf8(&state).unwrap_or_default();
        // Job is zero for an idle unit (some systemd releases omit the line).
        if !state
            .lines()
            .any(|line| matches!(line, "inactive" | "failed"))
            || state
                .lines()
                .any(|line| !matches!(line, "inactive" | "failed" | "0" | ""))
        {
            return Err(VmError::Invalid(format!(
                "runtime apply override for {unit} may still be in use"
            ))
            .into());
        }
        found.push(path.to_owned());
    }
    Ok(found)
}

fn cleanup_orphaned_overrides(guest: &impl GuestTransport) -> Result<()> {
    let paths = inspect_orphaned_overrides(guest)?;
    if !paths.is_empty() {
        let mut remove = vec!["rm", "-f", "--"];
        remove.extend(paths.iter().map(String::as_str));
        run_sudo(guest, &remove, None)?;
        run_sudo(guest, &["systemctl", "daemon-reload"], None)?;
    }
    Ok(())
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Promotion {
    revision: String,
    generation: String,
}
impl Promotion {
    fn directory(&self) -> String {
        format!("{BIN_DIR}/.skillet-promotion-{}", self.generation)
    }
}

fn stage_promotion(
    guest: &impl GuestTransport,
    runner: &mut TemporaryRunner,
    binary: &Path,
    caller_binary: &Path,
    revision: String,
) -> Result<()> {
    let caller = format!("skillet-{}", runner.host);
    let version = runner
        .generic_version
        .strip_prefix("skillet ")
        .filter(|version| version.ends_with(&format!("+git.{}", &revision[..12])))
        .ok_or_else(|| {
            VmError::Invalid(
                "promotion needs a matching clean build; use --no-promote for a temporary apply"
                    .into(),
            )
        })?;
    let caller_version = format!("{caller} {version}");
    let ancestry = run_sudo(guest, &[&runner.path, "--image-build-ancestry"], None)?;
    if ancestry.split(|&byte| byte == b'\n').next() != Some(revision.as_bytes()) {
        return Err(
            VmError::Invalid("staged binary reports an unexpected full revision".into()).into(),
        );
    }
    let promotion = Promotion {
        revision,
        generation: runner.token.clone(),
    };
    let directory = promotion.directory();
    run_sudo(
        guest,
        &[
            "install", "-d", "-o", "0", "-g", "0", "-m", "0755", STATE_DIR,
        ],
        None,
    )?;
    run_sudo(guest, &["restorecon", "-F", STATE_DIR], None)?;
    run_sudo(guest, &["mkdir", "-m", "0755", &directory], None)?;
    runner.promotion = Some(promotion);
    let generic_path = format!("{directory}/skillet");
    let caller_path = format!("{directory}/{caller}");
    run_sudo(
        guest,
        &[
            "install",
            "-o",
            "0",
            "-g",
            "0",
            "-m",
            "0755",
            &runner.path,
            &generic_path,
        ],
        None,
    )?;
    stage_one(guest, caller_binary, &runner.upload, &caller_path)?;
    run_sudo(guest, &["chmod", "0755", &caller_path], None)?;
    run_sudo(guest, &["restorecon", "-RF", &directory], None)?;
    verify_staged(guest, binary, &generic_path, &runner.generic_version)?;
    verify_staged(guest, caller_binary, &caller_path, &caller_version)?;
    run_sudo(
        guest,
        &["sync", &generic_path, &caller_path, &directory, BIN_DIR],
        None,
    )?;
    Ok(())
}

fn clean_revision(workspace: &Path) -> Result<String> {
    let git = |args: &[&str]| -> Result<String> {
        let output = std::process::Command::new("git")
            .current_dir(workspace)
            .args(args)
            .output()
            .map_err(VmError::from)?;
        if !output.status.success() {
            return Err(VmError::Invalid("could not read promotion source revision".into()).into());
        }
        String::from_utf8(output.stdout)
            .map_err(|_| VmError::Invalid("invalid Git output".into()).into())
    };
    if !git(&["status", "--porcelain", "--untracked-files=normal"])?.is_empty() {
        return Err(VmError::Invalid(
            "promotion requires a clean checkout; use --no-promote for a temporary apply".into(),
        )
        .into());
    }
    let revision = git(&["rev-parse", "HEAD"])?.trim().to_owned();
    if !promotion::valid_hex(&revision, 40) {
        return Err(VmError::Invalid("promotion requires a full Git commit".into()).into());
    }
    Ok(revision)
}

fn promotion_revision(workspace: &Path, guest: &impl GuestTransport) -> Result<Option<String>> {
    let output = guest.execute(
        &GuestCommand {
            program: "test",
            arguments: &["-f", IMAGE_ANCESTRY],
        },
        None,
    )?;
    match output.status.code() {
        Some(1) => {
            tracing::warn!("Image lacks persistent promotion support; using a temporary runner");
            return Ok(None);
        }
        Some(0) => {}
        _ => return Err(VmError::Invalid("could not check image promotion support".into()).into()),
    }
    let ancestry = run_checked(guest, "cat", &[IMAGE_ANCESTRY], None)?;
    let ancestry = std::str::from_utf8(&ancestry)
        .map_err(|_| VmError::Invalid("invalid image ancestry".into()))?;
    if ancestry
        .lines()
        .next()
        .is_none_or(|commit| !promotion::valid_hex(commit, 40))
    {
        return Err(VmError::Invalid("invalid image ancestry".into()).into());
    }
    let revision = clean_revision(workspace)?;
    if promotion::contains_revision(ancestry, &revision) {
        tracing::info!("The booted image already includes the workstation revision");
        return Ok(None);
    }
    Ok(Some(revision))
}

fn discard_promotion(guest: &impl GuestTransport, host: &str, generation: &str) -> Result<()> {
    run_sudo(
        guest,
        &[
            "rm",
            "-f",
            "--",
            &format!("{STATE_DIR}/pending-{generation}"),
        ],
        None,
    )?;
    let directory = format!("{BIN_DIR}/.skillet-promotion-{generation}");
    run_sudo(
        guest,
        &[
            "rm",
            "-f",
            "--",
            &format!("{directory}/skillet"),
            &format!("{directory}/skillet-{host}"),
        ],
        None,
    )?;
    let exists = privileged_output(guest, &["test", "-e", &directory])?;
    match exists.status.code() {
        Some(0) => {
            run_sudo(guest, &["rmdir", "--", &directory], None)?;
        }
        Some(1) => {}
        _ => {
            return Err(
                VmError::Invalid("cannot inspect promotion cleanup directory".into()).into(),
            )
        }
    }
    Ok(())
}

pub fn selected_generation(guest: &impl GuestTransport) -> Result<Option<String>> {
    let exists = privileged_output(guest, &["test", "-f", SELECTION])?;
    if exists.status.code() == Some(1) {
        return Ok(None);
    }
    if !exists.status.success() {
        return Err(VmError::Invalid("could not inspect the current promotion".into()).into());
    }
    let bytes = run_sudo(guest, &["cat", SELECTION], None)?;
    let selection = std::str::from_utf8(&bytes)
        .map_err(|_| VmError::Invalid("invalid current promotion".into()))?;
    let (_, generation, _) = promotion::parse_selection(selection)
        .ok_or_else(|| VmError::Invalid("invalid current promotion".into()))?;
    Ok(Some(generation.to_owned()))
}

pub fn select_promotion(runner: &mut TemporaryRunner, guest: &impl GuestTransport) -> Result<bool> {
    let Some(promotion) = runner.promotion.as_ref() else {
        return Ok(false);
    };
    let old = selected_generation(guest)?;
    let pending = format!("{STATE_DIR}/pending-{}", promotion.generation);
    let payload = format!(
        "{} {} {}\n",
        promotion.revision, promotion.generation, runner.host
    );
    run_sudo(guest, &["tee", &pending], Some(payload.as_bytes()))?;
    run_sudo(guest, &["chmod", "0644", &pending], None)?;
    run_sudo(guest, &["restorecon", "-F", &pending], None)?;
    run_sudo(guest, &["sync", &pending], None)?;
    // A disconnected SSH session can hide a successful rename. Keep the pair
    // intact once publication has been attempted, even on an ambiguous error.
    runner.promotion.take();
    run_sudo(guest, &["mv", "-T", "--", &pending, SELECTION], None)?;
    run_sudo(guest, &["sync", STATE_DIR], None)?;
    if let Some(old) = old.filter(|old| old != &runner.token) {
        discard_promotion(guest, &runner.host, &old)?;
    }
    Ok(true)
}

pub fn rollback_promotion(host: &str, guest: &impl GuestTransport, force: bool) -> Result<()> {
    acquire_apply_lock(guest, force)?;
    let result = (|| {
        let old = selected_generation(guest);
        if matches!(old, Ok(None)) {
            return Ok(());
        }
        run_sudo(guest, &["rm", "-f", "--", SELECTION], None)?;
        run_sudo(guest, &["sync", STATE_DIR], None)?;
        match old {
            Ok(Some(old)) => discard_promotion(guest, host, &old)?,
            Ok(None) => {}
            Err(_) => {
                tracing::warn!("Rolled back the selection and retained unverified promotion files");
            }
        }
        Ok(())
    })();
    let cleanup = release_apply_lock(guest);
    result.and(cleanup)
}

fn stage_one(guest: &impl GuestTransport, binary: &Path, upload: &str, path: &str) -> Result<()> {
    guest.upload(binary, upload)?;
    run_sudo(
        guest,
        &["install", "-o", "0", "-g", "0", "-m", "0700", upload, path],
        None,
    )?;
    run_sudo(guest, &["restorecon", "-F", path], None)?;
    run_checked(guest, "rm", &["-f", upload], None)?;
    Ok(())
}

fn verify_staged(
    guest: &impl GuestTransport,
    binary: &Path,
    path: &str,
    expected_version: &str,
) -> Result<()> {
    if staged_version(guest, binary, path)? != expected_version {
        return Err(VmError::Invalid("staged binary reports an unexpected version".into()).into());
    }
    Ok(())
}

fn staged_version(guest: &impl GuestTransport, binary: &Path, path: &str) -> Result<String> {
    let expected_hash = skillet_vm::delivery::sha256(binary)?;
    let hash = run_sudo(guest, &["sha256sum", path], None)?;
    let actual_hash = std::str::from_utf8(&hash)
        .ok()
        .and_then(|output| output.split_whitespace().next())
        .unwrap_or_default();
    if actual_hash != expected_hash {
        return Err(
            VmError::Invalid("temporary apply binary failed hash verification".into()).into(),
        );
    }
    let version = run_sudo(guest, &[path, "--version"], None)?;
    Ok(artifacts::version_text(&version)?)
}

fn publish_runner_motd(guest: &impl GuestTransport, version: &str) -> Result<()> {
    let message = format!("Temporary Skillet apply runner: {version}\n");
    run_sudo(guest, &["mkdir", "-p", MOTD_DIR], None)?;
    run_sudo(guest, &["tee", PENDING_MOTD], Some(message.as_bytes()))?;
    run_sudo(guest, &["chmod", "0644", PENDING_MOTD], None)?;
    run_sudo(guest, &["mv", "-T", PENDING_MOTD, RUNNER_MOTD], None)?;
    Ok(())
}

/// Remove the unique apply artifact and release the host-wide runtime lock.
pub fn cleanup_temporary_runner(
    runner: &TemporaryRunner,
    guest: &impl GuestTransport,
) -> Result<()> {
    let profile = skillet_hosts::profile_for_name(&runner.host)
        .ok_or_else(|| VmError::Invalid("temporary apply host profile disappeared".into()))?;
    let units = crate::host_apply::steps(&profile)
        .map_err(|error| VmError::Invalid(error.to_string()))?
        .into_iter()
        .filter_map(|step| {
            if let crate::host_apply::Step::Activate(unit) = step {
                Some(unit)
            } else {
                None
            }
        })
        .flat_map(|unit| {
            std::iter::once(unit).chain(
                crate::host_apply::temporary_dependency(unit).map(|(dependency, _)| dependency),
            )
        });
    let dropins = units
        .map(|unit| {
            format!(
                "/run/systemd/system/{unit}.d/zzzz-skillet-remote-apply-{}.conf",
                runner.token,
            )
        })
        .collect::<Vec<_>>();
    // Remove exact token-bound paths in one operation. Do not create absent
    // override directories just to remove them; empty /run parents are harmless.
    let mut remove = vec!["rm", "-f"];
    remove.extend(dropins.iter().map(String::as_str));
    run_sudo(guest, &remove, None)?;
    run_sudo(guest, &["systemctl", "daemon-reload"], None)?;
    run_sudo(guest, &["rm", "-f", &runner.path, &runner.upload], None)?;
    if let Some(promotion) = &runner.promotion {
        discard_promotion(guest, &runner.host, &promotion.generation)?;
    }
    release_apply_lock(guest)?;
    Ok(())
}

/// Override only one apply transaction's executable, then remove the runtime
/// drop-in even when unit activation fails. The unit's persistent default stays
/// pointed at its `/usr/bin` image binary.
pub fn activate_with_runner(
    guest: &impl GuestTransport,
    unit: &str,
    binary: &str,
    token: &str,
    arguments: &[&str],
) -> Result<()> {
    let expected_binary = format!("/var/usrlocal/bin/.skillet-remote-apply-{token}");
    if binary != expected_binary
        || !token.bytes().all(|byte| byte.is_ascii_hexdigit())
        || token.len() != 32
    {
        return Err(VmError::Invalid("invalid temporary apply unit or executable".into()).into());
    }
    let activate = || {
        skillet_vm::temporary_override::with_exec_start(
            guest,
            unit,
            token,
            binary,
            arguments,
            || crate::host_apply::activate(guest, unit),
        )
    };
    let activate_dependencies = || {
        if let Some((dependency, dependency_arguments)) =
            crate::host_apply::temporary_dependency(unit)
        {
            skillet_vm::temporary_override::with_deferred_exec_start(
                guest,
                dependency,
                token,
                binary,
                dependency_arguments,
                activate,
            )
        } else {
            activate()
        }
    };
    if unit == "skillet-apply.service" {
        activate_dependencies()
    } else {
        // Requires= can rerun the base oneshot while starting an application.
        // Its unit/credential declarations must come from this same executable.
        skillet_vm::temporary_override::with_exec_start(
            guest,
            "skillet-apply.service",
            token,
            binary,
            &[
                "apply",
                "--host-file",
                "/etc/skillet/host",
                "--phase",
                "base",
            ],
            activate_dependencies,
        )
    }
    .map_err(Into::into)
}

fn run_sudo(
    guest: &impl GuestTransport,
    arguments: &[&str],
    input: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let mut command = vec!["-n"];
    command.extend_from_slice(arguments);
    run_checked(guest, "/usr/bin/sudo", &command, input)
}

fn run_checked(
    guest: &impl GuestTransport,
    program: &str,
    arguments: &[&str],
    input: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let output: Output = guest.execute(&GuestCommand { program, arguments }, input)?;
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr)
            .chars()
            .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
            .take(1024)
            .collect::<String>();
        return Err(VmError::Invalid(format!(
            "remote operation {program} failed: {}",
            diagnostic.trim()
        ))
        .into());
    }
    Ok(output.stdout)
}

/// Inspect authoritative image-owned versions without changing the guest.
pub fn installed_versions(host: &str, guest: &impl GuestTransport) -> Result<Report> {
    if skillet_hosts::profile_for_name(host).is_none() {
        return Err(DeploymentError::UnknownProfile);
    }
    let read = |path: &str| -> Result<String> {
        // The image launcher consults root-only promotion state, even for --version.
        let output = run_sudo(guest, &[path, "--version"], None)?;
        Ok(artifacts::version_text(&output)?)
    };
    Ok(Report {
        generic_version: read("/usr/bin/skillet")?,
        host_version: read(&format!("/usr/bin/skillet-{host}"))?,
    })
}

#[cfg(test)]
#[path = "deployment_tests.rs"]
mod tests;

/// Re-enter a journaled transaction after validating its root-owned staged pair.
pub fn resume_release_runner(
    runner: &TemporaryRunner,
    generic_hash: &str,
    host_hash: &str,
    guest: &impl GuestTransport,
    completed: bool,
) -> Result<()> {
    if !promotion::valid_hex(&runner.token, 32)
        || runner.path != format!("/var/usrlocal/bin/.skillet-remote-apply-{}", runner.token)
        || runner.upload != format!("/var/tmp/skillet-remote-apply-{}.upload", runner.token)
        || skillet_hosts::profile_for_name(&runner.host).is_none()
    {
        return Err(VmError::Invalid("invalid release recovery receipt".into()).into());
    }
    if let Some(pair) = &runner.promotion {
        if pair.generation != runner.token || !promotion::valid_hex(&pair.revision, 40) {
            return Err(VmError::Invalid("invalid promotion recovery receipt".into()).into());
        }
        for (path, hash) in [
            (&runner.path, generic_hash),
            (&format!("{}/skillet", pair.directory()), generic_hash),
            (
                &format!("{}/skillet-{}", pair.directory(), runner.host),
                host_hash,
            ),
        ] {
            if completed {
                continue;
            }
            if !promotion::valid_hex(hash, 64) {
                return Err(VmError::Invalid("invalid recovery hash".into()).into());
            }
            let output = run_sudo(guest, &["sha256sum", path], None)?;
            if std::str::from_utf8(&output)
                .ok()
                .and_then(|s| s.split_whitespace().next())
                != Some(hash)
            {
                return Err(VmError::Invalid("release recovery binary changed".into()).into());
            }
        }
    }
    verify_host(&runner.host, guest)?;
    acquire_apply_lock_inner(guest, true)?;
    if let Err(error) = cleanup_orphaned_overrides(guest) {
        release_apply_lock(guest)?;
        return Err(error);
    }
    Ok(())
}

/// Abandon only a transaction interrupted before activation began.
pub fn recover_release_staging(
    runner: &TemporaryRunner,
    guest: &impl GuestTransport,
) -> Result<()> {
    resume_release_runner(runner, "", "", guest, true)?;
    if selected_generation(guest)?.as_deref() == Some(runner.token()) {
        return Err(
            VmError::Invalid("staging token is already selected; recovery refused".into()).into(),
        );
    }
    let directory = format!("{BIN_DIR}/.skillet-promotion-{}", runner.token());
    let exists = privileged_output(guest, &["test", "-e", &directory])?;
    match exists.status.code() {
        Some(0) => discard_promotion(guest, runner.host(), runner.token())?,
        Some(1) => {}
        _ => return Err(VmError::Invalid("cannot inspect interrupted staging".into()).into()),
    }
    cleanup_temporary_runner(runner, guest)
}

/// Retire the exact previous generation retained by a durable release receipt.
pub fn retire_previous_release(
    host: &str,
    generation: &str,
    guest: &impl GuestTransport,
) -> Result<()> {
    if !promotion::valid_hex(generation, 32) || skillet_hosts::profile_for_name(host).is_none() {
        return Err(VmError::Invalid("invalid previous release generation".into()).into());
    }
    if selected_generation(guest)?.as_deref() == Some(generation) {
        return Err(VmError::Invalid("cannot retire the selected release".into()).into());
    }
    discard_promotion(guest, host, generation)
}

/// Select the booted image while the caller owns the shared recovery transaction.
pub fn select_image_for_recovery(guest: &impl GuestTransport) -> Result<()> {
    run_sudo(guest, &["rm", "-f", "--", SELECTION], None)?;
    run_sudo(guest, &["sync", STATE_DIR], None)?;
    Ok(())
}

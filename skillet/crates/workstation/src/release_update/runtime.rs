//! Root-only host lifecycle. No vault or credential delivery is reachable here.
use super::{Error, Result, VerifiedRelease};
use crate::{deployment, host_apply};
use serde::{Deserialize, Serialize};
use skillet_cli_common::update_guard::{DIRECTORY, JOURNAL, PROTOCOL};
use skillet_vm::transport::{GuestCommand, GuestTransport};
use std::{
    fs,
    io::Write as _,
    os::unix::fs::{MetadataExt as _, PermissionsExt as _},
    path::Path,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transaction {
    schema: u32,
    coordinator: skillet_cli_common::update_guard::Coordinator,
    host: String,
    version: String,
    commit: String,
    image_recovery: bool,
    rollback_requested: bool,
    image_recovery_revision: Option<String>,
    previous_generation: Option<String>,
    executable: String,
    phase: String,
    generic_hash: String,
    host_hash: String,
    runner: deployment::TemporaryRunner,
}

fn owned(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.uid() != 0 || meta.mode() & 0o022 != 0 || meta.file_type().is_symlink() {
        return Err(Error::Invalid("unsafe update state ownership"));
    }
    Ok(())
}
fn root() -> Result<()> {
    if !nix::unistd::geteuid().is_root() {
        return Err(Error::Invalid("update requires root"));
    }
    Ok(())
}
fn lock() -> Result<nix::fcntl::Flock<fs::File>> {
    use std::os::unix::fs::OpenOptionsExt as _;
    root()?;
    state_directory()?;
    let path = Path::new(DIRECTORY).join("coordinator.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_CLOEXEC)
        .open(&path)?;
    owned(&path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::Invalid("invalid coordinator lock file"));
    }
    nix::fcntl::Flock::lock(file, nix::fcntl::FlockArg::LockExclusiveNonblock)
        .map_err(|_| Error::Invalid("another release update coordinator is active"))
}
fn state_directory() -> Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    for directory in ["/var/lib/skillet", DIRECTORY] {
        match fs::DirBuilder::new().mode(0o755).create(directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
        owned(Path::new(directory))?;
        if !fs::metadata(directory)?.is_dir() {
            return Err(Error::Invalid("invalid update state directory"));
        }
    }
    Ok(())
}
fn store(transaction: &Transaction) -> Result<()> {
    state_directory()?;
    let mut temporary = tempfile::NamedTempFile::new_in(DIRECTORY)?;
    temporary.write_all(&serde_json::to_vec(transaction)?)?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o644))?;
    temporary.as_file().sync_all()?;
    temporary.persist(JOURNAL).map_err(|error| error.error)?;
    fs::File::open(DIRECTORY)?.sync_all()?;
    Ok(())
}
fn guest(transport: &impl GuestTransport, program: &str, arguments: &[&str]) -> Result<Vec<u8>> {
    let output = transport
        .execute(&GuestCommand { program, arguments }, None)
        .map_err(deployment::DeploymentError::from)?;
    if !output.status.success() {
        return Err(Error::Invalid("host prerequisite observation failed"));
    }
    Ok(output.stdout)
}
pub(crate) fn credential_ready(transport: &impl GuestTransport, unit: &str) -> Result<bool> {
    let contents = guest(transport, "systemctl", &["cat", unit])?;
    let text = std::str::from_utf8(&contents).map_err(|_| Error::Invalid("invalid unit text"))?;
    // systemctl cat includes the base unit followed by its drop-ins. An empty
    // assignment clears inherited declarations, not the credential files.
    let mut credentials = Vec::new();
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("LoadCredentialEncrypted=") {
            let value = value.trim();
            if value.is_empty() {
                credentials.clear();
            } else {
                credentials.extend(value.split_whitespace());
            }
        }
    }
    // Validate the effective list before observing any files. Superseded inputs
    // must not disable a service or reject a valid replacement declaration.
    let paths = credentials
        .into_iter()
        .map(|field| {
            let (_, path) = field
                .split_once(':')
                .ok_or(Error::Invalid("unsupported credential declaration"))?;
            if !path.starts_with("/etc/credstore.encrypted/skillet/") {
                return Err(Error::Invalid("unexpected credential path"));
            }
            Ok(path)
        })
        .collect::<Result<Vec<_>>>()?;
    for path in paths {
        let output = transport
            .execute(
                &GuestCommand {
                    program: "test",
                    arguments: &["-f", path],
                },
                None,
            )
            .map_err(deployment::DeploymentError::from)?;
        match output.status.code() {
            Some(0) => {}
            Some(1) => return Ok(false),
            _ => return Err(Error::Invalid("credential observation failed")),
        }
    }
    Ok(true)
}
fn drain_writers(transport: &impl GuestTransport) -> Result<()> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    loop {
        let output = guest(transport, "ps", &["-ewwo", "pid=,args="])?;
        let own_pid = std::process::id().to_string();
        let busy = std::str::from_utf8(&output)
            .map_err(|_| Error::Invalid("invalid process observation"))?
            .lines()
            .any(|line| {
                let mut fields = line.split_whitespace();
                fields.next().is_some_and(|pid| pid != own_pid)
                    && line.contains("skillet")
                    && [
                        " apply ",
                        " --phase ",
                        " credential ",
                        " credential-batch ",
                        " media reconcile",
                        " smtp prepare",
                        " syncthing initialize",
                    ]
                    .iter()
                    .any(|pattern| line.contains(pattern))
            });
        if !busy {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(Error::Invalid(
                "existing configuration writers did not finish",
            ));
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn apply(transaction: &Transaction, transport: &impl GuestTransport) -> Result<()> {
    drain_writers(transport)?;
    let profile =
        skillet_hosts::profile_for_name(&transaction.host).ok_or(Error::Invalid("unknown host"))?;
    let steps =
        host_apply::steps(&profile).map_err(|_| Error::Invalid("invalid host apply graph"))?;
    for step in steps {
        match step {
            host_apply::Step::Stage(_) => {} // Retain every existing encrypted input unchanged.
            host_apply::Step::TailnetReady => {
                crate::tailscale_enrollment::wait_for_guest_addresses(
                    transport,
                    std::time::Duration::from_secs(120),
                    std::time::Duration::from_secs(2),
                )
                .map_err(|_| Error::Invalid("tailnet readiness failed"))?;
            }
            host_apply::Step::Activate(unit) => {
                if !credential_ready(transport, unit)? {
                    tracing::info!(
                        unit,
                        "Retained credentials absent; leaving optional service inactive"
                    );
                    continue;
                }
                let arguments = host_apply::temporary_arguments(unit)
                    .ok_or(Error::Invalid("unknown apply unit"))?;
                deployment::activate_with_runner(
                    transport,
                    unit,
                    transaction.runner.path(),
                    transaction.runner.token(),
                    arguments,
                    &transaction.host,
                )?;
            }
        }
    }
    Ok(())
}
fn finish(mut transaction: Transaction, transport: &impl GuestTransport) -> Result<()> {
    if transaction.phase != "selected" {
        transaction.phase = "applying".into();
        store(&transaction)?;
        if let Err(error) = apply(&transaction, transport) {
            transaction.phase = "failed".into();
            store(&transaction)?;
            record_outcome(&transaction, false);
            return Err(error);
        }
        if transaction.image_recovery {
            deployment::select_image_for_recovery(transport)?;
        } else {
            deployment::select_promotion(&mut transaction.runner, transport)?;
        }
        transaction.phase = "selected".into();
        store(&transaction)?;
    }
    if transaction.image_recovery {
        deployment::retire_previous_release(
            &transaction.host,
            transaction.runner.token(),
            transport,
        )?;
    }
    if let Some(previous) = &transaction.previous_generation {
        if previous != transaction.runner.token() {
            deployment::retire_previous_release(&transaction.host, previous, transport)?;
        }
    }
    deployment::cleanup_temporary_runner(&transaction.runner, transport)?;
    record_outcome(&transaction, true);
    fs::remove_file(JOURNAL)?;
    fs::File::open(DIRECTORY)?.sync_all()?;
    tracing::info!(
        version = transaction.version,
        "Release activation completed"
    );
    Ok(())
}
pub fn poll(
    host: &str,
    version: &str,
    transport: &impl GuestTransport,
    check_only: bool,
) -> Result<()> {
    let _lock = lock()?;
    match fs::symlink_metadata(JOURNAL) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
        Ok(_) => return Err(Error::Invalid("update needs explicit recovery")),
    }
    if fs::read(PROTOCOL)? != b"1\n" {
        return Err(Error::Invalid(
            "boot an image with update protocol v1 first",
        ));
    }
    owned(Path::new(PROTOCOL))?;
    deployment::verify_host(host, transport)?;
    if !skillet_hosts::profile_for_name(host).is_some_and(|profile| {
        profile.release_updates == skillet_hosts::ReleaseUpdatePolicy::StablePatches
    }) {
        return Err(Error::Invalid("host has not selected release updates"));
    }
    let checked = super::download(host, version).inspect_err(|_| {
        if !check_only {
            let token = uuid::Uuid::new_v4().simple().to_string();
            if let Err(error) =
                skillet_cli_common::update_metrics::record(Path::new(DIRECTORY), &token, false)
            {
                tracing::warn!(%error, "Could not persist failed release check metric");
            }
        }
    });
    let Some(release) = checked? else {
        tracing::info!("No newer stable patch release in this minor channel");
        return Ok(());
    };
    tracing::info!(version = release.version, "Verified release candidate");
    if check_only {
        return Ok(());
    }
    activate(&release, host, transport)
}
pub(crate) fn activate(
    release: &VerifiedRelease,
    host: &str,
    transport: &impl GuestTransport,
) -> Result<()> {
    let result = activate_inner(release, host, transport);
    if result.is_err() {
        if let Ok(bytes) = fs::read(JOURNAL) {
            if let Ok(transaction) = serde_json::from_slice::<Transaction>(&bytes) {
                record_outcome(&transaction, false);
            }
        }
    }
    result
}
fn activate_inner(
    release: &VerifiedRelease,
    host: &str,
    transport: &impl GuestTransport,
) -> Result<()> {
    // Runtime packages belong to the image. Never install them during an update.
    guest(
        transport,
        "/usr/bin/gh",
        &["attestation", "verify", "--help"],
    )?;
    let generic_hash = skillet_vm::delivery::sha256(&release.generic)
        .map_err(deployment::DeploymentError::from)?;
    let host_hash =
        skillet_vm::delivery::sha256(&release.caller).map_err(deployment::DeploymentError::from)?;
    let record = |runner: &deployment::TemporaryRunner| {
        let transaction = Transaction {
            schema: 1,
            coordinator: skillet_cli_common::update_guard::Coordinator::current()
                .map_err(skillet_vm::Error::from)?,
            host: host.into(),
            version: release.version.clone(),
            commit: release.commit.clone(),
            image_recovery: false,
            rollback_requested: false,
            image_recovery_revision: None,
            previous_generation: deployment::selected_generation(transport)?,
            executable: runner.path().into(),
            phase: "staging".into(),
            generic_hash: generic_hash.clone(),
            host_hash: host_hash.clone(),
            runner: runner.clone(),
        };
        store(&transaction).map_err(|error| {
            deployment::DeploymentError::from(skillet_vm::Error::Invalid(error.to_string()))
        })
    };
    let runner = deployment::stage_release_runner(
        host,
        transport,
        false,
        &release.generic,
        Some(&release.caller),
        Some(release.commit.clone()),
        &record,
    )?;
    let current = deployment::installed_versions(host, transport);
    let compatible = current
        .as_ref()
        .ok()
        .and_then(|report| report.generic_version.split_whitespace().nth(1))
        .and_then(|version| version.split('+').next())
        .and_then(|version| super::Version::parse(version).ok())
        .is_some_and(|version| {
            super::Version::parse(&release.version)
                .is_ok_and(|candidate| version.permits(candidate))
        });
    if !compatible {
        deployment::cleanup_temporary_runner(&runner, transport)?;
        fs::remove_file(JOURNAL)?;
        fs::File::open(DIRECTORY)?.sync_all()?;
        current?;
        return Err(Error::Invalid(
            "installed version changed or candidate is no longer a compatible upgrade",
        ));
    }
    let mut transaction: Transaction = serde_json::from_slice(&fs::read(JOURNAL)?)?;
    transaction.runner = runner;
    transaction.phase = "prepared".into();
    if let Err(error) = store(&transaction) {
        deployment::cleanup_temporary_runner(&transaction.runner, transport)?;
        return Err(error);
    }
    finish(transaction, transport)
}
pub fn recover(host: &str, transport: &impl GuestTransport) -> Result<()> {
    recover_with_image(host, transport, false)
}

/// Explicit image rollback reconverges configuration; it does not restore application data.
pub fn rollback(host: &str, transport: &impl GuestTransport) -> Result<()> {
    recover_with_image(host, transport, true)
}

fn recover_with_image(host: &str, transport: &impl GuestTransport, rollback: bool) -> Result<()> {
    let _lock = lock()?;
    owned(Path::new(DIRECTORY))?;
    owned(Path::new(JOURNAL))?;
    let mut transaction: Transaction = serde_json::from_slice(&fs::read(JOURNAL)?)?;
    if transaction.phase == "staging" {
        if transaction.schema != 1
            || transaction.host != host
            || transaction.executable != transaction.runner.path()
        {
            return Err(Error::Invalid("invalid staging recovery journal"));
        }
        deployment::recover_release_staging(&transaction.runner, transport)?;
        fs::remove_file(JOURNAL)?;
        fs::File::open(DIRECTORY)?.sync_all()?;
        return Ok(());
    }
    if transaction.phase != "selected"
        && !transaction.image_recovery
        && !transaction.runner.promotion_pending()
    {
        return Err(Error::Invalid("unfinished recovery has no candidate pair"));
    }
    if !skillet_cli_common::promotion::valid_hex(&transaction.commit, 40) {
        return Err(Error::Invalid("invalid recovery revision"));
    }
    if transaction.schema != 1
        || transaction.host != host
        || transaction.executable != transaction.runner.path()
        || !["prepared", "applying", "failed", "selected"].contains(&transaction.phase.as_str())
    {
        return Err(Error::Invalid("invalid recovery journal"));
    }
    let ancestry_path = Path::new(skillet_cli_common::promotion::IMAGE_ANCESTRY);
    owned(ancestry_path)?;
    let ancestry = fs::read_to_string(ancestry_path)?;
    let image_covers_candidate =
        skillet_cli_common::promotion::contains_revision(&ancestry, &transaction.commit);
    if let Some(revision) = &transaction.image_recovery_revision {
        if !skillet_cli_common::promotion::valid_hex(revision, 40)
            || !skillet_cli_common::promotion::contains_revision(&ancestry, revision)
        {
            return Err(Error::Invalid(
                "booted image does not cover the recorded recovery image",
            ));
        }
    } else if transaction.image_recovery {
        return Err(Error::Invalid("missing image recovery revision"));
    }
    let use_image = rollback || transaction.image_recovery || image_covers_candidate;
    if use_image && fs::read(PROTOCOL)? != b"1\n" {
        return Err(Error::Invalid(
            "image recovery requires a booted update-capable image",
        ));
    }
    deployment::resume_release_runner(
        &transaction.runner,
        &transaction.generic_hash,
        &transaction.host_hash,
        transport,
        transaction.phase == "selected" || use_image,
    )?;
    if use_image && (transaction.phase != "selected" || rollback) {
        // Retry using the booted descendant image, never reapply an older candidate.
        transaction.image_recovery = true;
        transaction.rollback_requested |= rollback;
        transaction.image_recovery_revision = Some(
            ancestry
                .lines()
                .next()
                .filter(|revision| skillet_cli_common::promotion::valid_hex(revision, 40))
                .ok_or(Error::Invalid("invalid booted image revision"))?
                .to_owned(),
        );
        transaction.phase = "prepared".into();
        store(&transaction)?;
        let parent = Path::new(transaction.runner.path())
            .parent()
            .ok_or(Error::Invalid("invalid runner parent"))?;
        let mut replacement = tempfile::NamedTempFile::new_in(parent)?;
        let mut image = fs::File::open("/usr/bin/skillet")?;
        std::io::copy(&mut image, &mut replacement)?;
        replacement
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
        replacement.as_file().sync_all()?;
        replacement
            .persist(transaction.runner.path())
            .map_err(|error| error.error)?;
        fs::File::open(parent)?.sync_all()?;
        guest(transport, "restorecon", &["-F", transaction.runner.path()])?;
    }
    transaction.coordinator = skillet_cli_common::update_guard::Coordinator::current()?;
    finish(transaction, transport)
}

fn record_outcome(transaction: &Transaction, success: bool) {
    let result = if success && transaction.rollback_requested {
        skillet_cli_common::update_metrics::record_rollback(
            Path::new(DIRECTORY),
            transaction.runner.token(),
        )
    } else {
        skillet_cli_common::update_metrics::record(
            Path::new(DIRECTORY),
            transaction.runner.token(),
            success,
        )
    };
    if let Err(error) = result {
        tracing::warn!(%error, "Could not persist update outcome metrics");
    }
}

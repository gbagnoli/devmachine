//! Activation/recovery acceptance with synthetic binaries on an owned VM.
mod subject;
use skillet_cli_common::update_guard::{DIRECTORY, JOURNAL};
use skillet_vm::{
    backend::{VirshBackend, VmBackend as _},
    transport::{
        GuestCommand, GuestTransport, HostKeyPolicy, OwnershipCheckedTransport, SshTransport,
    },
    ManifestStore, RunIdentity,
};
pub use skillet_workstation::{deployment, host_apply, tailscale_enrollment};
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::{error::Error, fs, path::Path, process::Command};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ROOT: &str = "/var/tmp/skillet-release-lifecycle";
fn control(name: &str) -> std::path::PathBuf {
    Path::new(ROOT).join(name)
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let name = std::env::current_exe()?
        .file_name()
        .ok_or("missing executable name")?
        .to_string_lossy()
        .into_owned();
    if name == "skillet" || name == "skillet-agent" || name.starts_with(".skillet-remote-apply-") {
        if name == "skillet" {
            skillet_cli_common::promotion::exec_selected("skillet")?;
        }
        if name == "skillet-agent" {
            skillet_cli_common::promotion::exec_selected("skillet-agent")?;
        }
        return candidate(
            if name == "skillet-agent" {
                "skillet-agent"
            } else {
                "skillet"
            },
            &args[1..],
        );
    }
    if args.get(1).is_some_and(|arg| arg == "--worker") {
        return worker();
    }
    if args.get(1).is_some_and(|arg| arg == "--repair-fixture") {
        verify_guest(args.get(2).ok_or("missing disposable hostname")?)?;
        return repair_fixture();
    }
    if args.get(1).is_some_and(|arg| arg == "--recover-reboot") {
        verify_guest(args.get(2).ok_or("missing disposable hostname")?)?;
        return after_reboot();
    }
    if args.get(1).is_some_and(|arg| arg == "--guest") {
        return guest(args.get(2).ok_or("expected disposable hostname")?);
    }
    if args.len() != 4 && !(args.len() == 5 && ["repair", "resume"].contains(&args[4].as_str())) {
        return Err("usage: release_update_lifecycle BUTANE HOST INSTANCE".into());
    }
    let butane = fs::canonicalize(&args[1])?;
    let identity = RunIdentity::new(&args[2], &args[3])?;
    let store = ManifestStore::new(&butane.join("runs"), skillet_vm::current_uid())?;
    let _lock = store.lock(&identity)?;
    let run = store.load(&identity)?;
    let backend = VirshBackend::for_run(&run, Path::new("/usr/bin/virsh"))?;
    let ownership = || {
        backend
            .inspect(&run)?
            .ok_or_else(|| skillet_vm::Error::Invalid("owned VM absent".into()))?
            .validate_owned(&run)
    };
    ownership()?;
    let ssh = SshTransport::new(run.ssh.clone(), HostKeyPolicy::Verify)?;
    let checked = OwnershipCheckedTransport::new(&ssh, &ownership);
    let capacity = checked.execute(
        &GuestCommand {
            program: "df",
            arguments: &["-h", "/var/tmp"],
        },
        None,
    )?;
    print!("{}", String::from_utf8(capacity.stdout)?);
    let destination = "/var/tmp/skillet-update-lifecycle";
    checked.upload(&std::env::current_exe()?, destination)?;
    let result = checked.execute(
        &GuestCommand {
            program: "sudo",
            arguments: &[
                "-n",
                destination,
                match args.get(4).map(String::as_str) {
                    Some("repair") => "--repair-fixture",
                    Some("resume") => "--recover-reboot",
                    _ => "--guest",
                },
                &run.guest_hostname,
            ],
        },
        None,
    )?;
    print!("{}", String::from_utf8(result.stdout)?);
    if !result.status.success() {
        return Err(format!(
            "guest acceptance failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    if args.get(4).is_none() {
        reboot_and_resume(&store, &identity, &run, &backend, &checked, destination)?;
    }
    Ok(())
}

fn guest(expected: &str) -> Result<()> {
    verify_guest(expected)?;
    run_guest()
}

fn verify_guest(expected: &str) -> Result<()> {
    if !nix::unistd::Uid::effective().is_root()
        || !expected.contains("-test-")
        || fs::read_to_string("/etc/hostname")?.trim() != expected
    {
        return Err("requires root in the ownership-checked disposable VM".into());
    }
    Ok(())
}

fn namespace(text: &str, reverse: bool) -> String {
    let mut mapped = text.to_owned();
    for (canonical, fixture) in [
        (
            "skillet-apply.service",
            "skillet-release-fixture-base.service",
        ),
        (
            "skillet-full-apply.service",
            "skillet-release-fixture-full.service",
        ),
    ] {
        mapped = if reverse {
            mapped.replace(fixture, canonical)
        } else {
            mapped.replace(canonical, fixture)
        };
    }
    mapped
}

struct Local;
impl GuestTransport for Local {
    fn execute(
        &self,
        command: &GuestCommand<'_>,
        input: Option<&[u8]>,
    ) -> skillet_vm::Result<std::process::Output> {
        use std::{io::Write as _, os::unix::process::ExitStatusExt as _, process::Stdio};
        let output = |text: &[u8]| {
            Ok(std::process::Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: text.to_vec(),
                stderr: Vec::new(),
            })
        };
        if command.program == "cat" && command.arguments == ["/etc/skillet/host"] {
            return output(b"agent\n");
        }
        if command.program == "/usr/bin/gh" {
            if control("missing-verifier").exists() {
                return Ok(std::process::Output {
                    status: std::process::ExitStatus::from_raw(1 << 8),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                });
            }
            return output(b"fixture verifier prerequisite\n");
        }
        let mode = fs::read_to_string(control("interrupt")).unwrap_or_default();
        if (mode == "staging" && command.arguments.starts_with(&["-n", "install", "-o"]))
            || (mode == "applying"
                && command.arguments == ["-n", "systemctl", "start", "skillet-apply.service"])
        {
            std::process::exit(42);
        }
        let mut process = Command::new(command.program);
        let arguments = command
            .arguments
            .iter()
            .map(|arg| namespace(arg, false))
            .collect::<Vec<_>>();
        process.args(&arguments);
        if let Some(input) = input {
            let mut child = process
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            child
                .stdin
                .take()
                .ok_or_else(|| skillet_vm::Error::Invalid("stdin absent".into()))?
                .write_all(&std::str::from_utf8(input).map_or_else(
                    |_| input.to_vec(),
                    |text| namespace(text, false).into_bytes(),
                ))?;
            let mut output = child.wait_with_output()?;
            if let Ok(text) = std::str::from_utf8(&output.stdout) {
                output.stdout = namespace(text, true).into_bytes();
            }
            Ok(output)
        } else {
            let mut output = process.output()?;
            if let Ok(text) = std::str::from_utf8(&output.stdout) {
                output.stdout = namespace(text, true).into_bytes();
            }
            if mode == "selection"
                && output.status.success()
                && command.arguments.starts_with(&["-n", "mv", "-T", "--"])
                && command.arguments.last() == Some(&skillet_cli_common::promotion::SELECTION)
            {
                std::process::exit(42);
            }
            if mode == "cleanup"
                && fs::read(JOURNAL)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                    .is_some_and(|receipt| receipt["phase"] == "selected")
                && command.arguments.starts_with(&["-n", "rm", "-f"])
                && command
                    .arguments
                    .get(3)
                    .is_some_and(|path| path.starts_with("/run/systemd/system/"))
            {
                std::process::exit(42);
            }
            Ok(output)
        }
    }
    fn upload(&self, source: &Path, destination: &str) -> skillet_vm::Result<()> {
        fs::copy(source, destination)?;
        Ok(())
    }
}
fn candidate(name: &str, args: &[String]) -> Result<()> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut executable = fs::File::open(std::env::current_exe()?)?;
    executable.seek(SeekFrom::End(-512))?;
    let mut tail = Vec::new();
    executable.read_to_end(&mut tail)?;
    let tail = String::from_utf8_lossy(&tail);
    let trailer = tail
        .rsplit_once("SKILLET_FIXTURE:")
        .ok_or("fixture identity trailer absent")?
        .1
        .trim();
    let (version, commit) = trailer
        .split_once(':')
        .ok_or("invalid fixture identity trailer")?;
    if args == ["--version"] {
        println!("{name} {}+git.{}", version.trim(), &commit[..12]);
        return Ok(());
    }
    if args == ["--image-build-ancestry"] {
        println!("{}", commit.trim());
        return Ok(());
    }
    verify_guest(fs::read_to_string(control("hostname"))?.trim())?;
    skillet_cli_common::update_guard::check()?;
    if fs::read_to_string(control("fail")).unwrap_or_default() == "yes" {
        return Err("synthetic activation failure".into());
    }
    Ok(())
}
fn refresh_sources() -> Result<()> {
    use std::io::Write as _;
    let version = fs::read_to_string(control("version"))?;
    let commit = fs::read_to_string(control("commit"))?;
    for name in ["skillet", "skillet-agent"] {
        fs::copy(std::env::current_exe()?, control(name))?;
        let mut file = fs::OpenOptions::new().append(true).open(control(name))?;
        writeln!(
            file,
            "\nSKILLET_FIXTURE:{}:{}",
            version.trim(),
            commit.trim()
        )?;
    }
    Ok(())
}
fn release() -> Result<subject::VerifiedRelease> {
    Ok(subject::VerifiedRelease {
        version: fs::read_to_string(control("version"))?.trim().into(),
        commit: fs::read_to_string(control("commit"))?.trim().into(),
        generic: control("skillet"),
        caller: control("skillet-agent"),
    })
}
fn worker() -> Result<()> {
    verify_guest(fs::read_to_string(control("hostname"))?.trim())?;
    subject::runtime::activate(&release()?, "agent", &Local)?;
    Ok(())
}
fn metrics(expected: &str) -> Result<()> {
    let packets = skillet_cli_common::update_metrics::collect(Path::new(
        skillet_cli_common::update_guard::DIRECTORY,
    ))?;
    if !packets.iter().any(|packet| packet == expected) {
        return Err(format!("missing metric {expected}: {packets:?}").into());
    }
    Ok(())
}
fn run_guest() -> Result<()> {
    prepare_fixture()?;
    missing_prerequisites()?;
    failed_activation()?;
    interrupted_activation()?;
    interrupted_publication()?;
    corrupted_candidate()?;
    prepare_reboot_interruption()?;
    Ok(())
}
fn prepare_fixture() -> Result<()> {
    if Path::new(ROOT).exists()
        || Path::new(DIRECTORY).exists()
        || Path::new(JOURNAL).exists()
        || Path::new(skillet_cli_common::promotion::SELECTION).exists()
    {
        return Err("use a fresh disposable VM without prior promotion or updater state".into());
    }
    if subject::runtime::poll("agent", "0.6.1", &Local, true).is_ok() {
        return Err("unselected fixture profile polled releases".into());
    }
    if subject::runtime::rollback("agent", &Local).is_ok() {
        return Err("rollback accepted absent recovery state".into());
    }
    fs::create_dir(ROOT)?;
    fs::set_permissions(ROOT, fs::Permissions::from_mode(0o700))?;
    fs::write(control("hostname"), fs::read_to_string("/etc/hostname")?)?;
    prepare_overlay()?;
    fs::write(control("version"), "0.6.2")?;
    fs::write(
        control("commit"),
        skillet_cli_common::promotion::BUILD_ANCESTRY
            .lines()
            .next()
            .ok_or("no fixture revision")?,
    )?;
    refresh_sources()?;
    for unit in ["skillet-apply.service", "skillet-full-apply.service"] {
        let path = Path::new("/run/systemd/system").join(namespace(unit, false));
        if path.exists() {
            return Err("fixture unit path already exists".into());
        }
        fs::write(path, "[Service]\nType=oneshot\nExecStart=/usr/bin/false\n")?;
    }
    Command::new("systemctl").arg("daemon-reload").status()?;

    Ok(())
}

fn missing_prerequisites() -> Result<()> {
    fs::write(control("missing-verifier"), b"yes")?;
    if subject::runtime::activate(&release()?, "agent", &Local).is_ok()
        || Path::new(JOURNAL).exists()
    {
        return Err("missing verifier reached activation".into());
    }
    fs::remove_file(control("missing-verifier"))?;
    let unit = "skillet-release-fixture-credential.service";
    let unit_path = Path::new("/run/systemd/system").join(namespace(unit, false));
    if unit_path.exists()
        || Path::new("/etc/credstore.encrypted/skillet/release-fixture-absent.cred").exists()
    {
        return Err("credential fixture state already exists".into());
    }
    fs::write(&unit_path, "[Service]\nType=oneshot\nLoadCredentialEncrypted=fixture:/etc/credstore.encrypted/skillet/release-fixture-absent.cred\nExecStart=/usr/bin/true\n")?;
    Command::new("systemctl").arg("daemon-reload").status()?;
    let ready = subject::runtime::credential_ready(&Local, unit);
    fs::remove_file(unit_path)?;
    Command::new("systemctl").arg("daemon-reload").status()?;
    if ready? {
        return Err("missing retained credential was accepted".into());
    }
    println!("Missing verifier refused before staging; missing encrypted input remained inactive");
    Ok(())
}

fn checked_command(program: &str, arguments: &[&str]) -> Result<()> {
    if !Command::new(program).args(arguments).status()?.success() {
        return Err(format!("fixture prerequisite {program} failed").into());
    }
    Ok(())
}
fn prepare_overlay() -> Result<()> {
    checked_command("systemctl", &["stop", "ucore-bootstrap.service"])?;
    let _ = Command::new("rpm-ostree").arg("cancel").output()?;
    let filesystem = Command::new("findmnt")
        .args([
            "--noheadings",
            "--output",
            "TARGET,OPTIONS",
            "--target",
            "/usr",
        ])
        .output()?;
    if !filesystem.status.success() {
        return Err("cannot observe fixture image mount".into());
    }
    let mount = String::from_utf8(filesystem.stdout)?;
    if mount
        .split_whitespace()
        .next()
        .is_none_or(|target| target != "/usr")
        || mount
            .split_whitespace()
            .nth(1)
            .is_none_or(|options| !options.split(',').any(|option| option == "rw"))
    {
        checked_command("rpm-ostree", &["usroverlay"])?;
    }
    if Path::new("/usr/share/skillet").exists() {
        fs::write(control("image-directory-existed"), b"yes")?;
    } else {
        fs::create_dir("/usr/share/skillet")?;
    }
    for (index, path) in image_fixture_paths().iter().enumerate() {
        if Path::new(path).exists() {
            if !fs::symlink_metadata(path)?.is_file() {
                return Err("unexpected image fixture file type".into());
            }
            fs::copy(path, control(&format!("image-backup-{index}")))?;
            fs::remove_file(path)?;
        }
    }
    let revision = "0".repeat(40);
    fs::write(
        skillet_cli_common::promotion::IMAGE_ANCESTRY,
        format!("{revision}\n"),
    )?;
    fs::write(skillet_cli_common::update_guard::PROTOCOL, b"1\n")?;
    for name in ["skillet", "skillet-agent"] {
        write_binary(&Path::new("/usr/bin").join(name), "0.6.1", &revision)?;
    }
    Ok(())
}
fn write_binary(path: &Path, version: &str, commit: &str) -> Result<()> {
    fs::copy(std::env::current_exe()?, path)?;
    writeln!(
        fs::OpenOptions::new().append(true).open(path)?,
        "\nSKILLET_FIXTURE:{version}:{commit}"
    )?;
    Ok(())
}

fn failed_activation() -> Result<()> {
    fs::write(control("fail"), "yes")?;
    if Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?
        .success()
    {
        return Err("failure accepted".into());
    }
    if !Path::new(JOURNAL).exists() || skillet_cli_common::update_guard::check().is_ok() {
        return Err("failed activation did not freeze apply".into());
    }
    metrics("skillet.release_update.recovery_required:1|g")?;
    metrics("skillet.release_update.failure_total:1|g")?;
    if deployment::prepare_image_apply(&Local, true).is_ok() {
        return Err("force bypassed durable recovery".into());
    }
    println!("Failed activation froze unrelated apply and reported a recovery metric");
    fs::write(control("fail"), "no")?;
    subject::runtime::recover("agent", &Local)?;
    if Path::new(JOURNAL).exists() {
        return Err("successful recovery retained journal".into());
    }
    metrics("skillet.release_update.success_total:1|g")?;
    metrics("skillet.release_update.recovery_required:0|g")?;
    println!("Successful retained-input recovery promoted the pair and cleared the alert gauge");

    Ok(())
}

fn interrupted_activation() -> Result<()> {
    fs::write(control("version"), "0.6.3")?;
    refresh_sources()?;
    fs::write(control("interrupt"), "staging")?;
    let status = Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?;
    if status.code() != Some(42) {
        return Err("staging interruption did not execute".into());
    }
    fs::remove_file(control("interrupt"))?;
    metrics("skillet.release_update.recovery_required:1|g")?;
    subject::runtime::recover("agent", &Local)?;
    if Path::new(JOURNAL).exists() {
        return Err("staging recovery retained journal".into());
    }
    println!("Abrupt staging interruption recovered without changing the selected pair");
    fs::write(control("interrupt"), "applying")?;
    let status = Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?;
    if status.code() != Some(42) {
        return Err("activation interruption did not execute".into());
    }
    fs::remove_file(control("interrupt"))?;
    metrics("skillet.release_update.recovery_required:1|g")?;
    subject::runtime::recover("agent", &Local)?;
    metrics("skillet.release_update.success_total:2|g")?;
    println!("Abrupt activation interruption removed stale overrides and resumed successfully");

    Ok(())
}

fn interrupted_publication() -> Result<()> {
    for (version, mode, successes) in [("0.6.4", "selection", 3), ("0.6.5", "cleanup", 4)] {
        fs::write(control("version"), version)?;
        refresh_sources()?;
        fs::write(control("interrupt"), mode)?;
        if Command::new(std::env::current_exe()?)
            .arg("--worker")
            .status()?
            .code()
            != Some(42)
        {
            return Err("publication interruption did not execute".into());
        }
        fs::remove_file(control("interrupt"))?;
        let saved_journal = fs::read(JOURNAL)?;
        metrics("skillet.release_update.recovery_required:1|g")?;
        subject::runtime::recover("agent", &Local)?;
        metrics(&format!(
            "skillet.release_update.success_total:{successes}|g"
        ))?;
        if mode == "cleanup" {
            fs::write(JOURNAL, saved_journal)?;
            subject::runtime::recover("agent", &Local)?;
            metrics(&format!(
                "skillet.release_update.success_total:{successes}|g"
            ))?;
        }
        println!("Interrupted {mode} recovered without deleting the selected pair or duplicating counters");
    }

    Ok(())
}

fn corrupted_candidate() -> Result<()> {
    fs::write(control("version"), "0.6.6")?;
    refresh_sources()?;
    fs::write(control("interrupt"), "applying")?;
    if Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?
        .code()
        != Some(42)
    {
        return Err("corruption fixture did not interrupt".into());
    }
    fs::remove_file(control("interrupt"))?;
    let receipt: serde_json::Value = serde_json::from_slice(&fs::read(JOURNAL)?)?;
    let staged = receipt["executable"]
        .as_str()
        .ok_or("missing staged path")?;
    fs::OpenOptions::new()
        .append(true)
        .open(staged)?
        .write_all(b"corrupt")?;
    if subject::runtime::recover("agent", &Local).is_ok() {
        return Err("corrupt recovery binary accepted".into());
    }
    metrics("skillet.release_update.recovery_required:1|g")?;
    fs::copy(control("skillet"), staged)?;
    subject::runtime::recover("agent", &Local)?;
    metrics("skillet.release_update.success_total:5|g")?;
    println!("Changed recovery executable refused until its verified bytes were restored");

    Ok(())
}

fn cleanup_fixture() -> Result<()> {
    deployment::rollback_promotion("agent", &Local, false)?;
    for unit in ["skillet-apply.service", "skillet-full-apply.service"] {
        fs::remove_file(Path::new("/run/systemd/system").join(namespace(unit, false)))?;
    }
    Command::new("systemctl").arg("daemon-reload").status()?;
    fs::remove_file(Path::new(DIRECTORY).join("outcomes.json"))?;
    fs::remove_file(Path::new(DIRECTORY).join("coordinator.lock"))?;
    fs::remove_dir(DIRECTORY)?;
    for (index, path) in image_fixture_paths().iter().enumerate() {
        fs::remove_file(path)?;
        let backup = control(&format!("image-backup-{index}"));
        if backup.exists() {
            fs::copy(backup, path)?;
        }
    }
    if !control("image-directory-existed").exists() {
        fs::remove_dir("/usr/share/skillet")?;
    }
    let bootstrap = Path::new("/etc/systemd/system/ucore-bootstrap.service");
    if control("bootstrap-unit").exists() {
        if fs::read_link(bootstrap)? != Path::new("/dev/null") {
            return Err("fixture bootstrap mask changed".into());
        }
        fs::remove_file(bootstrap)?;
        fs::copy(control("bootstrap-unit"), bootstrap)?;
        fs::remove_file(control("bootstrap-unit"))?;
        checked_command("systemctl", &["daemon-reload"])?;
    }
    fs::remove_dir_all(ROOT)?;

    Ok(())
}

fn repair_fixture() -> Result<()> {
    verify_guest(fs::read_to_string(control("hostname"))?.trim())?;
    let receipt: serde_json::Value = serde_json::from_slice(&fs::read(JOURNAL)?)?;
    let token = receipt["runner"]["token"]
        .as_str()
        .ok_or("missing fixture token")?;
    if !skillet_cli_common::promotion::valid_hex(token, 32) || receipt["host"] != "agent" {
        return Err("not this fixture receipt".into());
    }
    if receipt["phase"] == "failed" {
        subject::runtime::recover("agent", &Local)?;
        return cleanup_fixture();
    }
    let selected = fs::read_to_string(skillet_cli_common::promotion::SELECTION)?;
    if skillet_cli_common::promotion::parse_selection(&selected)
        .map(|(_, generation, host)| (generation, host))
        != Some((token, "agent"))
    {
        return Err("fixture receipt is not selected".into());
    }
    let staged = format!("/var/usrlocal/bin/.skillet-remote-apply-{token}");
    if receipt["executable"] != staged {
        return Err("unexpected fixture executable".into());
    }
    let pair = Path::new(skillet_cli_common::promotion::BIN_DIR)
        .join(format!(".skillet-promotion-{token}/skillet"));
    if receipt["generic_hash"] != skillet_vm::delivery::sha256(&pair)? {
        return Err("fixture selected bytes changed".into());
    }
    fs::copy(pair, &staged)?;
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o700))?;
    checked_command("restorecon", &["-F", &staged])?;
    subject::runtime::recover("agent", &Local)?;
    cleanup_fixture()
}

fn prepare_reboot_interruption() -> Result<()> {
    fs::write(control("version"), "0.6.7")?;
    refresh_sources()?;
    fs::write(control("interrupt"), "applying")?;
    if Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?
        .code()
        != Some(42)
    {
        return Err("reboot fixture did not interrupt".into());
    }
    fs::remove_file(control("interrupt"))?;
    metrics("skillet.release_update.recovery_required:1|g")?;
    let bootstrap = Path::new("/etc/systemd/system/ucore-bootstrap.service");
    if !fs::symlink_metadata(bootstrap)?.is_file() {
        return Err("unexpected bootstrap definition".into());
    }
    fs::copy(bootstrap, control("bootstrap-unit"))?;
    fs::remove_file(bootstrap)?;
    std::os::unix::fs::symlink("/dev/null", bootstrap)?;
    checked_command("systemctl", &["daemon-reload"])?;
    println!("Prepared a durable interrupted activation for a real reboot");
    Ok(())
}
fn install_resumed_units() -> Result<()> {
    for unit in ["skillet-apply.service", "skillet-full-apply.service"] {
        let path = Path::new("/run/systemd/system").join(namespace(unit, false));
        if path.exists() {
            return Err("resumed fixture unit already exists".into());
        }
        fs::write(path, "[Service]\nType=oneshot\nExecStart=/usr/bin/false\n")?;
    }
    checked_command("systemctl", &["daemon-reload"])
}
fn after_reboot() -> Result<()> {
    verify_guest(fs::read_to_string(control("hostname"))?.trim())?;
    if !Path::new(JOURNAL).exists() {
        return Err("reboot lost durable activation ownership".into());
    }
    metrics("skillet.release_update.recovery_required:1|g")?;
    prepare_overlay()?;
    install_resumed_units()?;
    subject::runtime::recover("agent", &Local)?;
    metrics("skillet.release_update.success_total:6|g")?;
    metrics("skillet.release_update.failure_total:1|g")?;
    metrics("skillet.release_update.recovery_required:0|g")?;
    println!("Real reboot retained the transaction and counters; verified recovery cleared the alert gauge");
    image_recovery_cases()?;
    cleanup_fixture()
}
fn reboot_and_resume(
    store: &ManifestStore,
    identity: &RunIdentity,
    run: &skillet_vm::VmRun,
    backend: &VirshBackend,
    transport: &impl GuestTransport,
    destination: &str,
) -> Result<()> {
    let boot = transport.execute(
        &GuestCommand {
            program: "cat",
            arguments: &["/proc/sys/kernel/random/boot_id"],
        },
        None,
    )?;
    if !boot.status.success() {
        return Err("cannot record initial boot identity".into());
    }
    store.mark_reboot_pending(identity)?;
    backend.reboot(run)?;
    backend
        .inspect(run)?
        .ok_or("owned VM absent after reboot request")?
        .validate_owned(run)?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    loop {
        if let Ok(next) = transport.execute(
            &GuestCommand {
                program: "cat",
                arguments: &["/proc/sys/kernel/random/boot_id"],
            },
            None,
        ) {
            if next.status.success() && next.stdout != boot.stdout && next.stdout.len() > 8 {
                break;
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err("new boot did not reach SSH".into());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let result = transport.execute(
        &GuestCommand {
            program: "sudo",
            arguments: &["-n", destination, "--recover-reboot", &run.guest_hostname],
        },
        None,
    )?;
    print!("{}", String::from_utf8_lossy(&result.stdout));
    if !result.status.success() {
        return Err(format!(
            "post-reboot recovery failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

fn failing_candidate(version: &str) -> Result<()> {
    fs::write(control("version"), version)?;
    refresh_sources()?;
    fs::write(control("fail"), "yes")?;
    if Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?
        .success()
    {
        return Err("image fixture did not fail".into());
    }
    fs::write(control("fail"), "no")?;
    metrics("skillet.release_update.recovery_required:1|g")
}
fn install_image(version: &str, revision: &str, ancestors: &[&str]) -> Result<()> {
    for name in ["skillet", "skillet-agent"] {
        write_binary(&Path::new("/usr/bin").join(name), version, revision)?;
    }
    let ancestry = std::iter::once(revision)
        .chain(ancestors.iter().copied())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(skillet_cli_common::promotion::IMAGE_ANCESTRY, ancestry)?;
    Ok(())
}
fn image_version() -> Result<String> {
    let output = Command::new("/usr/bin/skillet").arg("--version").output()?;
    if !output.status.success() {
        return Err("image launcher failed".into());
    }
    Ok(String::from_utf8(output.stdout)?)
}
fn image_recovery_cases() -> Result<()> {
    failing_candidate("0.6.8")?;
    subject::runtime::rollback("agent", &Local)?;
    metrics("skillet.release_update.rollback_total:1|g")?;
    metrics("skillet.release_update.success_total:6|g")?;
    if !image_version()?.starts_with("skillet 0.6.1+") {
        return Err("image rollback selected candidate".into());
    }
    println!("Explicit image rollback reconverged and counted separately from update success");
    failing_candidate("0.6.9")?;
    let candidate = fs::read_to_string(control("commit"))?;
    let zero = "0".repeat(40);
    let image = "f".repeat(40);
    install_image("0.6.10", &image, &[candidate.trim(), &zero])?;
    subject::runtime::recover("agent", &Local)?;
    metrics("skillet.release_update.success_total:7|g")?;
    metrics("skillet.release_update.recovery_required:0|g")?;
    println!("Simulated descendant image completed pending configuration");
    let next = "e".repeat(40);
    fs::write(control("version"), "0.6.11")?;
    fs::write(control("commit"), &next)?;
    refresh_sources()?;
    if !Command::new(std::env::current_exe()?)
        .arg("--worker")
        .status()?
        .success()
    {
        return Err("handover candidate failed".into());
    }
    let selected = fs::read_to_string(skillet_cli_common::promotion::SELECTION)?;
    let (_, generation, _) = skillet_cli_common::promotion::parse_selection(&selected)
        .ok_or("invalid selected fixture")?;
    if !image_version()?.starts_with("skillet 0.6.11+") {
        return Err("promotion launcher did not select update".into());
    }
    let descendant = "d".repeat(40);
    install_image(
        "0.6.12",
        &descendant,
        &[&next, &image, candidate.trim(), &zero],
    )?;
    if !image_version()?.starts_with("skillet 0.6.12+") {
        return Err("image did not take over promotion".into());
    }
    let retired =
        Path::new(skillet_cli_common::promotion::STATE_DIR).join(format!("retired-{generation}"));
    if !retired.is_file() {
        return Err("image takeover was not durable".into());
    }
    install_image("0.6.10", &image, &[candidate.trim(), &zero])?;
    if !image_version()?.starts_with("skillet 0.6.10+") {
        return Err("image rollback revived retired update".into());
    }
    fs::remove_file(retired)?;
    metrics("skillet.release_update.success_total:8|g")?;
    println!("Image ancestry retired completed promotion and prevented revival after rollback");
    Ok(())
}

fn image_fixture_paths() -> [&'static str; 4] {
    [
        "/usr/bin/skillet",
        "/usr/bin/skillet-agent",
        skillet_cli_common::promotion::IMAGE_ANCESTRY,
        skillet_cli_common::update_guard::PROTOCOL,
    ]
}

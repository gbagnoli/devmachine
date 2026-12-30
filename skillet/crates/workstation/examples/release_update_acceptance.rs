//! Disposable VM failure acceptance for the shared release activation owner.
use skillet_vm::{
    backend::{VirshBackend, VmBackend as _},
    transport::{
        GuestCommand, GuestTransport, HostKeyPolicy, OwnershipCheckedTransport, SshTransport,
    },
    ManifestStore, RunIdentity,
};
use std::{error::Error, fs, path::Path, process::Command};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--guest") {
        verify_guest(args.get(2).ok_or("expected disposable hostname")?)?;
        return run_guest(args.get(3).ok_or("expected host profile")?);
    }
    if args.len() != 4 {
        return Err("usage: release_update_acceptance BUTANE HOST INSTANCE".into());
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
    let destination = "/var/tmp/skillet-update-acceptance";
    checked.upload(&std::env::current_exe()?, destination)?;
    let result = checked.execute(
        &GuestCommand {
            program: "sudo",
            arguments: &[
                "-n",
                destination,
                "--guest",
                &run.guest_hostname,
                run.identity.host(),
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
    Ok(())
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

struct Local;
impl GuestTransport for Local {
    fn execute(
        &self,
        command: &GuestCommand<'_>,
        _: Option<&[u8]>,
    ) -> skillet_vm::Result<std::process::Output> {
        Ok(Command::new(command.program)
            .args(command.arguments)
            .output()?)
    }
    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        Err(skillet_vm::Error::Invalid("fixture does not upload".into()))
    }
}
fn run_guest(host: &str) -> Result<()> {
    use skillet_workstation::deployment;
    use std::os::unix::fs::PermissionsExt as _;
    let local = Local;
    deployment::prepare_image_apply(&local, false)?;
    let refused = deployment::prepare_image_apply(&local, false).is_err();
    deployment::finish_image_apply(&local)?;
    if !refused {
        return Err("concurrent apply was accepted".into());
    }
    println!("Concurrent apply refused without stealing the live owner lock");
    deployment::prepare_image_apply(&local, false)?;
    deployment::finish_image_apply(&local)?;
    println!("Apply lock reusable after owner completion");
    let token = uuid::Uuid::new_v4().simple().to_string();
    let binary = format!("/var/usrlocal/bin/.skillet-remote-apply-{token}");
    let unit = "skillet-release-failure-fixture.service";
    let unit_path = format!("/run/systemd/system/{unit}");
    if Path::new(&unit_path).exists() {
        return Err("fixture unit already exists".into());
    }
    let previous = fs::read(skillet_cli_common::promotion::SELECTION).ok();
    let result = (|| -> Result<()> {
        fs::copy("/usr/bin/false", &binary)?;
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755))?;
        fs::write(
            &unit_path,
            "[Service]\nType=oneshot\nExecStart=/usr/bin/true\n",
        )?;
        if !Command::new("systemctl")
            .arg("daemon-reload")
            .status()?
            .success()
        {
            return Err("reload failed".into());
        }
        if deployment::activate_with_runner(&local, unit, &binary, &token, &[], host).is_ok() {
            return Err("failed activation accepted".into());
        }
        if fs::read(skillet_cli_common::promotion::SELECTION).ok() != previous {
            return Err("failure changed selected executable".into());
        }
        println!("Failed oneshot refused and previous selection preserved");
        let override_path =
            format!("/run/systemd/system/{unit}.d/zzzz-skillet-remote-apply-{token}.conf");
        if Path::new(&override_path).exists() {
            return Err("temporary override leaked".into());
        }
        println!("Temporary executable override removed after activation failure");
        Ok(())
    })();
    let _ = Command::new("systemctl").args(["stop", unit]).status();
    let _ = Command::new("systemctl")
        .args(["reset-failed", unit])
        .status();
    fs::remove_file(unit_path)?;
    fs::remove_file(binary)?;
    let _ = Command::new("systemctl").arg("daemon-reload").status();
    result
}

use anyhow::{anyhow, Context, Result};
use clap::{CommandFactory as _, FromArgMatches as _, Parser};
use skillet_cli_common::hosts::ApplyPhase;
use std::{fs, io::Write as _, path::PathBuf, process::Command};
use tracing::info;

mod apply;
mod auth;
mod installation;
mod local_transport;
mod root_recovery;
mod secret_delivery;
mod secret_output;
mod ssh;
mod update;
mod vm;
mod vm_encryption;

#[derive(Parser, Debug)]
#[command(author, version = skillet_cli_common::version::version(), about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
    /// Show debug diagnostics in addition to command progress
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    verbose: bool,
    /// Show warnings and errors only
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// Check, activate or recover verified release updates without vault access
    Update {
        #[command(subcommand)]
        command: update::Commands,
    },
    /// Run controlled guest kernel activation
    Kexec {
        #[command(subcommand)]
        command: skillet_cli_common::kexec::runtime::Commands,
    },
    /// Assemble a deterministic public image tree from matching clean binaries
    Image {
        host: String,
        #[arg(long)]
        source_revision: String,
        #[arg(long)]
        generic_binary: PathBuf,
        #[arg(long)]
        host_binary: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    /// Manage temporary workstation authentication caches
    Auth {
        #[command(subcommand)]
        command: auth::Commands,
    },
    /// Initialize or back up the guest Gokapi installation
    Gokapi {
        #[command(subcommand)]
        command: skillet_cli_common::gokapi_runtime::Commands,
    },
    /// Prepare, back up or restore the guest Partiu application
    Partiu {
        #[command(subcommand)]
        command: skillet_cli_common::partiu_runtime::Commands,
    },
    /// Reconcile the guest's linked Arr stack
    Media {
        #[command(subcommand)]
        command: skillet_cli_common::media_runtime::Commands,
    },
    /// Back up or restore an application-owned PostgreSQL database
    Postgres {
        #[command(subcommand)]
        command: skillet_cli_common::postgres_runtime::Commands,
    },
    /// Back up or restore coordinated `AirTrail` database and uploads
    Airtrail {
        #[command(subcommand)]
        command: skillet_cli_common::airtrail_runtime::Commands,
    },
    /// Export the guest `UniFi` automatic backups
    Unifi {
        #[command(subcommand)]
        command: skillet_cli_common::unifi_runtime::Commands,
    },
    /// Manage the guest Home Assistant installation and native backup export
    Homeassistant {
        #[command(subcommand)]
        command: skillet_cli_common::homeassistant_runtime::Commands,
    },
    /// Serve an explicitly declared private host-loopback UI upstream
    UiProxy {
        #[command(subcommand)]
        command: skillet_cli_common::host_ui_proxy::Commands,
    },
    /// Initialize missing guest Syncthing configuration
    Syncthing {
        #[command(subcommand)]
        command: skillet_cli_common::syncthing_runtime::Commands,
    },
    /// Handle the Argon One case power button and shutdown signal
    ArgonPower {
        #[command(subcommand)]
        command: skillet_cli_common::argon_power::Commands,
    },
    /// Reconcile the selected host's Argon One fan duty
    ArgonFan {
        #[arg(long)]
        host: String,
    },
    /// Collect guest service metrics without unlocking the vault
    Metrics {
        #[command(subcommand)]
        command: skillet_cli_common::MetricsCommands,
    },
    /// Run the guest private UI authorization endpoint
    TailnetUi {
        #[command(subcommand)]
        command: skillet_cli_common::TailnetUiCommands,
    },
    /// Prepare physical installation media and manage initial TPM enrollment
    Install {
        #[command(subcommand)]
        command: installation::Commands,
    },
    /// Finalize interactive administrative access on this guest
    Access {
        #[command(subcommand)]
        command: skillet_cli_common::access::AccessCommands,
    },
    /// Prepare guest SMTP runtime credentials
    Smtp {
        #[command(subcommand)]
        command: skillet_cli_common::SmtpCommands,
    },
    /// Manage host secrets backed by `KeePassXC`
    #[command(name = "secrets", visible_alias = "secret")]
    Secret {
        #[command(subcommand)]
        command: SecretCommands,
    },
    /// Stage a guest credential batch using the temporary apply runner.
    #[command(hide = true)]
    CredentialBatch { unit: String },
    /// Apply locally, or deliver credentials and apply all declared services over SSH
    Apply(apply::Args),
    /// Run the real-runtime smoke scenario against a disposable VM
    Test {
        #[command(subcommand)]
        command: TestCommands,
    },
}

#[derive(clap::Subcommand, Debug)]
enum SecretCommands {
    /// Audit required and unused entries without changing the vault or providers
    Check(SecretCheckArgs),
    /// Stage host credentials; optionally activate their consumer
    Deliver(SecretDeliverArgs),
    /// Verify and cache the `KeePassXC` password for this session
    Unlock(SecretUnlockArgs),
    /// Remove the cached vault password from the kernel keyring
    Lock(SecretLockArgs),
    /// Enroll a production recovery passphrase and archive its LUKS header
    RootRecoveryKey(RootRecoveryArgs),
}

#[derive(clap::Args, Debug)]
struct RootRecoveryArgs {
    hostname: String,
    #[command(flatten)]
    vault: SecretUnlockArgs,
    #[arg(long)]
    target: String,
    /// Override SSH config port
    #[arg(long)]
    port: Option<u16>,
    /// SSH private key; omitted uses OpenSSH configuration, default keys and agent
    #[arg(long)]
    identity: Option<PathBuf>,
    /// Override recorded host keys; omitted uses OpenSSH settings
    #[arg(long)]
    known_hosts: Option<PathBuf>,
}
#[derive(clap::Args, Debug)]
struct VmRecoveryArgs {
    #[command(flatten)]
    target: VmTargetArgs,
    #[command(flatten)]
    vault: SecretUnlockArgs,
}
#[derive(clap::Args, Debug)]
struct SecretCheckArgs {
    /// Check requirements for this host; defaults to all declared profiles
    #[arg(long)]
    host: Option<String>,
    #[arg(long, value_enum, default_value_t = UiEnvironmentName::Production)]
    environment: UiEnvironmentName,
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
struct SecretUnlockArgs {
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
struct SecretLockArgs {
    #[arg(long)]
    database: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
struct SecretDeliverArgs {
    /// Public ingress IP or existing DNS hostname; repeat for IPv4 and IPv6
    #[arg(long)]
    public_target: Vec<String>,
    /// Publish final public DNS aliases; omitted prepares only machine-specific DNS
    #[arg(long)]
    publish_public_aliases: bool,
    #[arg(skip)]
    publish_public_service: Vec<String>,
    /// Canonical host profile and default SSH alias
    hostname: String,
    #[arg(value_parser = ["pihole", "pihole-dns", "tailscale", "caddy", "ddns", "datadog", "smtp", "network", "syncthing", "homeassistant", "joplin", "airtrail", "media", "gokapi", "partiu"])]
    service: String,
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
    /// `KeePassXC` environment to use for service configuration
    #[arg(long, value_enum, default_value_t = UiEnvironmentName::Production)]
    environment: UiEnvironmentName,
    /// Deliver to the current host with sudo instead of SSH
    #[arg(long, conflicts_with_all = ["target", "port", "identity", "known_hosts"])]
    local: bool,
    /// Override SSH destination: HOST, alias, or USER@HOST
    #[arg(long)]
    target: Option<String>,
    /// Override SSH config port
    #[arg(long)]
    port: Option<u16>,
    /// SSH private key; omitted uses OpenSSH configuration, default keys and agent
    #[arg(long)]
    identity: Option<PathBuf>,
    /// Override recorded host keys; omitted uses OpenSSH settings
    #[arg(long)]
    known_hosts: Option<PathBuf>,
    /// Explicitly start the consuming apply unit after credential delivery
    #[arg(long)]
    activate: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
enum UiEnvironmentName {
    Production,
    Test,
}

impl UiEnvironmentName {
    fn policy(self) -> skillet_workstation::provisioning_policy::ProvisioningPolicy {
        use skillet_workstation::provisioning_policy::{Environment, ProvisioningPolicy};
        match self {
            Self::Production => ProvisioningPolicy::new(Environment::Production),
            Self::Test => ProvisioningPolicy::new(Environment::Test),
        }
    }
}

#[derive(clap::Subcommand, Debug)]
enum TestCommands {
    /// Apply a selected configuration phase twice in a disposable Podman container
    Run(ContainerArgs),
    /// Exercise the real-systemd VM scenario using an explicit disposable SSH target
    Smoke(SmokeArgs),
    /// Create or destroy a disposable host VM
    Vm {
        #[command(subcommand)]
        command: VmCommands,
    },
}

#[derive(clap::Subcommand, Debug)]
enum VmCommands {
    /// Verify encrypted root, save disposable recovery artifacts and cold-boot it
    EncryptionCheck(VmTargetArgs),
    /// Save this instance recovery passphrase and LUKS header in `KeePassXC`
    RecoveryKey(VmRecoveryArgs),
    /// Provision a disposable host VM and wait for it to become ready
    Create(VmCreateArgs),
    /// Destroy a disposable host VM and remove its temporary key and artifacts
    Destroy(VmDestroyArgs),
    /// List available host templates and their recorded disposable VMs
    List(VmListArgs),
    /// Inspect the UUID and disks recorded for an owned disposable VM
    Status(VmTargetArgs),
    /// Reboot a retained, owned disposable VM
    Reboot(VmTargetArgs),
    /// Open an interactive SSH shell to a retained, owned disposable VM
    Ssh(VmSshArgs),
    /// Read bootstrap and Skillet journals from a retained VM
    Logs(VmTargetArgs),
    /// Verify signed boot and apply the captured base/user environment
    Ready(VmTargetArgs),
    /// Compatibility adapter for the former `RUN_DIR` readiness helper
    #[command(hide = true)]
    ReadyDirectory(VmDirectoryArgs),
    /// Provision Pi-hole and enroll the disposable VM in Tailscale
    Provision(VmProvisionArgs),
    /// Install the current host binary on a retained disposable VM
    Update(VmDestroyArgs),
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum RootProfileName {
    Unencrypted,
    Tpm,
}

impl RootProfileName {
    fn policy(self) -> skillet_vm::install::RootProfile {
        match self {
            Self::Unencrypted => skillet_vm::install::RootProfile::Unencrypted,
            Self::Tpm => skillet_vm::install::RootProfile::Tpm,
        }
    }
}

#[derive(clap::Args, Debug)]
struct VmCreateArgs {
    /// Root storage policy; TPM requires UEFI Secure Boot and a virtual TPM
    #[arg(long, value_enum, default_value_t = RootProfileName::Unencrypted)]
    root_profile: RootProfileName,
    hostname: String,
    instance: String,
    #[arg(long, default_value_t = 2201)]
    port: u16,
    /// Use a specific Fedora `CoreOS` QEMU image instead of selecting the cached image
    #[arg(long)]
    image: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
struct VmTargetArgs {
    hostname: String,
    instance: String,
}

#[derive(clap::Args, Debug)]
struct VmSshArgs {
    #[command(flatten)]
    target: VmTargetArgs,
    /// Forward a workstation localhost TCP port to guest localhost (repeatable)
    #[arg(long, value_name = "LOCAL:GUEST")]
    forward: Vec<skillet_vm::transport::LoopbackForward>,
}

#[derive(clap::Args, Debug)]
struct VmDirectoryArgs {
    run_dir: PathBuf,
}

#[derive(clap::Args, Debug)]
struct VmDestroyArgs {
    hostname: String,
    instance: String,
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
// These CLI switches select independent optional provisioning operations.
#[allow(clippy::struct_excessive_bools)]
struct VmProvisionArgs {
    /// Ingress IP or DNS hostname (test accepts LAN IPs); repeat for IPv4 and IPv6
    #[arg(long, requires = "with_ui")]
    public_target: Vec<String>,
    /// Publish final public DNS aliases; omitted prepares only machine-specific DNS
    #[arg(long, requires = "with_ui")]
    publish_public_aliases: bool,
    /// Configure only SMTP (isolated capture unless --live-smtp is supplied)
    #[arg(long)]
    smtp_only: bool,
    /// Explicitly deliver real provider credentials; requires a fresh SMTP-only VM
    #[arg(long, requires = "smtp_only")]
    live_smtp: bool,
    hostname: String,
    instance: String,
    /// Also provision private UI DNS, Caddy, and disposable Cloudflare credentials
    #[arg(long)]
    with_ui: bool,
    /// Provision public DDNS records from test-environment `KeePassXC` config
    #[arg(long)]
    with_ddns: bool,
    /// Deliver private DNS records from the test environment (never physical network addresses)
    #[arg(long)]
    with_pihole_dns: bool,
    /// Deliver the shared Datadog key and enable test-tagged VM telemetry
    #[arg(long)]
    with_datadog: bool,
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
    /// Rotate a native Pi-hole password (unused with identity-protected Pi-hole)
    #[arg(long)]
    rotate: bool,
}

#[derive(clap::Args, Debug)]
struct VmListArgs {
    hostname: Option<String>,
}

#[derive(clap::Args, Debug)]
struct ContainerArgs {
    hostname: String,
    /// Configuration phase (defaults to base because full apply may require host mounts)
    #[arg(long, value_enum, default_value = "base")]
    phase: ApplyPhase,
    #[arg(long, default_value = "fedora:latest")]
    image: String,
    #[arg(long)]
    inspect: bool,
}

#[derive(clap::Args, Debug)]
struct SmokeArgs {
    /// Host profile from the recorded disposable VM
    hostname: String,
    /// Recorded disposable VM instance
    #[arg(long, default_value = "smoke")]
    instance: String,
    /// Optional target override; must match the recorded disposable VM
    #[arg(long)]
    target: Option<String>,
    /// SSH port
    #[arg(long)]
    port: Option<u16>,
    /// SSH private key (defaults to the key generated for `test vm create`)
    #[arg(long)]
    identity: Option<PathBuf>,
    /// Also verify and repeat-apply the selected host's provisioned applications
    #[arg(long)]
    with_applications: bool,
    /// Stop after persisting the pre-reboot checkpoint to exercise recovery
    #[arg(long, hide = true)]
    interrupt_before_reboot: bool,
}

fn main() -> Result<()> {
    skillet_cli_common::promotion::exec_selected("skillet")?;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--image-build-ancestry"))
    {
        print!("{}", skillet_cli_common::promotion::BUILD_ANCESTRY);
        return Ok(());
    }
    let matches = Args::command().get_matches();
    let args = Args::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    skillet_cli_common::logging::init(args.verbose, args.quiet)
        .context("setting default subscriber failed")?;
    let command = skillet_cli_common::logging::command_path(&matches);
    skillet_cli_common::logging::run(&command, || dispatch(args.command))
}

fn dispatch(command: Commands) -> Result<()> {
    match command {
        Commands::CredentialBatch { unit } => {
            skillet_cli_common::update_guard::check()?;
            skillet_core::credential_install::install_batch(&unit, false)?;
        }
        Commands::Image {
            host,
            source_revision,
            generic_binary,
            host_binary,
            output,
        } => {
            skillet_workstation::image::export(
                &host,
                &source_revision,
                &generic_binary,
                &host_binary,
                &output,
            )?;
        }
        Commands::Gokapi { command } => skillet_cli_common::gokapi_runtime::dispatch(command)?,
        Commands::Partiu { command } => skillet_cli_common::partiu_runtime::dispatch(command)?,
        Commands::Media { command } => skillet_cli_common::media_runtime::dispatch(command)?,
        Commands::Postgres { command } => skillet_cli_common::postgres_runtime::dispatch(command)?,
        Commands::Airtrail { command } => skillet_cli_common::airtrail_runtime::dispatch(command)?,
        Commands::Unifi { command } => skillet_cli_common::unifi_runtime::dispatch(command)?,
        Commands::Homeassistant { command } => {
            skillet_cli_common::homeassistant_runtime::dispatch(&command)?;
        }
        Commands::UiProxy { command } => {
            skillet_cli_common::host_ui_proxy::dispatch(command)?;
        }
        Commands::Syncthing { command } => {
            skillet_cli_common::syncthing_runtime::dispatch(command)?;
        }
        Commands::Kexec { command } => skillet_cli_common::kexec::runtime::dispatch(command)?,
        Commands::ArgonPower { command } => skillet_cli_common::argon_power::dispatch(command)?,
        Commands::ArgonFan { host } => skillet_cli_common::run_argon_fan(&host)?,
        Commands::Metrics { command } => skillet_cli_common::run_metrics(command)?,
        Commands::TailnetUi { command } => skillet_cli_common::run_tailnet_ui(command)?,
        Commands::Install { command } => installation::dispatch(command)?,
        Commands::Access { command } => skillet_cli_common::access::dispatch(command)?,
        Commands::Smtp {
            command: skillet_cli_common::SmtpCommands::Prepare,
        } => skillet_cli_common::prepare_smtp()?,
        Commands::Secret {
            command: SecretCommands::Check(args),
        } => secret_delivery::check_vault(&args)?,
        Commands::Secret {
            command: SecretCommands::Deliver(args),
        } => {
            secret_delivery::deliver_from_vault(&args)?;
        }
        Commands::Secret {
            command: SecretCommands::Unlock(args),
        } => secret_delivery::unlock_vault(args.database.as_deref(), args.key_file.as_deref())?,
        Commands::Secret {
            command: SecretCommands::RootRecoveryKey(args),
        } => root_recovery::production(&args)?,
        Commands::Secret {
            command: SecretCommands::Lock(args),
        } => secret_delivery::lock_vault(args.database.as_deref())?,
        Commands::Auth { command } => auth::dispatch(&command)?,
        Commands::Update { command } => update::dispatch(command)?,
        Commands::Apply(args) => apply::dispatch(&args)?,
        Commands::Test {
            command: TestCommands::Run(args),
        } => run_container_test(&args)?,
        Commands::Test {
            command: TestCommands::Smoke(args),
        } => run_smoke(&args)?,
        Commands::Test {
            command: TestCommands::Vm { command },
        } => run_vm_command(command)?,
    }
    Ok(())
}

fn run_vm_command(command: VmCommands) -> Result<()> {
    match command {
        VmCommands::EncryptionCheck(args) => vm_encryption::check(&args)?,
        VmCommands::RecoveryKey(args) => root_recovery::vm(&args)?,
        VmCommands::Create(args) => run_vm_create(&args)?,
        VmCommands::Destroy(args) => run_vm_destroy(&args)?,
        VmCommands::List(args) => run_vm_list(&args)?,
        VmCommands::Status(args) => vm::status(&args)?,
        VmCommands::Reboot(args) => vm::reboot(&args)?,
        VmCommands::Ssh(args) => vm::ssh(&args)?,
        VmCommands::Logs(args) => vm::logs(&args)?,
        VmCommands::Ready(args) => vm::ready(&args)?,
        VmCommands::ReadyDirectory(args) => vm::ready_directory(&args)?,
        VmCommands::Provision(args) => secret_delivery::provision_vm(&args)?,
        VmCommands::Update(args) => run_vm_update(&args)?,
    }
    Ok(())
}

fn run_smoke(args: &SmokeArgs) -> Result<()> {
    let root = workspace_root()?;
    let profile = skillet_hosts::profile_for_name(&args.hostname)
        .ok_or_else(|| anyhow!("unknown host profile: {}", args.hostname))?;
    if profile.signed_image.is_none() || !profile.requires_data_mount {
        return Err(anyhow!(
            "host {} does not declare the boot and storage capabilities required by VM smoke",
            args.hostname
        ));
    }
    let butane = butane_root()?;
    let run_identity = skillet_vm::RunIdentity::new(&args.hostname, &args.instance)?;
    let store = skillet_vm::ManifestStore::new(&butane.join("runs"), skillet_vm::current_uid())?;
    let _lock = store.lock(&run_identity)?;
    let run = store.load(&run_identity)?;
    if run.phase != skillet_vm::Phase::Ready {
        return Err(anyhow!(
            "run `{} {}` must be ready before smoke",
            args.hostname,
            args.instance
        ));
    }
    let deployed_hashes = run.deployed.as_ref().ok_or_else(|| {
        anyhow!("ready VM has no recorded deployed artifact hashes; rerun `test vm ready`")
    })?;
    let target = format!("{}@{}", run.ssh.user, run.ssh.address);
    if args
        .target
        .as_ref()
        .is_some_and(|provided| provided != &target)
    {
        return Err(anyhow!(
            "--target must match the SSH target recorded in the VM manifest: {target}"
        ));
    }
    if args.port.is_some_and(|port| port != run.ssh.port) {
        return Err(anyhow!(
            "--port must match the SSH port recorded in the VM manifest: {}",
            run.ssh.port
        ));
    }
    let identity = if let Some(path) = &args.identity {
        if !path.is_file() {
            return Err(anyhow!("SSH key not found at {}", path.display()));
        }
        if std::fs::canonicalize(path)? != std::fs::canonicalize(&run.ssh.identity)? {
            return Err(anyhow!(
                "--identity must match the SSH key recorded in the VM manifest"
            ));
        }
        path.clone()
    } else {
        run.ssh.identity.clone()
    };
    if !identity.is_file() {
        return Err(anyhow!(
            "SSH key not found at {}; create the VM with `skillet test vm create {} {}`",
            identity.display(),
            args.hostname,
            args.instance
        ));
    }
    let host_binary = format!("/var/usrlocal/bin/skillet-{}", run.identity.host());
    let credentials_required = profile.requires_full_apply_credentials();
    let binary = std::env::current_exe().context("locating the running Skillet binary failed")?;
    let (fixture_artifact, fixture_hash, cargo_target, cargo_profile) =
        build_smoke_fixture(&root, &binary)?;
    info!(
        target = cargo_target,
        profile = cargo_profile,
        generic_sha256 = deployed_hashes.generic,
        host_sha256 = deployed_hashes.host,
        fixture_sha256 = fixture_hash,
        "Resolved smoke binaries"
    );
    let guest_script = root.join("integration_tests/smoke-guest.sh");
    if !guest_script.is_file() {
        return Err(anyhow!(
            "smoke guest assertions not found at {}",
            guest_script.display()
        ));
    }
    SmokeLifecycle {
        butane: &butane,
        store: &store,
        run: &run,
        fixture: &fixture_artifact,
        fixture_hash: &fixture_hash,
        guest_script: &guest_script,
        host_binary: &host_binary,
        credentials_required,
        with_applications: args.with_applications,
        interrupt_before_reboot: args.interrupt_before_reboot,
    }
    .run()
}

struct SmokeLifecycle<'a> {
    butane: &'a std::path::Path,
    store: &'a skillet_vm::ManifestStore,
    run: &'a skillet_vm::VmRun,
    fixture: &'a std::path::Path,
    fixture_hash: &'a str,
    guest_script: &'a std::path::Path,
    host_binary: &'a str,
    credentials_required: bool,
    with_applications: bool,
    interrupt_before_reboot: bool,
}

impl SmokeLifecycle<'_> {
    fn run(&self) -> Result<()> {
        use skillet_vm::{
            backend::{VirshBackend, VmBackend},
            transport::{HostKeyPolicy, OwnershipCheckedTransport},
        };
        let backend = VirshBackend::for_run(self.run, &self.butane.join("bin/virsh"))?;
        let ownership_run = self.run.clone();
        let ownership = || -> skillet_vm::Result<()> {
            backend
                .inspect(&ownership_run)?
                .ok_or_else(|| skillet_vm::Error::Invalid("owned VM domain is absent".into()))?
                .validate_owned(&ownership_run)
        };
        ownership()?;

        let base =
            skillet_vm::transport::SshTransport::new(self.run.ssh.clone(), HostKeyPolicy::Verify)?;
        let transport = OwnershipCheckedTransport::new(&base, &ownership);
        self.install_and_verify(&transport)?;
        let boot_before = guest_text(&transport, "cat", &["/proc/sys/kernel/random/boot_id"])?;
        if self.with_applications {
            self.write_persistence_marker(&transport)?;
        }
        self.run_guest_phase(&transport, "before-reboot")?;

        let run = self.store.mark_reboot_pending(&self.run.identity)?;
        if self.interrupt_before_reboot {
            return Err(anyhow!(
                "injected interruption after persisting the pre-reboot checkpoint"
            ));
        }
        ownership()?;
        backend.reboot(&run)?;
        ownership()?;
        Self::wait_for_new_boot(&run, &ownership, &boot_before)?;
        self.run_guest_phase(&transport, "after-reboot")?;

        if self.with_applications {
            self.check_applications(&transport, &ownership)?;
            smoke_guest_command(
                &transport,
                "sudo",
                &["-n", "rm", "-f", "--", &self.persistence_marker_path()],
            )?;
        }

        vm::ready_locked(self.butane, self.store, &self.run.identity)?;
        if self.store.load(&self.run.identity)?.phase != skillet_vm::Phase::Ready {
            return Err(anyhow!(
                "VM readiness did not restore the Ready phase after smoke"
            ));
        }
        Ok(())
    }

    fn install_and_verify(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
    ) -> Result<()> {
        for (source, destination) in [
            (self.fixture, "/var/tmp/skillet-smoke-fixture"),
            (self.guest_script, "/var/tmp/skillet-smoke-guest.sh"),
        ] {
            transport.upload(source, destination)?;
        }
        smoke_guest_command(
            transport,
            "sudo",
            &[
                "-n",
                "install",
                "-m",
                "0755",
                "/var/tmp/skillet-smoke-fixture",
                "/var/usrlocal/bin/skillet-smoke-fixture",
            ],
        )?;
        verify_guest_hash(
            transport,
            "/var/usrlocal/bin/skillet-smoke-fixture",
            self.fixture_hash,
        )?;
        let deployed = self
            .run
            .deployed
            .as_ref()
            .ok_or_else(|| anyhow!("VM has no deployed artifact hashes"))?;
        verify_guest_hash(transport, "/var/usrlocal/bin/skillet", &deployed.generic)?;
        verify_guest_hash(
            transport,
            &format!("/var/usrlocal/bin/skillet-{}", self.run.identity.host()),
            &deployed.host,
        )
    }

    fn run_guest_phase(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
        phase: &str,
    ) -> Result<()> {
        let credentials = if self.credentials_required {
            "yes"
        } else {
            "no"
        };
        smoke_guest_command(
            transport,
            "sudo",
            &[
                "-n",
                "bash",
                "/var/tmp/skillet-smoke-guest.sh",
                phase,
                self.host_binary,
                credentials,
            ],
        )
    }

    fn persistence_marker_path(&self) -> String {
        format!(
            "/var/lib/data/.skillet-smoke-{}-{}.marker",
            self.run.identity.host(),
            self.run.identity.instance()
        )
    }

    fn write_persistence_marker(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
    ) -> Result<()> {
        use skillet_vm::transport::GuestCommand;
        const MARKER: &[u8] = b"skillet disposable application persistence check\n";
        smoke_guest_command(
            transport,
            "sudo",
            &["-n", "rm", "-f", "--", &self.persistence_marker_path()],
        )?;
        let output = transport.execute(
            &GuestCommand {
                program: "sudo",
                arguments: &["-n", "tee", &self.persistence_marker_path()],
            },
            Some(MARKER),
        )?;
        if !output.status.success() {
            return Err(anyhow!("writing disposable persistence marker failed"));
        }
        Ok(())
    }

    fn verify_persistence_marker(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
    ) -> Result<()> {
        use sha2::{Digest as _, Sha256};
        let expected = hex::encode(Sha256::digest(
            b"skillet disposable application persistence check\n",
        ));
        verify_guest_hash(transport, &self.persistence_marker_path(), &expected)
    }

    fn check_applications(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
        ownership: &dyn Fn() -> skillet_vm::Result<()>,
    ) -> Result<()> {
        let profile = skillet_hosts::profile_for_name(self.run.identity.host())
            .ok_or_else(|| anyhow!("unknown host acceptance profile"))?;
        let plan = profile.acceptance_plan();
        if plan.requires_data_mount {
            let mount = guest_text(
                transport,
                "findmnt",
                &["-n", "-o", "FSTYPE,FSROOT", "--mountpoint", "/var/lib/data"],
            )?;
            require_data_mount(&mount)?;
        }
        self.verify_persistence_marker(transport)?;
        let first = application_snapshot(transport, ownership, &plan)?;
        self.repeat_host_apply(transport, &profile)?;
        let second = application_snapshot(transport, ownership, &plan)?;
        if first != second {
            let changed = first
                .iter()
                .zip(&second)
                .filter(|(before, after)| before != after)
                .map(|(before, _)| application_state_label(before))
                .collect::<Vec<_>>();
            return Err(anyhow!(
                "repeat host apply changed declared application runtime state: {}",
                changed.join(", ")
            ));
        }
        tracing::info!(
            services = ?plan.services.iter().map(|service| service.unit.as_str()).collect::<Vec<_>>(),
            "Host application acceptance passed"
        );
        println!(
            "Application acceptance passed for: {}",
            plan.services
                .iter()
                .map(|service| service.unit.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }

    fn repeat_host_apply(
        &self,
        transport: &impl skillet_vm::transport::GuestTransport,
        profile: &skillet_hosts::HostProfile,
    ) -> Result<()> {
        if profile.requires_full_apply_credentials() {
            smoke_guest_command(
                transport,
                "sudo",
                &["-n", "systemctl", "restart", "skillet-full-apply.service"],
            )?;
        } else {
            smoke_guest_command(
                transport,
                "sudo",
                &["-n", self.host_binary, "apply", "--phase", "full"],
            )?;
        }
        if profile.services.iter().any(|service| service.ui.is_some()) {
            smoke_guest_command(
                transport,
                "sudo",
                &["-n", "systemctl", "restart", "skillet-caddy-apply.service"],
            )?;
        }
        if profile.supports_service("media") {
            smoke_guest_command(
                transport,
                "sudo",
                &["-n", "systemctl", "restart", "skillet-media-apply.service"],
            )?;
        }
        Ok(())
    }

    fn wait_for_new_boot(
        run: &skillet_vm::VmRun,
        ownership: &dyn Fn() -> skillet_vm::Result<()>,
        boot_before: &str,
    ) -> Result<()> {
        use skillet_vm::transport::{HostKeyPolicy, OwnershipCheckedTransport};
        use std::time::{Duration, Instant};
        let mut probe =
            skillet_vm::transport::SshTransport::new(run.ssh.clone(), HostKeyPolicy::Verify)?;
        probe.timeout = Duration::from_secs(15);
        let checked = OwnershipCheckedTransport::new(&probe, ownership);
        let deadline = Instant::now() + Duration::from_mins(4);
        loop {
            ownership()?;
            match guest_text(&checked, "cat", &["/proc/sys/kernel/random/boot_id"]) {
                Ok(boot_after) if boot_after != boot_before => return Ok(()),
                Ok(_) | Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_secs(5));
                }
                Ok(_) => return Err(anyhow!("VM did not return from reboot within 240 seconds")),
                Err(error) => {
                    ownership()?;
                    if Instant::now() >= deadline {
                        return Err(anyhow!(
                            "VM did not return from reboot within 240 seconds: {error}"
                        ));
                    }
                    std::thread::sleep(Duration::from_secs(5));
                }
            }
        }
    }
}

fn application_state_label(state: &str) -> &str {
    let mut fields = state.split(':');
    match fields.next() {
        Some("container" | "unit" | "config" | "bind" | "listener") => {
            fields.next().unwrap_or("unknown")
        }
        Some(name) => name,
        None => "unknown",
    }
}

fn application_snapshot(
    transport: &impl skillet_vm::transport::GuestTransport,
    ownership: &dyn Fn() -> skillet_vm::Result<()>,
    plan: &skillet_hosts::HostAcceptancePlan,
) -> Result<Vec<String>> {
    application_snapshot_with_probe_timeout(
        transport,
        ownership,
        plan,
        std::time::Duration::from_mins(2),
    )
}

fn application_snapshot_with_probe_timeout(
    transport: &impl skillet_vm::transport::GuestTransport,
    ownership: &dyn Fn() -> skillet_vm::Result<()>,
    plan: &skillet_hosts::HostAcceptancePlan,
    probe_timeout: std::time::Duration,
) -> Result<Vec<String>> {
    let mut snapshot = Vec::new();
    for service in &plan.services {
        ownership()?;
        let unit_state = check_unit_active(transport, &service.unit, probe_timeout)?;
        if unit_state != "active" {
            return Err(anyhow!(
                "declared service unit {} is not active",
                service.unit
            ));
        }
        snapshot.push(format!("unit:{}:{unit_state}", service.unit));
        if let Some(container) = &service.container {
            snapshot.push(check_container(transport, service, container)?);
        }
        for listener in &service.listeners {
            check_listener(
                transport,
                service.container.as_deref(),
                *listener,
                probe_timeout,
            )?;
            snapshot.push(format!(
                "listener:{:?}:{}",
                listener.protocol, listener.port
            ));
        }
        if let Some(health) = check_health(transport, service.health_probe)? {
            snapshot.push(health);
        }
    }
    Ok(snapshot)
}

fn check_unit_active(
    transport: &impl skillet_vm::transport::GuestTransport,
    unit: &str,
    timeout: std::time::Duration,
) -> Result<String> {
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + timeout;
    loop {
        let output = transport.execute(
            &skillet_vm::transport::GuestCommand {
                program: "systemctl",
                arguments: &["is-active", unit],
            },
            None,
        )?;
        let last_state = String::from_utf8(output.stdout)
            .context("systemd service state was not UTF-8")?
            .trim()
            .to_string();
        if output.status.success() && last_state == "active" {
            return Ok(last_state);
        }
        if Instant::now() >= deadline {
            return Err(anyhow!(
                "declared service unit {unit} did not become active within 120 seconds (last state: {last_state})"
            ));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn require_data_mount(observed: &str) -> Result<()> {
    if observed != "btrfs /data" {
        return Err(anyhow!(
            "host data mount differs from the profile expectation"
        ));
    }
    Ok(())
}

fn check_container(
    transport: &impl skillet_vm::transport::GuestTransport,
    service: &skillet_hosts::AcceptanceService,
    container: &str,
) -> Result<String> {
    use std::fmt::Write as _;
    let inspect = guest_text(
        transport,
        "sudo",
        &[
            "-n",
            "podman",
            "inspect",
            "--format",
            "{{.State.Running}}|{{.HostConfig.NetworkMode}}|{{.Id}}|{{json .NetworkSettings.Networks}}|{{range .Mounts}}{{.Source}};{{end}}",
            container,
        ],
    )?;
    let fields = inspect.splitn(5, '|').collect::<Vec<_>>();
    if fields.len() != 5 || fields[0] != "true" {
        return Err(anyhow!("declared container {container} is not running"));
    }
    if let Some(expected) = &service.network_mode {
        let actual_networks: serde_json::Value = serde_json::from_str(fields[3])
            .context("Podman returned invalid network inspection JSON")?;
        let network_matches = if expected == "host" {
            fields[1] == "host"
        } else {
            actual_networks
                .as_object()
                .is_some_and(|networks| networks.contains_key(expected))
        };
        if !network_matches {
            return Err(anyhow!(
                "container {container} has an unexpected network attachment"
            ));
        }
    }
    let mut state = format!(
        "container:{container}:{}:{}:{}",
        fields[1], fields[2], fields[3]
    );
    for path in &service.bind_paths {
        if !fields[4].split(';').any(|source| source == path) {
            return Err(anyhow!(
                "container {container} does not mount declared path {path}"
            ));
        }
        if let Some(owner_expectation) = &service.owner {
            use skillet_hosts::AcceptanceOwner;
            let (format, expected) = match owner_expectation {
                AcceptanceOwner::Named { user, group } => {
                    let uid = guest_text(transport, "id", &["-u", user])?
                        .parse::<u32>()
                        .context("resolving declared data owner UID")?;
                    let group_record = guest_text(transport, "getent", &["group", group])?;
                    let gid = group_record
                        .split(':')
                        .nth(2)
                        .ok_or_else(|| anyhow!("resolving declared data owner group GID"))?
                        .parse::<u32>()
                        .context("parsing declared data owner group GID")?;
                    ("%u:%g", format!("{uid}:{gid}"))
                }
                AcceptanceOwner::Numeric { uid, gid } => ("%u:%g", format!("{uid}:{gid}")),
            };
            let owner = guest_text(transport, "sudo", &["-n", "stat", "-c", format, path])?;
            if owner != expected {
                return Err(anyhow!(
                    "data path ownership differs from declaration: {path} (expected {expected}, found {owner})"
                ));
            }
            write!(state, ";bind:{path}:{owner}")?;
        }
    }
    let unit_name = service
        .unit
        .strip_suffix(".service")
        .ok_or_else(|| anyhow!("container service unit has an invalid name"))?;
    let config_path = format!("/etc/containers/systemd/{unit_name}.container");
    let config_hash = guest_text(transport, "sha256sum", &[&config_path])?;
    write!(state, ";config:{config_hash}")?;
    Ok(state)
}

fn check_listener(
    transport: &impl skillet_vm::transport::GuestTransport,
    container: Option<&str>,
    listener: skillet_hosts::AcceptanceListener,
    timeout: std::time::Duration,
) -> Result<()> {
    use skillet_hosts::ListenerProtocol;
    use std::time::{Duration, Instant};
    let protocol = match listener.protocol {
        ListenerProtocol::Tcp => "-lnt",
        ListenerProtocol::Udp => "-lnu",
    };
    let port = format!(":{}", listener.port);
    let deadline = Instant::now() + timeout;
    loop {
        let listening = guest_text(
            transport,
            "sudo",
            &["-n", "ss", "-H", protocol, "sport", "=", &port],
        )?;
        if !listening.is_empty()
            || container.is_some_and(|name| published_listener_ready(transport, name, listener))
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(anyhow!(
                "declared listener on port {} did not appear within 120 seconds",
                listener.port
            ));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

// Podman can publish a port via nftables DNAT without opening a host socket.
fn published_listener_ready(
    transport: &impl skillet_vm::transport::GuestTransport,
    container: &str,
    listener: skillet_hosts::AcceptanceListener,
) -> bool {
    use skillet_hosts::ListenerProtocol;
    let (protocol, flags) = match listener.protocol {
        ListenerProtocol::Tcp => ("tcp", "-lnt"),
        ListenerProtocol::Udp => ("udp", "-lnu"),
    };
    let probe = || -> Result<bool> {
        let published = guest_text(transport, "sudo", &["-n", "podman", "port", container])?;
        let Some(port) = published.lines().find_map(|line| {
            let (source, destination) = line.split_once(" -> ")?;
            let (port, kind) = source.split_once('/')?;
            let (_, host_port) = destination.rsplit_once(':')?;
            (kind == protocol && host_port.parse::<u16>().ok()? == listener.port)
                .then_some(port.parse::<u16>().ok()?)
        }) else {
            return Ok(false);
        };
        let pid = guest_text(
            transport,
            "sudo",
            &[
                "-n",
                "podman",
                "inspect",
                "--format",
                "{{.State.Pid}}",
                container,
            ],
        )?
        .parse::<std::num::NonZeroU32>()?
        .to_string();
        let bound = guest_text(
            transport,
            "sudo",
            &[
                "-n",
                "nsenter",
                "--target",
                &pid,
                "--net",
                "ss",
                "-H",
                flags,
                "sport",
                "=",
                &format!(":{port}"),
            ],
        )?;
        Ok(!bound.is_empty())
    };
    probe().unwrap_or(false)
}

fn check_homeassistant_health(
    transport: &impl skillet_vm::transport::GuestTransport,
) -> Result<Option<String>> {
    smoke_guest_command(
        transport,
        "curl",
        &[
            "--fail",
            "--silent",
            "--retry",
            "55",
            "--retry-connrefused",
            "--retry-delay",
            "2",
            "--retry-max-time",
            "110",
            "--max-time",
            "10",
            "http://127.0.0.1:8123/manifest.json",
        ],
    )
    .context("waiting for the Home Assistant HTTP endpoint")?;
    Ok(Some("health:homeassistant:running".into()))
}

fn check_health(
    transport: &impl skillet_vm::transport::GuestTransport,
    probe: Option<skillet_hosts::HealthProbe>,
) -> Result<Option<String>> {
    use skillet_hosts::HealthProbe;
    match probe {
        Some(HealthProbe::Gokapi) => check_gokapi_health(transport),
        Some(HealthProbe::Plex) => {
            smoke_guest_command(
                transport,
                "sudo",
                &[
                    "-n",
                    "podman",
                    "exec",
                    "plex",
                    "curl",
                    "--fail",
                    "--silent",
                    "--max-time",
                    "15",
                    "http://127.0.0.1:32400/identity",
                ],
            )?;
            Ok(Some("health:plex:running".into()))
        }
        Some(HealthProbe::Jellyfin) => {
            smoke_guest_command(
                transport,
                "sudo",
                &[
                    "-n",
                    "podman",
                    "exec",
                    "jellyfin",
                    "curl",
                    "--fail",
                    "--silent",
                    "--max-time",
                    "15",
                    "http://127.0.0.1:8096/health",
                ],
            )?;
            Ok(Some("health:jellyfin:running".into()))
        }
        Some(HealthProbe::Media) => {
            skillet_workstation::host_apply::activate(
                transport,
                "skillet-media-reconcile.service",
            )?;
            Ok(Some("health:media:connections-passed".into()))
        }
        Some(HealthProbe::Homeassistant) => check_homeassistant_health(transport),
        Some(HealthProbe::FileBrowser) => check_filebrowser_health(transport),
        Some(HealthProbe::Pihole) => {
            smoke_guest_command(
                transport,
                "sudo",
                &["-n", "podman", "exec", "pihole", "pihole", "status"],
            )?;
            Ok(Some("health:pihole:running".into()))
        }
        Some(HealthProbe::Tailscale) => {
            let status = guest_text(
                transport,
                "sudo",
                &[
                    "-n",
                    "podman",
                    "exec",
                    "tailscale",
                    "tailscale",
                    "status",
                    "--json",
                ],
            )?;
            let status: serde_json::Value =
                serde_json::from_str(&status).context("Tailscale returned invalid status JSON")?;
            if status
                .get("BackendState")
                .and_then(serde_json::Value::as_str)
                != Some("Running")
            {
                return Err(anyhow!("Tailscale is not connected"));
            }
            Ok(Some("health:tailscale:running".into()))
        }
        None => Ok(None),
    }
}

fn check_filebrowser_health(
    transport: &impl skillet_vm::transport::GuestTransport,
) -> Result<Option<String>> {
    let inspected = guest_text(
        transport,
        "sudo",
        &[
            "-n",
            "podman",
            "inspect",
            "--format",
            "{{json .NetworkSettings.Networks}}",
            "filebrowser",
        ],
    )?;
    let networks: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&inspected)?;
    if networks.len() != 1 {
        return Err(anyhow!(
            "FileBrowser must have exactly one private backend network"
        ));
    }
    let network = networks
        .values()
        .next()
        .ok_or_else(|| anyhow!("FileBrowser backend absent"))?;
    for field in ["IPAddress", "GlobalIPv6Address"] {
        let address: std::net::IpAddr = network
            .get(field)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| anyhow!("FileBrowser backend address absent"))?
            .parse()?;
        let url = format!("http://{}/health", std::net::SocketAddr::new(address, 8080));
        let reply = guest_text(
            transport,
            "curl",
            &[
                "--noproxy",
                "*",
                "--silent",
                "--show-error",
                "--fail",
                "--max-time",
                "10",
                &url,
            ],
        )?;
        let ready: serde_json::Value = serde_json::from_str(&reply)?;
        if ready.get("message").and_then(serde_json::Value::as_str) != Some("ok") {
            return Err(anyhow!("FileBrowser is not ready"));
        }
        check_filebrowser_backend_isolation(transport, &url)?;
    }
    Ok(Some("health:filebrowser:ready:isolated-dual-stack".into()))
}

fn check_filebrowser_backend_isolation(
    transport: &impl skillet_vm::transport::GuestTransport,
    url: &str,
) -> Result<()> {
    let output = transport.execute(
        &skillet_vm::transport::GuestCommand {
            program: "sudo",
            arguments: &[
                "-n",
                "podman",
                "exec",
                "syncthing",
                "curl",
                "--noproxy",
                "*",
                "--silent",
                "--show-error",
                "--connect-timeout",
                "3",
                "--max-time",
                "5",
                url,
            ],
        },
        None,
    )?;
    // A missing probe executable or malformed command is not isolation evidence.
    if !matches!(output.status.code(), Some(7 | 28)) {
        return Err(anyhow!(
            "FileBrowser backend isolation probe did not reject a sibling application connection"
        ));
    }
    Ok(())
}

fn smoke_guest_command(
    transport: &impl skillet_vm::transport::GuestTransport,
    program: &str,
    arguments: &[&str],
) -> Result<()> {
    let output = transport.execute(
        &skillet_vm::transport::GuestCommand { program, arguments },
        None,
    )?;
    std::io::stdout().write_all(&output.stdout)?;
    std::io::stderr().write_all(&output.stderr)?;
    if !output.status.success() {
        return Err(anyhow!(
            "guest smoke command {program} failed with status {:?}",
            output.status.code()
        ));
    }
    Ok(())
}

fn guest_text(
    transport: &impl skillet_vm::transport::GuestTransport,
    program: &str,
    arguments: &[&str],
) -> Result<String> {
    let output = transport.execute(
        &skillet_vm::transport::GuestCommand { program, arguments },
        None,
    )?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let command = std::iter::once(program)
            .chain(arguments.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        return Err(anyhow!(
            "guest probe `{command}` failed with status {:?}{}",
            output.status.code(),
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        ));
    }
    String::from_utf8(output.stdout)
        .context("guest probe output was not UTF-8")
        .map(|value| value.trim().to_owned())
}

fn verify_guest_hash(
    transport: &impl skillet_vm::transport::GuestTransport,
    path: &str,
    expected: &str,
) -> Result<()> {
    let output = guest_text(transport, "sha256sum", &[path])?;
    if output.split_whitespace().next() != Some(expected) {
        return Err(anyhow!(
            "guest artifact at {path} does not match the recorded SHA-256"
        ));
    }
    Ok(())
}

fn artifact_target_profile(binary: &std::path::Path) -> Result<(&str, &str)> {
    let profile_directory = binary
        .parent()
        .ok_or_else(|| anyhow!("running binary has no parent directory"))?;
    let profile_name = profile_directory
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| anyhow!("cannot infer Cargo profile from running binary path"))?;
    let profile = if profile_name == "debug" {
        "dev"
    } else {
        profile_name
    };
    let target = profile_directory
        .parent()
        .and_then(|path| path.file_name())
        .and_then(|value| value.to_str())
        .ok_or_else(|| anyhow!("cannot infer Cargo target from running binary path"))?;
    Ok((target, profile))
}

fn build_smoke_fixture<'a>(
    workspace: &std::path::Path,
    running_binary: &'a std::path::Path,
) -> Result<(PathBuf, String, &'a str, &'a str)> {
    let (target, profile) = artifact_target_profile(running_binary)?;
    let binary = skillet_vm::artifacts::build(&skillet_vm::artifacts::BuildRequest {
        workspace,
        packages: &["skillet-smoke-fixture"],
        target,
        profile,
    })?
    .remove("skillet-smoke-fixture")
    .ok_or_else(|| anyhow!("Cargo did not report the smoke fixture executable"))?;
    let hash = skillet_vm::delivery::sha256(&binary)?;
    Ok((binary, hash, target, profile))
}

fn run_vm_create(args: &VmCreateArgs) -> Result<()> {
    vm::create(args)
}

fn run_vm_destroy(args: &VmDestroyArgs) -> Result<()> {
    vm::destroy(args)
}

fn run_vm_update(args: &VmDestroyArgs) -> Result<()> {
    vm::update(args)
}

fn run_vm_list(args: &VmListArgs) -> Result<()> {
    vm::list(args)
}

fn butane_root() -> Result<PathBuf> {
    let root = workspace_root()?;
    let butane = root
        .parent()
        .ok_or_else(|| anyhow!("Skillet workspace has no parent directory"))?
        .join("butane");
    if !butane.join("bin/test-vm").is_file() || !butane.join("bin/test-vm-ready").is_file() {
        return Err(anyhow!(
            "test VM helpers not found under {}; check out the sibling butane directory",
            butane.display()
        ));
    }
    Ok(butane)
}

fn workspace_root() -> Result<PathBuf> {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if path.join("integration_tests").is_dir() && path.join("Cargo.toml").is_file() {
            return Ok(path);
        }
        if !path.pop() {
            return Err(anyhow!("could not locate workspace root"));
        }
    }
}

fn run_container_test(args: &ContainerArgs) -> Result<()> {
    skillet_hosts::profile_for_name(&args.hostname)
        .ok_or_else(|| anyhow!("unknown host profile: {}", args.hostname))?;
    let root = workspace_root()?;
    if !root
        .join("crates/hosts")
        .join(&args.hostname)
        .join("Cargo.toml")
        .is_file()
    {
        return Err(anyhow!(
            "host profile {} has no standalone host apply binary",
            args.hostname
        ));
    }
    let package = format!("skillet-{}", args.hostname);
    let artifacts = skillet_vm::artifacts::build(&skillet_vm::artifacts::BuildRequest {
        workspace: &root,
        packages: &[&package],
        target: "x86_64-unknown-linux-musl",
        profile: "dev",
    })?;
    let binary = artifacts
        .get(&package)
        .ok_or_else(|| anyhow!("Cargo did not report {package}"))?;
    info!(artifact = %binary.display(), "Using Cargo-reported host binary");
    let id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let name = format!("skillet-test-{}-{id}", args.hostname);
    let creds = root
        .join("target")
        .join(format!("skillet-test-credentials-{id}"));
    fs::create_dir_all(&creds)?;
    fs::write(
        creds.join("pihole_web_password"),
        "skillet-test-dummy-secret",
    )?;
    fs::write(
        creds.join("tailscale_auth_key"),
        "skillet-test-dummy-auth-key",
    )?;
    let start = Command::new("podman")
        .args([
            "run",
            "-d",
            "--rm",
            "--security-opt",
            "label=disable",
            "--name",
            &name,
            "-v",
        ])
        .arg(format!("{}:/usr/bin/skillet:ro", binary.display()))
        .arg("-v")
        .arg(format!("{}:/run/credentials:ro", creds.display()))
        .args([
            "-e",
            "CREDENTIALS_DIRECTORY=/run/credentials",
            &args.image,
            "sleep",
            "infinity",
        ])
        .status();
    let start = match start {
        Ok(status) => status,
        Err(error) => {
            fs::remove_dir_all(&creds)
                .context("cleaning test credentials after Podman error failed")?;
            return Err(error).context("starting isolated Podman container failed");
        }
    };
    if !start.success() {
        fs::remove_dir_all(&creds)
            .context("cleaning test credentials after Podman start failure failed")?;
        return Err(anyhow!("Podman failed to start {name}"));
    }
    let result = run_twice_and_check(&name, args.phase, args.inspect);
    let cleanup = Command::new("podman")
        .args(["rm", "-f", &name])
        .status()
        .context("removing disposable test container failed");
    let credential_cleanup =
        fs::remove_dir_all(&creds).context("removing disposable test credentials failed");
    result?;
    if !cleanup?.success() {
        return Err(anyhow!("failed to remove own container {name}"));
    }
    credential_cleanup?;
    Ok(())
}

fn run_twice_and_check(name: &str, phase: ApplyPhase, inspect: bool) -> Result<()> {
    let entry = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/test_entrypoint.sh");
    let phase = match phase {
        ApplyPhase::Base => "base",
        ApplyPhase::Full => "full",
        ApplyPhase::PiholeDns => "pihole-dns",
        ApplyPhase::Caddy => "caddy",
        ApplyPhase::Ddns => "ddns",
        ApplyPhase::Datadog => "datadog",
        ApplyPhase::Smtp => "smtp",
        ApplyPhase::Network => "network",
        ApplyPhase::Joplin => "joplin",
        ApplyPhase::Airtrail => "airtrail",
        ApplyPhase::Media => "media",
        ApplyPhase::Plex => "plex",
        ApplyPhase::Dreeve => "dreeve",
        ApplyPhase::Gokapi => "gokapi",
        ApplyPhase::Partiu => "partiu",
        ApplyPhase::IdracRecovery => "idrac-recovery",
    };
    for round in ["first", "second"] {
        let status = Command::new("podman")
            .args(["exec", "-i", name, "/bin/sh", "-s", "--", round, phase])
            .stdin(fs::File::open(&entry)?)
            .status()
            .context("running apply in container failed")?;
        if !status.success() {
            return Err(anyhow!("{round} apply failed in {name}"));
        }
    }
    let first = podman_capture(
        name,
        "sed -n '1,/^SECOND$/p' /tmp/skillet-test.systemctl.log",
    )?;
    let second = podman_capture(
        name,
        "sed -n '/^SECOND$/,$p' /tmp/skillet-test.systemctl.log",
    )?;
    if first.trim().is_empty() {
        return Err(anyhow!("first apply emitted no systemd operations"));
    }
    if second
        .lines()
        .any(|line| line.starts_with("start ") || line.starts_with("restart "))
    {
        return Err(anyhow!("second apply restarted a service: {second}"));
    }
    if inspect {
        let status = Command::new("podman")
            .args(["exec", "-it", name, "/bin/bash"])
            .status()
            .context("starting inspection shell failed")?;
        if !status.success() {
            return Err(anyhow!("inspection shell failed"));
        }
    }
    info!("Both applies succeeded; repeat apply issued no service start/restart");
    Ok(())
}

fn podman_capture(name: &str, shell: &str) -> Result<String> {
    let out = Command::new("podman")
        .args(["exec", name, "/bin/sh", "-c", shell])
        .output()?;
    if !out.status.success() {
        return Err(anyhow!(
            "failed to inspect apply operation log: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    String::from_utf8(out.stdout).context("operation log was not UTF-8")
}

#[cfg(test)]
mod tests {
    #[test]
    fn cli_uses_shared_version() {
        use clap::CommandFactory as _;
        assert_eq!(
            super::Args::command().get_version(),
            Some(skillet_cli_common::version::version())
        );
    }

    use super::Args;
    use clap::Parser;

    #[test]
    fn access_finalization_parses_explicit_account() {
        assert!(Args::try_parse_from(["skillet", "access", "finalize", "--user", "admin"]).is_ok());
        assert!(Args::try_parse_from(["skillet", "access", "finalize"]).is_err());
    }

    #[test]
    fn test_run_accepts_explicit_base_phase() {
        let parsed = Args::try_parse_from([
            "skillet",
            "test",
            "run",
            "joey",
            "--phase",
            "base",
            "--image",
            "fedora:latest",
        ]);
        assert!(parsed.is_ok());
    }

    #[test]
    fn test_smoke_parses_without_binary_arguments() {
        let parsed = Args::try_parse_from([
            "skillet",
            "test",
            "smoke",
            "clamps",
            "--target",
            "core@192.0.2.5",
            "--with-applications",
            "--interrupt-before-reboot",
        ]);
        assert!(parsed.is_ok());
    }

    #[test]
    fn vm_create_parses_identity_and_optional_image() {
        let parsed = Args::try_parse_from([
            "skillet",
            "test",
            "vm",
            "create",
            "clamps",
            "smoke",
            "--image",
            "/tmp/fcos.qcow2",
        ]);
        assert!(parsed.is_ok());
    }

    #[test]
    fn vm_create_accepts_explicit_tpm_profile() {
        assert!(Args::try_parse_from([
            "skillet",
            "test",
            "vm",
            "create",
            "clamps",
            "tpm",
            "--root-profile",
            "tpm"
        ])
        .is_ok());
        assert!(Args::try_parse_from([
            "skillet",
            "test",
            "vm",
            "create",
            "clamps",
            "tpm",
            "--root-profile",
            "unknown"
        ])
        .is_err());
    }

    #[test]
    fn secret_unlock_accepts_database_and_key_file_overrides() {
        let parsed = Args::try_parse_from([
            "skillet",
            "secret",
            "unlock",
            "--database",
            "/tmp/secrets.kdbx",
            "--key-file",
            "/tmp/secrets.keyx",
        ]);
        assert!(parsed.is_ok());
    }

    #[test]
    fn secret_unlock_uses_default_database_when_no_path_is_given() {
        let parsed = Args::try_parse_from(["skillet", "secret", "unlock"]);
        assert!(parsed.is_ok());
    }
}

#[cfg(test)]
#[path = "smoke_artifact_tests.rs"]
mod smoke_artifact_tests;

#[cfg(test)]
#[path = "application_acceptance_tests.rs"]
mod application_acceptance_tests;

#[cfg(test)]
mod vm_ssh_tests;

#[cfg(test)]
mod root_recovery_tests;

#[cfg(test)]
mod kexec_parser_tests;

fn check_gokapi_health(
    transport: &impl skillet_vm::transport::GuestTransport,
) -> Result<Option<String>> {
    smoke_guest_command(
        transport,
        "sudo",
        &[
            "-n",
            "podman",
            "exec",
            "gokapi",
            "curl",
            "--fail",
            "--silent",
            "--max-time",
            "15",
            "http://127.0.0.1:53842/error",
        ],
    )?;
    Ok(Some("health:gokapi:running".into()))
}

#[cfg(test)]
mod guest_runtime_command_tests;

use clap::{CommandFactory, FromArgMatches, Parser};
use serde::Serialize;
use skillet_core::credentials::{CredentialInputs, CredentialManager};
use skillet_core::files::{FileResource, LocalFileResource};
use skillet_core::recorder::Recorder;
use skillet_core::system::{LinuxSystemResource, SystemResource};
use std::fs;
use std::path::PathBuf;
use thiserror::Error;
use tracing::info;

pub mod access;
pub mod argon_power;
pub mod hosts;
pub mod unifi_runtime;
pub use skillet_kexec as kexec;
pub mod logging;
mod metrics;
pub mod promotion;
pub mod update_guard;
pub mod update_metrics;
pub mod version;
pub use metrics::{run_argon_fan, run_metrics, MetricsCommands};
pub mod airtrail_runtime;
pub mod gokapi_runtime;
pub mod homeassistant_runtime;
pub mod host_ui_proxy;
pub mod media_runtime;
pub mod partiu_runtime;
pub mod postgres_runtime;
mod smtp_runtime;
pub mod syncthing_runtime;
use hosts::ApplyPhase;

#[derive(Error, Debug)]
pub enum CliCommonError {
    #[error(transparent)]
    Btrbk(#[from] skillet_btrbk::BtrbkError),
    #[error(transparent)]
    Kexec(#[from] skillet_kexec::runtime::RuntimeError),
    #[error(transparent)]
    HomeAssistant(#[from] skillet_homeassistant::Error),
    #[error(transparent)]
    Caddy(#[from] skillet_caddy::CaddyError),
    #[error(transparent)]
    SyncthingInitial(#[from] skillet_syncthing::initial::Error),
    #[error("Configuration error: {0}")]
    Config(String),
    #[error("System error: {0}")]
    System(#[from] skillet_core::system::SystemError),
    #[error("Failed to set default tracing subscriber: {0}")]
    SetLogger(#[from] tracing::subscriber::SetGlobalDefaultError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Yaml(#[from] yaml_serde::Error),
    #[error("Credential installation error: {0}")]
    CredentialInstall(#[from] skillet_core::credential_install::CredentialInstallError),
    #[error("Systemd credential error: {0}")]
    SystemdCredential(#[from] skillet_core::credentials::CredentialError),
    #[error("Configuration apply failed: {apply}; diagnostic recording also failed: {recording}")]
    ApplyAndRecord { apply: String, recording: String },
}

#[derive(Serialize)]
struct DiagnosticRecording<'a> {
    format_version: u32,
    host: &'a str,
    outcome: &'static str,
    operations: Vec<skillet_core::resource_op::RecordedOperation>,
}

#[derive(Parser, Debug)]
#[command(author, version = version::version(), about, long_about = None)]
pub struct HostArgs {
    #[command(subcommand)]
    pub command: HostCommands,

    /// Show debug diagnostics in addition to command progress
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Show warnings and errors only
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

#[derive(clap::Subcommand, Debug)]
pub enum HostCommands {
    Unifi {
        #[command(subcommand)]
        command: unifi_runtime::Commands,
    },
    /// Validate declared snapshot storage and prepare destination directories
    Btrbk {
        #[command(subcommand)]
        command: BtrbkCommands,
    },
    Kexec {
        #[command(subcommand)]
        command: kexec::runtime::Commands,
    },
    Gokapi {
        #[command(subcommand)]
        command: gokapi_runtime::Commands,
    },
    Partiu {
        #[command(subcommand)]
        command: partiu_runtime::Commands,
    },
    Homeassistant {
        #[command(subcommand)]
        command: homeassistant_runtime::Commands,
    },
    /// Back up or restore one host-owned PostgreSQL application database
    Postgres {
        #[command(subcommand)]
        command: postgres_runtime::Commands,
    },
    /// Create or restore a coordinated `AirTrail` database and upload backup
    Airtrail {
        #[command(subcommand)]
        command: airtrail_runtime::Commands,
    },
    /// Reconcile the selected Arr stack using its encrypted credential
    Media {
        #[command(subcommand)]
        command: media_runtime::Commands,
    },
    UiProxy {
        #[command(subcommand)]
        command: host_ui_proxy::Commands,
    },
    Syncthing {
        #[command(subcommand)]
        command: syncthing_runtime::Commands,
    },
    /// Handle the Argon One case power button and shutdown signal
    ArgonPower {
        #[command(subcommand)]
        command: argon_power::Commands,
    },
    /// Reconcile the selected host's Argon One fan duty
    ArgonFan {
        #[arg(long)]
        host: String,
    },
    /// Collect service metrics without workstation credentials
    Metrics {
        #[command(subcommand)]
        command: MetricsCommands,
    },
    /// Run the private tailnet identity authorization endpoint
    TailnetUi {
        #[command(subcommand)]
        command: TailnetUiCommands,
    },
    /// Finalize interactive administrative access after provisioning
    Access {
        #[command(subcommand)]
        command: access::AccessCommands,
    },
    /// Prepare native SMTP runtime files from an encrypted systemd credential
    Smtp {
        #[command(subcommand)]
        command: SmtpCommands,
    },
    /// Apply configuration
    Apply {
        #[arg(long, value_enum, default_value_t = ApplyPhase::Full)]
        phase: ApplyPhase,
        /// Optional: Output recorded actions to this file path
        #[arg(long)]
        record: Option<PathBuf>,
    },
    /// Inspect or install an encrypted host credential
    Credential {
        #[command(subcommand)]
        command: CredentialCommands,
    },
}

#[derive(clap::Subcommand, Debug)]
pub enum BtrbkCommands {
    /// Validate snapshot storage before a scheduled run.
    Prepare,
    /// Reconcile this caller's snapshot configuration and timer only.
    Apply,
}

#[derive(clap::Subcommand, Debug)]
pub enum CredentialCommands {
    /// Encrypt and install a related credential set from JSON on stdin
    InstallBatch {
        unit: String,
        #[arg(long)]
        no_start: bool,
    },
    /// Print `present` if a host credential or Podman secret exists, otherwise `absent`
    State { name: String },
    /// Encrypt stdin for this host, install it, and start the consuming unit
    Install {
        name: String,
        unit: String,
        /// Save the encrypted credential without starting its consuming unit.
        #[arg(long)]
        no_start: bool,
    },
}

/// Caller identity determines the executable's display name, not the library package.
pub fn host_command(hostname: &str) -> clap::Command {
    HostArgs::command().display_name(format!("skillet-{hostname}"))
}

pub fn run_host<F>(hostname: &str, apply_fn: F) -> Result<(), CliCommonError>
where
    F: Fn(
        ApplyPhase,
        &dyn SystemResource,
        &dyn FileResource,
        &CredentialInputs,
    ) -> Result<(), String>,
{
    promotion::exec_selected(&format!("skillet-{hostname}"))?;
    let matches = host_command(hostname).get_matches();
    let args = HostArgs::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());

    logging::init(args.verbose, args.quiet)?;
    let command = logging::command_path(&matches);
    logging::run(&command, || match args.command {
        HostCommands::Unifi { command } => unifi_runtime::dispatch(command),
        HostCommands::Btrbk { command } => {
            let config = skillet_hosts::profile_for_name(hostname)
                .and_then(|p| p.btrbk_config())
                .ok_or_else(|| CliCommonError::Config("host does not declare btrbk".into()))?;
            match command {
                BtrbkCommands::Prepare => {
                    skillet_btrbk::prepare(&LocalFileResource::new(), &config)?;
                }
                BtrbkCommands::Apply => {
                    let _maintenance = skillet_core::maintenance::writer()?;
                    skillet_btrbk::apply_for_host(
                        &LinuxSystemResource::new(),
                        &LocalFileResource::new(),
                        &config,
                        &format!("/usr/bin/skillet-{hostname}"),
                    )?;
                }
            }
            Ok(())
        }
        HostCommands::Kexec { command } => Ok(kexec::runtime::dispatch(command)?),
        HostCommands::Homeassistant { command } => homeassistant_runtime::dispatch(&command),
        HostCommands::Postgres { command } => postgres_runtime::dispatch(command),
        HostCommands::Gokapi { command } => gokapi_runtime::dispatch(command),
        HostCommands::Partiu { command } => partiu_runtime::dispatch(command),
        HostCommands::Airtrail { command } => airtrail_runtime::dispatch(command),
        HostCommands::Media { command } => media_runtime::dispatch(command),
        HostCommands::UiProxy { command } => host_ui_proxy::dispatch(command),
        HostCommands::Syncthing { command } => syncthing_runtime::dispatch(command),
        HostCommands::ArgonPower { command } => argon_power::dispatch(command),
        HostCommands::ArgonFan { host } => run_argon_fan(&host),
        HostCommands::Metrics { command } => run_metrics(command),
        HostCommands::TailnetUi { command } => run_tailnet_ui(command),
        HostCommands::Access { command } => access::dispatch(command),
        HostCommands::Smtp {
            command: SmtpCommands::Prepare,
        } => prepare_smtp(),
        HostCommands::Apply { record, phase } => {
            handle_host_apply(hostname, phase, record, |system, files, credentials| {
                apply_fn(phase, system, files, credentials)
            })
        }
        HostCommands::Credential { command } => {
            match command {
                CredentialCommands::InstallBatch { unit, no_start } => {
                    update_guard::check()?;
                    skillet_core::credential_install::install_batch(&unit, !no_start)?;
                }
                CredentialCommands::State { name } => {
                    println!("{}", skillet_core::credential_install::state(&name)?);
                }
                CredentialCommands::Install {
                    name,
                    unit,
                    no_start,
                } => {
                    update_guard::check()?;
                    skillet_core::credential_install::install(&name, &unit, !no_start)?;
                }
            }
            Ok(())
        }
    })
}

pub fn handle_apply<F>(
    hostname: &str,
    record_path: Option<PathBuf>,
    apply_fn: F,
) -> Result<(), CliCommonError>
where
    F: Fn(&dyn SystemResource, &dyn FileResource) -> Result<(), String>,
{
    handle_apply_with_credentials(
        hostname,
        record_path,
        &CredentialInputs::default(),
        |system, files, _| apply_fn(system, files),
    )
}

pub fn handle_host_apply<F>(
    hostname: &str,
    phase: ApplyPhase,
    record_path: Option<PathBuf>,
    apply_fn: F,
) -> Result<(), CliCommonError>
where
    F: Fn(&dyn SystemResource, &dyn FileResource, &CredentialInputs) -> Result<(), String>,
{
    let phase = match phase {
        ApplyPhase::Base => skillet_hosts::HostApplyPhase::Base,
        ApplyPhase::IdracRecovery => skillet_hosts::HostApplyPhase::IdracRecovery,
        ApplyPhase::Full => skillet_hosts::HostApplyPhase::Full,
        ApplyPhase::Caddy => skillet_hosts::HostApplyPhase::Caddy,
        ApplyPhase::Ddns => skillet_hosts::HostApplyPhase::Ddns,
        ApplyPhase::Datadog => skillet_hosts::HostApplyPhase::Datadog,
        ApplyPhase::Smtp => skillet_hosts::HostApplyPhase::Smtp,
        ApplyPhase::PiholeDns => skillet_hosts::HostApplyPhase::PiholeDns,
        ApplyPhase::Network => skillet_hosts::HostApplyPhase::Network,
        ApplyPhase::Joplin => skillet_hosts::HostApplyPhase::Joplin,
        ApplyPhase::Airtrail => skillet_hosts::HostApplyPhase::Airtrail,
        ApplyPhase::Media => skillet_hosts::HostApplyPhase::Media,
        ApplyPhase::Dreeve => skillet_hosts::HostApplyPhase::Dreeve,
        ApplyPhase::Gokapi => skillet_hosts::HostApplyPhase::Gokapi,
        ApplyPhase::Partiu => skillet_hosts::HostApplyPhase::Partiu,
        ApplyPhase::Plex => skillet_hosts::HostApplyPhase::Plex,
    };
    if phase == skillet_hosts::HostApplyPhase::Network && record_path.is_some() {
        return Err(CliCommonError::Config(
            "network preparation cannot be recorded".into(),
        ));
    }
    let _maintenance = skillet_core::maintenance::writer()?;
    let _partiu = (phase == skillet_hosts::HostApplyPhase::Partiu && record_path.is_none())
        .then(skillet_partiu::backup::lock)
        .transpose()?;
    let required = skillet_hosts::credentials_for_phase(hostname, phase)
        .map_err(|error| CliCommonError::Config(error.to_string()))?;
    let mut credentials = CredentialInputs::default();
    if !required.is_empty() {
        let manager = CredentialManager::new()?;
        for name in required {
            credentials.insert(name, manager.read_secret(name)?);
        }
    }
    handle_apply_with_credentials(
        hostname,
        record_path,
        &credentials,
        |system, files, inputs| {
            apply_fn(system, files, inputs)?;
            if phase == skillet_hosts::HostApplyPhase::Full {
                skillet_hosts::reconcile_pihole_adlists(hostname)?;
            }
            Ok(())
        },
    )
}

fn handle_apply_with_credentials<F>(
    hostname: &str,
    record_path: Option<PathBuf>,
    credentials: &CredentialInputs,
    apply_fn: F,
) -> Result<(), CliCommonError>
where
    F: Fn(&dyn SystemResource, &dyn FileResource, &CredentialInputs) -> Result<(), String>,
{
    update_guard::check()?;
    info!(
        version = version::version(),
        "Starting Skillet configuration for {}...", hostname
    );

    let system = LinuxSystemResource::new();
    let files = LocalFileResource::new();

    if let Some(path) = record_path {
        handle_recorded_apply(hostname, &path, system, files, credentials, apply_fn)?;
    } else {
        apply_fn(&system, &files, credentials).map_err(CliCommonError::Config)?;
    }

    info!("Configuration applied successfully.");
    Ok(())
}

fn handle_recorded_apply<S, F, Apply>(
    hostname: &str,
    path: &std::path::Path,
    system: S,
    files: F,
    credentials: &CredentialInputs,
    apply_fn: Apply,
) -> Result<(), CliCommonError>
where
    S: SystemResource,
    F: FileResource,
    Apply: Fn(&dyn SystemResource, &dyn FileResource, &CredentialInputs) -> Result<(), String>,
{
    let recorder_system = Recorder::new(system);
    let recorder_files = Recorder::with_ops(files, recorder_system.shared_ops());
    let apply_result = apply_fn(&recorder_system, &recorder_files, credentials);
    let diagnostic = DiagnosticRecording {
        format_version: 2,
        host: hostname,
        outcome: if apply_result.is_ok() {
            "succeeded"
        } else {
            "failed"
        },
        operations: recorder_system.get_ops(),
    };
    let record_result = persist_recording(path, &diagnostic);
    if let Err(apply) = apply_result {
        if let Err(recording) = record_result {
            return Err(CliCommonError::ApplyAndRecord { apply, recording });
        }
        return Err(CliCommonError::Config(apply));
    }
    record_result.map_err(CliCommonError::Config)?;
    info!("Recording saved to {}", path.display());
    Ok(())
}

fn persist_recording(
    path: &std::path::Path,
    diagnostic: &DiagnosticRecording<'_>,
) -> Result<(), String> {
    use std::io::Write as _;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    fs::create_dir_all(parent).map_err(|error| format!("create {}: {error}", parent.display()))?;
    let yaml = yaml_serde::to_string(diagnostic).map_err(|error| format!("serialize: {error}"))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("create temporary recording: {error}"))?;
    temp.write_all(yaml.as_bytes())
        .map_err(|error| format!("write temporary recording: {error}"))?;
    temp.as_file()
        .sync_all()
        .map_err(|error| format!("sync temporary recording: {error}"))?;
    temp.persist(path)
        .map_err(|error| format!("persist {}: {}", path.display(), error.error))?;
    std::fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| format!("sync recording directory {}: {error}", parent.display()))?;
    Ok(())
}

#[cfg(test)]
#[path = "recording_tests.rs"]
mod recording_tests;

#[derive(clap::Subcommand, Debug)]
pub enum SmtpCommands {
    Prepare,
}

pub fn prepare_smtp() -> Result<(), CliCommonError> {
    update_guard::check()?;
    let _maintenance = skillet_core::maintenance::writer()?;
    let manager = CredentialManager::new()?;
    let payload = manager.read_secret(skillet_smtp::CREDENTIAL)?;
    let input =
        skillet_smtp::Input::parse(&payload).map_err(|e| CliCommonError::Config(e.to_string()))?;
    let files = LocalFileResource::new();
    skillet_smtp::prepare(&files, &input).map_err(|e| CliCommonError::Config(e.to_string()))?;
    smtp_runtime::label_credentials(&files, &|program, arguments| {
        let output = std::process::Command::new(program)
            .args(arguments)
            .output()?;
        if !output.status.success() {
            return Err(CliCommonError::Config(
                "SMTP credential labeling failed".into(),
            ));
        }
        Ok(())
    })
}

#[derive(clap::Subcommand, Debug)]
pub enum TailnetUiCommands {
    /// Serve Caddy authorization over a private Unix socket
    Serve {
        #[arg(long, default_value = skillet_caddy::auth::AUTH_SOCKET)]
        socket: PathBuf,
        #[arg(long, default_value = skillet_caddy::auth::DAEMON_SOCKET)]
        daemon_socket: PathBuf,
        #[arg(long, default_value = skillet_caddy::auth::POLICY_FILE)]
        policy_file: PathBuf,
    },
}

pub fn run_tailnet_ui(command: TailnetUiCommands) -> Result<(), CliCommonError> {
    match command {
        TailnetUiCommands::Serve {
            socket,
            daemon_socket,
            policy_file,
        } => skillet_caddy::auth::serve(&socket, &daemon_socket, &policy_file)
            .map_err(|error| CliCommonError::Config(error.to_string())),
    }
}

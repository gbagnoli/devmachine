use super::{SecretDeliverArgs, UiEnvironmentName};
use anyhow::{anyhow, Context, Result};
use skillet_cli_common::hosts::ApplyPhase;
use skillet_vm::{
    credential::ActivationPolicy,
    transport::{GuestTransport, SshTransport},
};
use skillet_workstation::{host_apply, vault::Vault};
use std::path::PathBuf;

#[derive(clap::Args, Debug)]
#[command(after_help = include_str!("help/ssh-agent.txt"))]
#[command(
    override_usage = "skillet apply [OPTIONS] <HOST>\n       skillet apply --host-file <PATH> [OPTIONS]"
)]
#[command(group(clap::ArgGroup::new("local_mode").args(["host_file", "local"]).multiple(false)))]
#[allow(clippy::struct_excessive_bools)] // Independent CLI switches.
pub(super) struct Args {
    /// Public ingress IP or existing DNS hostname; repeat for IPv4 and IPv6
    #[arg(long, conflicts_with = "host_file")]
    public_target: Vec<String>,
    /// Publish final public DNS aliases; omitted prepares only machine-specific DNS
    #[arg(long, conflicts_with = "host_file")]
    publish_public_aliases: bool,
    /// Publish final DNS for a declared public site or alias label. Repeat as needed.
    #[arg(
        long,
        conflicts_with = "publish_public_aliases",
        conflicts_with = "host_file"
    )]
    publish_public_service: Vec<String>,
    #[arg(long, value_enum)]
    phase: Option<ApplyPhase>,
    /// Required host profile and default SSH alias (except with --host-file)
    #[arg(required_unless_present = "host_file", conflicts_with = "host_file")]
    host: Option<String>,
    #[arg(long, conflicts_with_all = ["target", "local", "no_deploy", "identity", "known_hosts", "database", "key_file", "port"])]
    host_file: Option<PathBuf>,
    /// Use the current host and image binaries for vault-backed apply, or run an explicit guest phase
    #[arg(long, conflicts_with_all = ["target", "no_deploy", "identity", "known_hosts", "port"])]
    local: bool,
    /// Record local guest resource operations
    #[arg(long, requires = "local_mode")]
    record: Option<PathBuf>,
    /// Override SSH destination: HOST, alias, or USER@HOST
    #[arg(long)]
    target: Option<String>,
    /// Upload nothing and use the host’s currently selected binaries
    #[arg(long, conflicts_with_all = ["host_file", "local"])]
    no_deploy: bool,
    /// Follow each apply unit's guest journal on stderr while it starts
    #[arg(long, conflicts_with_all = ["local", "host_file", "rollback_promotion"])]
    follow_journal: bool,
    /// Use the workstation runner for this apply only
    #[arg(long, conflicts_with_all = ["local", "host_file", "no_deploy"])]
    no_promote: bool,
    /// Switch the host back to the booted image binaries without applying services
    #[arg(long, conflicts_with_all = ["host_file", "no_deploy", "no_promote", "public_target", "publish_public_aliases", "publish_public_service", "phase", "record", "database", "key_file"])]
    rollback_promotion: bool,
    /// Recover a stale remote apply lock after verifying its owner has exited
    #[arg(long, conflicts_with = "host_file")]
    force: bool,
    /// Override SSH config port
    #[arg(long)]
    port: Option<u16>,
    /// SSH private key; omitted uses OpenSSH configuration, defaults and agent
    #[arg(long)]
    identity: Option<PathBuf>,
    /// Override recorded host keys; omitted uses OpenSSH settings
    #[arg(long)]
    known_hosts: Option<PathBuf>,
    #[arg(long)]
    database: Option<PathBuf>,
    #[arg(long)]
    key_file: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = UiEnvironmentName::Production)]
    environment: UiEnvironmentName,
}

pub(super) fn dispatch(args: &Args) -> Result<()> {
    if args.host_file.is_none() && (!args.local || (args.phase.is_none() && args.record.is_none()))
    {
        return provision(args);
    }
    let phase = args.phase.unwrap_or(ApplyPhase::Full);
    tracing::debug!(
        ?phase,
        recording = args.record.is_some(),
        "Selected guest apply phase"
    );
    if args.local
        && (args.database.is_some()
            || args.key_file.is_some()
            || !args.public_target.is_empty()
            || args.force
            || args.publish_public_aliases
            || !args.publish_public_service.is_empty())
    {
        return Err(anyhow!(
            "omit --phase and --record for vault-backed local apply"
        ));
    }
    let mut hostname = args.host.clone().unwrap_or_else(|| "agent".into());
    if let Some(path) = &args.host_file {
        hostname = std::fs::read_to_string(path)
            .context("Failed to read host file")?
            .trim()
            .into();
    }
    skillet_cli_common::handle_host_apply(
        &hostname,
        phase,
        args.record.clone(),
        |system, files, credentials| {
            skillet_cli_common::hosts::apply_host_phase(
                &hostname,
                phase,
                system,
                files,
                credentials,
            )
            .map_err(|error| error.to_string())
        },
    )
    .map_err(|error| anyhow!("Failed to apply configuration: {error}"))
}

fn provision(args: &Args) -> Result<()> {
    if args.phase.is_some_and(|phase| phase != ApplyPhase::Full)
        || !matches!(args.environment, UiEnvironmentName::Production)
    {
        return Err(anyhow!("remote apply provisions all production services; test provisioning requires an owned disposable VM"));
    }
    let host = args
        .host
        .as_deref()
        .ok_or_else(|| anyhow!("remote apply requires HOST"))?;
    let profile = skillet_hosts::profile_for_name(host)
        .ok_or_else(|| anyhow!("unknown host profile: {host}"))?;
    skillet_workstation::ui_provisioning::validate_public_targets(
        host,
        &args.public_target,
        args.environment.policy(),
    )?;
    let ui_services = profile.ui_services();
    for site in &args.publish_public_service {
        if !ui_services.iter().any(|ui| {
            (!ui.public_names.is_empty() && (ui.name == *site || ui.public_names.contains(site)))
                || ui.sharing.as_ref().is_some_and(|sharing| {
                    skillet_caddy::sharing::site_name(&ui.name) == *site
                        || sharing.names.contains(site)
                })
        }) {
            return Err(anyhow!("{site} is not a declared public site on {host}"));
        }
    }
    if args.local {
        return provision_with_transport(args, &profile, &super::local_transport::LocalTransport);
    }
    let transport = super::ssh::transport(
        args.target.as_deref().unwrap_or(host),
        args.port,
        args.identity.as_deref(),
        args.known_hosts.as_deref(),
    )?;
    provision_with_transport(args, &profile, &transport)
}

fn provision_with_transport<T: GuestTransport>(
    args: &Args,
    profile: &skillet_hosts::HostProfile,
    transport: &T,
) -> Result<()> {
    let host = profile.id.as_str();
    skillet_workstation::deployment::verify_host(host, transport)
        .context("verify apply target identity")?;
    if args.rollback_promotion {
        skillet_workstation::deployment::rollback_promotion(host, transport, args.force)?;
        println!("Using the booted image binaries on {host}");
        return Ok(());
    }
    if !args.publish_public_service.is_empty() {
        let capability = transport.execute(
            &skillet_vm::transport::GuestCommand {
                program: "/usr/bin/sudo",
                arguments: &["-n", "/usr/bin/skillet", "apply", "--help"],
            },
            None,
        )?;
        if !capability.status.success()
            || !String::from_utf8_lossy(&capability.stdout).contains("--publish-public-service")
        {
            return Err(anyhow!(
                "the active image must support per-service public DNS before cutover"
            ));
        }
    }
    let installed = skillet_workstation::deployment::installed_versions(host, transport)?;
    tracing::info!(
        host,
        generic_version = installed.generic_version,
        host_version = installed.host_version,
        "Read installed guest versions"
    );
    let path = args.database.clone().map_or_else(Vault::default_path, Ok)?;
    let mut vault = Vault::open(&path, args.key_file.as_deref())?;
    let report = skillet_workstation::secrets::check_with_entries(
        std::slice::from_ref(profile),
        args.environment.policy(),
        &vault.entry_paths(),
        &|path, field| vault.get_field(path, field),
    )?;
    if !report.missing.is_empty() {
        print!("{}", super::secret_output::render(&report, &[], false));
        return Err(anyhow!(
            "required vault entries need attention; no services applied"
        ));
    }
    if profile.host_network_selection().is_some() {
        // Validate subnet relationships before applying any service, not just field formats.
        skillet_workstation::network_provisioning::input(
            host,
            args.environment.policy(),
            &|path, field| vault.get_field(path, field),
        )?;
    }
    let delivery = SecretDeliverArgs {
        public_target: args.public_target.clone(),
        publish_public_aliases: args.publish_public_aliases,
        publish_public_service: args.publish_public_service.clone(),
        hostname: host.into(),
        service: String::new(),
        database: Some(path),
        key_file: args.key_file.clone(),
        environment: args.environment,
        local: args.local,
        target: args.target.clone(),
        port: args.port,
        identity: args.identity.clone(),
        known_hosts: args.known_hosts.clone(),
        activate: false,
    };
    apply_remote_services(host, args, profile, delivery, &mut vault, transport)
}

fn apply_remote_services<T: GuestTransport>(
    host: &str,
    args: &Args,
    profile: &skillet_hosts::HostProfile,
    delivery: SecretDeliverArgs,
    vault: &mut Vault,
    transport: &T,
) -> Result<()> {
    let journal = if args.follow_journal {
        let connection = super::ssh::connection(
            args.target.as_deref().unwrap_or(host),
            args.port,
            args.identity.as_deref(),
            args.known_hosts.as_deref(),
        )?;
        Some(SshTransport::workstation(connection)?)
    } else {
        None
    };
    let mut temporary_runner = if args.no_deploy || args.local {
        tracing::info!(host, "Using installed Skillet binaries");
        skillet_workstation::deployment::prepare_image_apply(transport, args.force)?;
        None
    } else {
        tracing::info!(host, "Building and staging the remote apply runner");
        Some(skillet_workstation::deployment::stage_apply_runner(
            host,
            &super::workspace_root()?,
            transport,
            args.force,
            !args.no_promote,
        )?)
    };
    if let Some(runner) = &temporary_runner {
        tracing::debug!(
            host,
            version = runner.version(),
            "Verified staged apply runner"
        );
    }
    let plan = host_apply::steps(profile);
    let apply_result = plan.map_err(anyhow::Error::from).and_then(|plan| {
        host_apply::run(
            &plan,
            &mut Runner {
                delivery,
                vault,
                transport,
                journal: journal.as_ref(),
                temporary_binary: temporary_runner
                    .as_ref()
                    .map(|runner| runner.path().to_owned()),
                temporary_token: temporary_runner
                    .as_ref()
                    .map(|runner| runner.token().to_owned()),
            },
        )
    });
    let apply_result = apply_result.and_then(|()| {
        if let Some(runner) = temporary_runner.as_mut() {
            if skillet_workstation::deployment::select_promotion(runner, transport)? {
                tracing::info!(
                    host,
                    version = runner.version(),
                    "Promoted Skillet binaries"
                );
            }
        }
        Ok(())
    });
    let cleanup_result = if let Some(runner) = temporary_runner.as_ref() {
        skillet_workstation::deployment::cleanup_temporary_runner(runner, transport)
    } else {
        skillet_workstation::deployment::finish_image_apply(transport)
    };
    if let Err(error) = apply_result {
        if let Err(cleanup) = cleanup_result {
            tracing::warn!(
                host,
                "Apply failed and the remote runner cleanup also failed"
            );
            return Err(error.context(format!("remote apply cleanup also failed: {cleanup}")));
        }
        return Err(error);
    }
    cleanup_result?;
    tracing::info!(host, "Applied all declared services");
    if profile.host_network_selection().is_some() {
        tracing::info!(host, "Prepared network profiles for the next boot");
    }
    Ok(())
}

struct Runner<'a, T: GuestTransport> {
    delivery: SecretDeliverArgs,
    vault: &'a mut Vault,
    transport: &'a T,
    journal: Option<&'a SshTransport>,
    temporary_binary: Option<String>,
    temporary_token: Option<String>,
}

impl<T: GuestTransport> host_apply::Actions for Runner<'_, T> {
    type Error = anyhow::Error;

    fn stage(&mut self, services: &[&'static str]) -> Result<()> {
        let host = self.delivery.hostname.clone();
        let batch = skillet_vm::credential::Deferred::new(self.transport, &host)
            .using_runner(self.temporary_binary.as_deref());
        for &service in services {
            self.delivery.service = service.into();
            if service == "tailscale"
                && skillet_workstation::credential_delivery::tailscale_credential_present(
                    &host, &batch,
                )?
            {
                tracing::debug!("Reusing the installed Tailscale enrollment credential");
                continue;
            }
            tracing::info!(service, "Staging service credentials");
            super::secret_delivery::deliver_with_vault(
                &self.delivery,
                self.vault,
                &batch,
                ActivationPolicy::DeferConsumer,
            )
            .with_context(|| format!("staging {service}"))?;
        }
        tracing::debug!(
            services = services.len(),
            "Installing the prepared credential batch"
        );
        batch.flush().context("installing staged credentials")
    }

    fn activate(&mut self, unit: &'static str) -> Result<()> {
        tracing::debug!(
            unit,
            temporary_runner = self.temporary_token.is_some(),
            "Selected service activation path"
        );
        if unit == skillet_homeassistant::zigbee::UNIT
            && !skillet_workstation::credential_delivery::remote_credential_present(
                &self.delivery.hostname,
                skillet_homeassistant::zigbee::CREDENTIAL,
                self.transport,
            )?
        {
            return Ok(());
        }
        tracing::info!(unit, "Applying service unit");
        let _journal = self.journal.and_then(|ssh| {
            let start = || {
                let cursor = host_apply::journal_cursor(self.transport)?;
                ssh.follow_unit_journal(unit, &cursor)
            };
            start()
                .inspect_err(|_| {
                    tracing::warn!(unit, "Could not follow the guest journal; continuing apply");
                })
                .ok()
        });
        if let Some(token) = &self.temporary_token {
            let binary = self
                .temporary_binary
                .as_deref()
                .ok_or_else(|| anyhow!("temporary apply runner is incomplete"))?;
            let arguments = host_apply::temporary_arguments(unit)
                .ok_or_else(|| anyhow!("missing temporary command declaration for {unit}"))?;
            skillet_workstation::deployment::activate_with_runner(
                self.transport,
                unit,
                binary,
                token,
                arguments,
                &self.delivery.hostname,
            )
            .with_context(|| format!("applying {unit} with the temporary runner"))?;
        } else {
            host_apply::activate(self.transport, unit)
                .with_context(|| format!("applying {unit}"))?;
        }
        if unit == "skillet-caddy-apply.service" {
            let host = &self.delivery.hostname;
            if skillet_hosts::profile_for_name(host).is_some_and(|profile| {
                profile.pihole_dashboard == skillet_caddy::pihole_dashboard::Role::Dashboard
            }) && (host != "donbot"
                || self.vault.entry_paths().contains(&format!(
                    "skillet/environments/prod/hosts/{host}/google/oauth"
                )))
            {
                super::secret_delivery::tailscale_credentials(self.vault)?
                    .approve_dashboard_host(host)?;
            }
        }
        Ok(())
    }

    fn wait_for_tailnet(&mut self) -> Result<()> {
        tracing::info!("Waiting for Tailscale enrollment before configuring UI DNS");
        skillet_workstation::tailscale_enrollment::wait_for_guest_addresses(
            self.transport,
            std::time::Duration::from_mins(2),
            std::time::Duration::from_secs(2),
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "apply/tests.rs"]
mod tests;

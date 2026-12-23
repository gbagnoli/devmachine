//! Partiu guest operations shared by generic and per-host executables.
use crate::CliCommonError;
use skillet_core::system::{AccountLookupResource, LinuxSystemResource};
use skillet_hosts::ServiceConfig;
use std::path::PathBuf;

#[derive(Debug, clap::Subcommand)]
pub enum Commands {
    /// Resolve the dedicated proxy bridge before starting Partiu
    PrepareProxy {
        #[arg(long, default_value = "/etc/skillet/host")]
        host_file: PathBuf,
    },
    /// Publish a consistent native application backup
    Backup {
        #[arg(long, default_value = "/etc/skillet/host")]
        host_file: PathBuf,
    },
    /// Restore a key-bound backup and retain the prior data in a recovery archive
    Restore {
        #[arg(long, default_value = "/etc/skillet/host")]
        host_file: PathBuf,
        #[arg(long)]
        archive: PathBuf,
    },
}
pub fn dispatch(command: Commands) -> Result<(), CliCommonError> {
    let host_file = match &command {
        Commands::PrepareProxy { host_file }
        | Commands::Backup { host_file }
        | Commands::Restore { host_file, .. } => host_file,
    };
    let host = std::fs::read_to_string(host_file)?;
    let host = host.trim();
    let profile = skillet_hosts::profile_for_name(host)
        .ok_or_else(|| CliCommonError::Config("unknown Partiu host".into()))?;
    let config = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::Partiu(config) => Some(config),
            _ => None,
        })
        .ok_or_else(|| CliCommonError::Config("host does not declare Partiu".into()))?;
    let fail = |error: skillet_partiu::Error| CliCommonError::Config(error.to_string());
    if matches!(command, Commands::PrepareProxy { .. }) {
        return skillet_partiu::proxy::prepare(
            &skillet_caddy::private_network(host, "partiu").unit_name,
        )
        .map_err(fail);
    }
    let _maintenance = skillet_core::maintenance::writer()?;
    let system = LinuxSystemResource::new();
    let uid = system
        .user_by_name(config.owner)?
        .ok_or_else(|| CliCommonError::Config("Partiu owner absent".into()))?
        .uid;
    let gid = system
        .group_by_name(config.group)?
        .ok_or_else(|| CliCommonError::Config("Partiu group absent".into()))?
        .gid;
    match command {
        Commands::Backup { .. } => println!(
            "Partiu backup: {}",
            skillet_partiu::backup::create(config, uid, gid)
                .map_err(fail)?
                .display()
        ),
        Commands::Restore { archive, .. } => println!(
            "Partiu restored; recovery set: {}",
            skillet_partiu::backup::restore(config, &archive, uid, gid)
                .map_err(fail)?
                .display()
        ),
        Commands::PrepareProxy { .. } => unreachable!(),
    }
    Ok(())
}

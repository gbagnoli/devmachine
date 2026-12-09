//! CLI adapters for a selected host's Argon One power integration.
use crate::CliCommonError;
use skillet_hosts::argon_one::power;

#[derive(clap::Subcommand, Debug)]
pub enum Commands {
    /// Watch the case button for orderly reboot and poweroff requests
    Watch {
        #[arg(long)]
        host: String,
        /// Report recognized button events without requesting any power action
        #[arg(long)]
        observe_only: bool,
    },
    /// Notify the controller from the late systemd shutdown hook
    Shutdown {
        #[arg(long)]
        host: String,
        action: String,
    },
}

pub fn dispatch(command: Commands) -> Result<(), CliCommonError> {
    let host = match &command {
        Commands::Watch { host, .. } | Commands::Shutdown { host, .. } => host,
    };
    let config = skillet_hosts::profile_for_name(host)
        .and_then(|profile| profile.argon_one)
        .ok_or_else(|| {
            CliCommonError::Config("host does not select Argon One power control".into())
        })?;
    match command {
        Commands::Watch { host, observe_only } => {
            if std::fs::read_to_string("/etc/skillet/host")?.trim() != host {
                return Err(CliCommonError::Config(
                    "Argon One host identity does not match".into(),
                ));
            }
            power::watch(config.button, observe_only)?;
        }
        Commands::Shutdown { action, .. } => power::shutdown(config, &action)?,
    }
    Ok(())
}

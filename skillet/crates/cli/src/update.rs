use anyhow::{Context as _, Result};
#[derive(clap::Subcommand, Debug, Clone, Copy)]
pub(super) enum Commands {
    /// Verify the newest compatible stable release without activation
    Check,
    /// Activate a verified newer patch using retained host credentials
    Run,
    /// Resume the root-owned pending transaction after failure or interruption
    Recover,
    /// Reconverge the booted image after a failed transaction; application data is retained
    Rollback,
}
pub(super) fn dispatch(command: Commands) -> Result<()> {
    let host = std::fs::read_to_string("/etc/skillet/host").context("read host identity")?;
    let transport = crate::local_transport::LocalTransport;
    match command {
        Commands::Recover => {
            skillet_workstation::release_update::runtime::recover(host.trim(), &transport)?;
        }
        Commands::Rollback => {
            skillet_workstation::release_update::runtime::rollback(host.trim(), &transport)?;
        }
        Commands::Check | Commands::Run => {
            let version = skillet_cli_common::version::version()
                .split('+')
                .next()
                .unwrap_or_default();
            skillet_workstation::release_update::runtime::poll(
                host.trim(),
                version,
                &transport,
                matches!(command, Commands::Check),
            )?;
        }
    }
    Ok(())
}

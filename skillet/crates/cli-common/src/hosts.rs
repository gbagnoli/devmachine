//! CLI phase parsing and compatibility forwarding to canonical host profiles.

use skillet_core::credentials::CredentialInputs;
use skillet_core::{files::FileResource, system::SystemResource};
pub use skillet_hosts::{
    boot_policy_for_host, declared_profiles, profile_for_host, profile_for_name,
    ui_config_for_host, ApplyError, CredentialConsumer, HostBootPolicy, HostId, HostProfile,
    HostService, HostUiConfig, ServiceConfig, UiServiceDeclaration, CADDY_SITES_CREDENTIAL,
    CLOUDFLARE_ACME_TOKEN_CREDENTIAL, PIHOLE_WEB_PASSWORD_CREDENTIAL,
    TAILSCALE_AUTH_KEY_CREDENTIAL,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub enum ApplyPhase {
    Base,
    Full,
    Caddy,
    Ddns,
    Datadog,
    Smtp,
    Network,
    PiholeDns,
    Joplin,
    Airtrail,
    Media,
    Plex,
    Gokapi,
    Partiu,
    Dreeve,
    IdracRecovery,
}

pub fn apply_host_phase(
    hostname: &str,
    phase: ApplyPhase,
    system: &dyn SystemResource,
    files: &dyn FileResource,
    credentials: &CredentialInputs,
) -> Result<(), ApplyError> {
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
    skillet_hosts::apply_host_phase(hostname, phase, system, files, credentials)
}

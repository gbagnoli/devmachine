//! Caddy reverse proxy for caller-declared private and public services.

use serde::{Deserialize, Serialize};
use skillet_core::files::{FileError, FileMutationResource, FileReadResource, Ownership};
use skillet_core::system::{
    AccountLookupResource, AccountResource, PodmanSecretResource, ServiceResource, SystemError,
};
use skillet_podman::{
    self, MountDependency, NetworkAttachment, PodmanConfig, PodmanError, PortProtocol,
    PortPublication, ProcessIdentity, QuadletSecret, SecretTarget, Volume,
};
use std::{collections::BTreeMap, path::Path};
use thiserror::Error;

pub mod auth;
pub mod cache;
pub mod dreeve;
pub mod dual_access;
mod homeassistant_relay;
pub mod host_proxy;
pub mod pihole_dashboard;
pub mod sharing;
pub mod tenant;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpstreamTransport {
    #[default]
    Bridge,
    HostLoopback,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteAccess {
    #[default]
    Tailnet,
    Public,
}

impl SiteAccess {
    // Serde skip predicates receive field references.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn is_tailnet(&self) -> bool {
        *self == Self::Tailnet
    }
}

#[cfg(test)]
mod refresh_tests;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "public_tests.rs"]
mod public_tests;

#[cfg(test)]
mod partiu_runtime_tests;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct UiService {
    /// Redirect alias origins to the canonical hostname for strict-origin apps.
    #[serde(default, skip_serializing_if = "OriginPolicy::is_equivalent")]
    pub origin_policy: crate::OriginPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sharing: Option<sharing::Declaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<cache::Policy>,
    pub name: String,
    pub upstream: String,
    #[serde(default)]
    pub transport: UpstreamTransport,
    pub port: u16,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Fixed zone-root labels; selecting them opts into public ingress.
    #[serde(default)]
    pub public_names: Vec<String>,
    #[serde(default)]
    pub tailnet_identity: bool,
    /// Compatibility for a no-auth frontend expecting a successful token refresh.
    /// This response is only available after the identity gate authorizes it.
    #[serde(default)]
    pub anonymous_token_refresh: bool,
    /// Exact read-only GET paths allowed through the browser cross-site guard.
    /// Requests still pass the tailnet identity authorization below.
    #[serde(default)]
    pub cross_site_get_paths: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct UiEnvironment {
    pub ui_domain: String,
    pub acme_staging: bool,
}

/// Some native applications accept only their selected canonical origin.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginPolicy {
    #[default]
    Equivalent,
    Canonical,
}

impl OriginPolicy {
    #[allow(clippy::trivially_copy_pass_by_ref)] // Required by serde's skip predicate.
    fn is_equivalent(&self) -> bool {
        *self == Self::Equivalent
    }
    pub fn is_canonical(self) -> bool {
        self == Self::Canonical
    }
}

/// Public routing is installed before final DNS is deliberately published.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicDnsMode {
    Prepare,
    Active,
    Selected(std::collections::BTreeSet<String>),
}

impl PublicDnsMode {
    fn publishes_site(&self, name: &str) -> bool {
        match self {
            Self::Prepare => false,
            Self::Active => true,
            Self::Selected(names) => names.contains(name),
        }
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CaddySites {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_dns_mode: Option<PublicDnsMode>,
    pub host: String,
    pub ui_domain: String,
    #[serde(default)]
    pub zone_domain: Option<String>,
    pub acme_staging: bool,
    pub machine_hostname: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dashboard_vips: Option<pihole_dashboard::ServiceAddresses>,
    pub services: Vec<CaddySite>,
    /// Guest-owned proxy policy selected after validating the encrypted sites.
    #[serde(skip)]
    arr_manager_services: std::collections::BTreeSet<String>,
    #[serde(skip)]
    pihole_dashboard: pihole_dashboard::Role,
    #[serde(default)]
    pub tailnet_users: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homeassistant_api_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_oauth: Option<dual_access::GoogleCredentials>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant: Option<tenant::Tenant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dreeve: Option<dreeve::Policy>,
}

impl std::fmt::Debug for CaddySites {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CaddySites")
            .field("version", &self.version)
            .field("public_dns_mode", &self.public_dns_mode)
            .field("host", &self.host)
            .field("ui_domain", &self.ui_domain)
            .field("zone_domain", &self.zone_domain)
            .field("acme_staging", &self.acme_staging)
            .field("machine_hostname", &self.machine_hostname)
            .field("arr_manager_services", &self.arr_manager_services)
            .field("dashboard_vips", &self.dashboard_vips)
            .field("pihole_dashboard", &self.pihole_dashboard)
            .field("services", &self.services)
            .field("tailnet_users", &self.tailnet_users)
            .field(
                "homeassistant_api_token",
                &self.homeassistant_api_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field(
                "google_oauth",
                &self.google_oauth.as_ref().map(|_| "[REDACTED]"),
            )
            .field("dreeve", &self.dreeve.as_ref().map(|_| "[REDACTED]"))
            .field("tenant", &self.tenant.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CaddySite {
    #[serde(default, skip_serializing_if = "OriginPolicy::is_equivalent")]
    pub origin_policy: crate::OriginPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_routes: Option<sharing::Policy>,
    /// Guest-observed readiness, never accepted from the encrypted payload.
    #[serde(skip)]
    pub setup_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<cache::Policy>,
    pub name: String,
    pub hostname: String,
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "SiteAccess::is_tailnet")]
    pub access: SiteAccess,
    pub upstream: String,
    #[serde(default)]
    pub transport: UpstreamTransport,
    pub port: u16,
    #[serde(default)]
    pub tailnet_identity: bool,
    /// Compatibility for a no-auth frontend expecting a successful token refresh.
    /// This response is only available after the identity gate authorizes it.
    #[serde(default)]
    pub anonymous_token_refresh: bool,
    /// Exact read-only GET paths allowed through the browser cross-site guard.
    #[serde(default)]
    pub cross_site_get_paths: Vec<String>,
}

#[derive(Debug, Error)]
pub enum CaddyError {
    #[error("Caddy host proxy I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("System error: {0}")]
    System(#[from] SystemError),
    #[error("File error: {0}")]
    File(#[from] FileError),
    #[error("Podman error: {0}")]
    Podman(#[from] PodmanError),
    #[error("invalid Caddy configuration: {0}")]
    InvalidConfiguration(String),
    #[error("invalid Caddy sites credential: {0}")]
    InvalidSites(#[from] serde_json::Error),
    #[error(transparent)]
    Auth(#[from] auth::AuthError),
    #[error(transparent)]
    Activation(#[from] skillet_core::activation::ActivationError),
}

impl CaddySites {
    pub fn image(&self) -> &'static str {
        if self.services.iter().any(|site| site.cache.is_some()) {
            cache::IMAGE
        } else {
            "ghcr.io/caddybuilds/caddy-cloudflare:2"
        }
    }

    pub fn from_host(
        host: &str,
        environment: &UiEnvironment,
        services: &[UiService],
    ) -> Result<Self, CaddyError> {
        Self::from_host_with_zone(host, environment, services, None)
    }

    /// Zone-level aliases are resolved only when the workstation supplies the
    /// authoritative Cloudflare zone; the guest verifies the resulting payload.
    pub fn from_host_with_zone(
        host: &str,
        environment: &UiEnvironment,
        services: &[UiService],
        zone_domain: Option<&str>,
    ) -> Result<Self, CaddyError> {
        validate_label(host, "host")?;
        validate_domain(&environment.ui_domain)?;
        if let Some(zone) = zone_domain {
            validate_domain_in_zone(&environment.ui_domain, zone)?;
        }
        if services.is_empty() {
            return Err(CaddyError::InvalidConfiguration(
                "host declares no UI services".to_string(),
            ));
        }
        let machine_hostname = format!("{host}.{}", environment.ui_domain);
        validate_domain(&machine_hostname)?;
        let sites = build_sites(
            host,
            &environment.ui_domain,
            zone_domain,
            &machine_hostname,
            services,
        )?;
        Ok(Self {
            version: if services.iter().any(|service| {
                service
                    .sharing
                    .as_ref()
                    .is_some_and(|s| s.policy == sharing::Policy::PartiuCalendarV1)
            }) {
                sharing::PARTIU_PAYLOAD_VERSION
            } else if services
                .iter()
                .any(|service| service.origin_policy.is_canonical())
            {
                10
            } else if services
                .iter()
                .any(|service| !service.cross_site_get_paths.is_empty())
            {
                9
            } else if services.iter().any(|service| service.sharing.is_some()) {
                8
            } else if services.iter().any(|service| service.cache.is_some()) {
                7
            } else if services
                .iter()
                .any(|service| !service.public_names.is_empty())
            {
                6
            } else if zone_domain.is_some() {
                5
            } else if services
                .iter()
                .any(|s| s.transport == UpstreamTransport::HostLoopback)
            {
                4
            } else {
                3
            },
            public_dns_mode: None,
            host: host.to_string(),
            ui_domain: environment.ui_domain.clone(),
            zone_domain: zone_domain.map(str::to_string),
            acme_staging: environment.acme_staging,
            machine_hostname,
            services: sites,
            arr_manager_services: std::collections::BTreeSet::new(),
            pihole_dashboard: pihole_dashboard::Role::Disabled,
            tailnet_users: Vec::new(),
            homeassistant_api_token: None,
            google_oauth: None,
            dashboard_vips: None,
            tenant: None,
            dreeve: None,
        })
    }

    /// Install both machine-specific and final public routes. Preparation keeps
    /// application-generated URLs on the temporary origin; active selects final.
    pub fn with_public_dns_mode(mut self, mode: PublicDnsMode) -> Result<Self, CaddyError> {
        if self.public_dns_mode.is_some() {
            return Err(CaddyError::InvalidConfiguration(
                "public DNS mode already selected".into(),
            ));
        }
        if !self
            .services
            .iter()
            .any(|site| site.access == SiteAccess::Public)
        {
            if matches!(mode, PublicDnsMode::Selected(_)) {
                return Err(CaddyError::InvalidConfiguration(
                    "select only declared public site names or alias labels".into(),
                ));
            }
            return Ok(self);
        }
        let zone = self.zone_domain.as_deref().ok_or_else(|| {
            CaddyError::InvalidConfiguration("public DNS mode requires the Cloudflare zone".into())
        })?;
        let zone_suffix = format!(".{zone}");
        if let PublicDnsMode::Selected(names) = &mode {
            if names.is_empty()
                || names.iter().any(|name| {
                    !self.services.iter().any(|site| {
                        site.access == SiteAccess::Public
                            && (site.name == *name
                                || std::iter::once(&site.hostname).chain(&site.aliases).any(
                                    |hostname| hostname.strip_suffix(&zone_suffix) == Some(name),
                                ))
                    })
                })
            {
                return Err(CaddyError::InvalidConfiguration(
                    "select only declared public site names or alias labels".into(),
                ));
            }
        }
        let mut all_names = std::collections::BTreeSet::new();
        for site in &mut self.services {
            if site.access == SiteAccess::Public {
                let final_names: Vec<_> = std::iter::once(site.hostname.clone())
                    .chain(site.aliases.clone())
                    .collect();
                let temporary: Vec<_> = final_names
                    .iter()
                    .map(|name| {
                        let label = name.strip_suffix(&format!(".{zone}")).ok_or_else(|| {
                            CaddyError::InvalidConfiguration(
                                "public name is outside the zone".into(),
                            )
                        })?;
                        let name = format!("{label}.{}.{zone}", self.host);
                        validate_domain(&name)?;
                        Ok(name)
                    })
                    .collect::<Result<_, CaddyError>>()?;
                let (published, withheld): (Vec<_>, Vec<_>) =
                    final_names.into_iter().partition(|hostname| {
                        mode.publishes_site(&site.name)
                            || hostname
                                .strip_suffix(&zone_suffix)
                                .is_some_and(|label| mode.publishes_site(label))
                    });
                let mut resolved = published
                    .into_iter()
                    .chain(temporary)
                    .chain(withheld)
                    .collect::<Vec<_>>();
                site.hostname = resolved.remove(0);
                site.aliases = resolved;
            }
            for name in std::iter::once(&site.hostname).chain(&site.aliases) {
                if !all_names.insert(name.clone()) {
                    return Err(CaddyError::InvalidConfiguration(
                        "duplicate temporary/public UI hostname".into(),
                    ));
                }
            }
        }
        self.version = if self.has_partiu_calendar() {
            sharing::PARTIU_PAYLOAD_VERSION
        } else if matches!(mode, PublicDnsMode::Selected(_)) {
            11
        } else {
            10
        };
        self.public_dns_mode = Some(mode);
        Ok(self)
    }

    /// Select machine access from the guest's canonical host declaration.
    pub fn enable_arr_manager(&mut self, names: &[&str]) -> Result<(), CaddyError> {
        for name in names {
            if !self.services.iter().any(|site| {
                site.name == *name && site.tailnet_identity && site.access == SiteAccess::Tailnet
            }) {
                return Err(CaddyError::InvalidConfiguration(format!(
                    "Arr manager access requires a private identity site: {name}"
                )));
            }
        }
        self.arr_manager_services = names.iter().map(|name| (*name).to_owned()).collect();
        Ok(())
    }

    /// Apply the canonical guest role to validated private sites.
    pub fn select_pihole_dashboard(
        &mut self,
        role: pihole_dashboard::Role,
    ) -> Result<(), CaddyError> {
        let private = |name| {
            self.services.iter().any(|site| {
                site.name == name && site.tailnet_identity && site.access == SiteAccess::Tailnet
            })
        };
        self.pihole_dashboard = match role {
            pihole_dashboard::Role::Disabled => role,
            pihole_dashboard::Role::Dashboard if private("pihole") => {
                if private(pihole_dashboard::SERVICE) {
                    role
                } else {
                    // Retained peer payloads can still serve Donbot during rollout.
                    if self.host == "donbot" {
                        pihole_dashboard::Role::Disabled
                    } else {
                        pihole_dashboard::Role::Receiver {
                            dashboard: "donbot",
                        }
                    }
                }
            }
            pihole_dashboard::Role::Receiver { dashboard } if private("pihole") => {
                validate_label(dashboard, "Pi-hole dashboard peer")?;
                role
            }
            _ => {
                return Err(CaddyError::InvalidConfiguration(
                    "Double Pi-hole requires a private identity-protected Pi-hole site".into(),
                ))
            }
        };
        Ok(())
    }

    /// TLS routes and DNS publication deliberately have independent scopes.
    pub fn publishes_public_hostname(&self, hostname: &str) -> bool {
        self.zone_domain
            .as_deref()
            .is_some_and(|zone| hostname.ends_with(&format!(".{}.{zone}", self.host)))
            || match &self.public_dns_mode {
                None | Some(PublicDnsMode::Active) => true,
                Some(PublicDnsMode::Prepare) => false,
                Some(mode @ PublicDnsMode::Selected(_)) => self.services.iter().any(|site| {
                    site.access == SiteAccess::Public
                        && (mode.publishes_site(&site.name)
                            || self.zone_domain.as_ref().is_some_and(|zone| {
                                hostname
                                    .strip_suffix(&format!(".{zone}"))
                                    .is_some_and(|label| mode.publishes_site(label))
                            }))
                        && (site.hostname == hostname
                            || site.aliases.iter().any(|alias| alias == hostname))
                }),
            }
    }

    pub fn parse(contents: &str, host: &str, services: &[UiService]) -> Result<Self, CaddyError> {
        Self::parse_with_optional(contents, host, services, &[])
    }

    pub fn parse_with_optional(
        contents: &str,
        host: &str,
        services: &[UiService],
        optional: &[UiService],
    ) -> Result<Self, CaddyError> {
        let sites: Self = serde_json::from_str(contents)?;
        validate_payload_version(&sites)?;
        // A retained pre-public payload may keep the previous private UI alive
        // during deployment. Its canonical names and identity protection remain
        // exact; only a newly delivered v6 payload selects public exposure.
        let mut declarations = services.to_vec();
        declarations.extend(
            optional
                .iter()
                .filter(|declaration| {
                    sites.services.iter().any(|site| {
                        site.name == declaration.name && site.transport == declaration.transport
                    })
                })
                .cloned(),
        );
        // A newly selected Partiu service requires newly delivered credentials.
        // Retained UI credentials keep their original site inventory.
        if sites.version < sharing::PARTIU_PAYLOAD_VERSION {
            declarations.retain(|service| {
                !service
                    .sharing
                    .as_ref()
                    .is_some_and(|sharing| sharing.policy == sharing::Policy::PartiuCalendarV1)
            });
        }
        Self::validate_against_declarations(sites, host, declarations)
    }

    fn validate_against_declarations(
        sites: Self,
        host: &str,
        mut declarations: Vec<UiService>,
    ) -> Result<Self, CaddyError> {
        if sites.version < 10 {
            for service in &mut declarations {
                service.origin_policy = crate::OriginPolicy::Equivalent;
            }
        }
        if sites.version < 9 {
            for service in &mut declarations {
                service.cross_site_get_paths.clear();
            }
        }
        if sites.version < 8 {
            for service in &mut declarations {
                service.sharing = None;
            }
        }
        if sites.version < 7 {
            for service in &mut declarations {
                service.cache = None;
            }
        }
        if sites.version < 6 {
            for service in &mut declarations {
                if !service.public_names.is_empty() {
                    service.public_names.clear();
                    service.tailnet_identity = true;
                }
            }
        }
        let mut expected = Self::from_host_with_zone(
            host,
            &UiEnvironment {
                ui_domain: sites.ui_domain.clone(),
                acme_staging: sites.acme_staging,
            },
            &declarations,
            sites.zone_domain.as_deref(),
        )?;
        if sites.version < 6
            && sites
                .services
                .iter()
                .any(|site| site.access == SiteAccess::Public)
        {
            return Err(CaddyError::InvalidConfiguration(
                "public ingress requires payload version 6; redeliver Caddy credentials".into(),
            ));
        }
        auth::Policy::new(sites.tailnet_users.clone())?;
        if sites.version == 2 && sites.services.iter().any(|site| site.tailnet_identity) {
            return Err(CaddyError::InvalidConfiguration(
                "identity protection requires payload version 3; redeliver Caddy credentials"
                    .into(),
            ));
        }
        if sites.version < 4
            && sites
                .services
                .iter()
                .any(|s| s.transport != UpstreamTransport::Bridge)
        {
            return Err(CaddyError::InvalidConfiguration(
                "host upstreams require version 4; redeliver Caddy credentials".into(),
            ));
        }
        if let Some(mode) = &sites.public_dns_mode {
            expected = expected.with_public_dns_mode(mode.clone())?;
        }
        expected.version = sites.version;
        expected.dashboard_vips = sites.dashboard_vips;
        expected.tailnet_users.clone_from(&sites.tailnet_users);
        expected
            .homeassistant_api_token
            .clone_from(&sites.homeassistant_api_token);
        if let Some(google) = &sites.google_oauth {
            google.validate()?;
        }
        expected.google_oauth.clone_from(&sites.google_oauth);
        if let Some(tenant) = &sites.tenant {
            tenant.validate(&sites)?;
        }
        expected.tenant.clone_from(&sites.tenant);
        expected.dreeve.clone_from(&sites.dreeve);
        if sites != expected {
            return Err(CaddyError::InvalidConfiguration(
                "payload does not match this host's declared UI services".to_string(),
            ));
        }
        if sites.homeassistant_api_token.as_ref().is_some_and(|token| {
            !declarations
                .iter()
                .any(|service| service.name == "homeassistant")
                || !skillet_homeassistant::backup::valid_token(token)
        }) {
            return Err(CaddyError::InvalidConfiguration(
                "Home Assistant dashboard token is invalid or has no declared service".into(),
            ));
        }
        Ok(sites)
    }

    pub fn needs_identity_gate(&self) -> bool {
        self.dreeve.is_some() || self.services.iter().any(|site| site.tailnet_identity)
    }

    fn needs_tailnet_peer(&self) -> bool {
        self.needs_identity_gate()
            || self
                .services
                .iter()
                .any(|site| site.access == SiteAccess::Tailnet)
    }

    pub fn private_dashboard_service_hostname(&self) -> Option<String> {
        (self.version >= 16
            && self.dashboard_vips.is_some()
            && pihole_dashboard::HOME_MEMBERS
                .iter()
                .any(|(host, _)| *host == self.host))
        .then(|| pihole_dashboard::private_hostname(&self.ui_domain))
    }

    fn dashboard_service_hostname(&self) -> Option<String> {
        self.dashboard_vips?;
        match self.version {
            15 => self
                .zone_domain
                .as_ref()
                .map(|zone| format!("pihole.{zone}")),
            16..=18 => self.private_dashboard_service_hostname(),
            _ => None,
        }
    }

    pub fn with_dreeve(mut self, policy: dreeve::Policy) -> Result<Self, CaddyError> {
        self.version = if self.has_partiu_calendar() {
            sharing::PARTIU_PAYLOAD_VERSION
        } else {
            dreeve::PAYLOAD_VERSION
        };
        policy.names(&self)?;
        self.dreeve = Some(policy);
        validate_payload_version(&self)?;
        Ok(self)
    }

    pub fn has_partiu_calendar(&self) -> bool {
        self.services
            .iter()
            .any(|site| site.public_routes == Some(sharing::Policy::PartiuCalendarV1))
    }

    pub fn render(&self) -> String {
        self.render_with_dual_access(None, None, None, None, None)
    }

    /// Render the pilot only after its isolated OAuth upstream is available.
    pub fn render_dual_access(&self, services: &[&str]) -> Result<String, CaddyError> {
        let inventory = dual_access::DnsInventory::from_sites(self, services)?;
        let redirect = inventory.files_redirect(self)?;
        let relay = inventory.homeassistant_names(self)?;
        let companion = inventory.homeassistant_companion(self)?;
        let dreeve = self.render_dreeve(Some(&inventory))?;
        Ok(self.render_with_dual_access(
            Some(&inventory),
            redirect.as_ref(),
            relay.as_ref(),
            companion.as_deref(),
            None,
        ) + &dreeve)
    }

    fn render_dreeve(
        &self,
        inventory: Option<&dual_access::DnsInventory>,
    ) -> Result<String, CaddyError> {
        let Some(policy) = &self.dreeve else {
            return Ok(String::new());
        };
        let inventory = inventory.ok_or_else(|| {
            CaddyError::InvalidConfiguration("Dreeve requires dual access".into())
        })?;
        let names = policy.names(self)?;
        let mut rendered = policy.render(&inventory.suffix, &inventory.login_hostname)?;
        if policy.publish_short_alias {
            rendered.push_str(&dual_access::render_redirect(&names.alias, &names.entry));
        }
        Ok(rendered)
    }

    fn render_dashboard_service_names(
        &self,
        homer_origins: &[String],
        relay_peer: Option<&str>,
    ) -> String {
        let Some(service) = self
            .services
            .iter()
            .find(|site| site.name == pihole_dashboard::SERVICE)
        else {
            return String::new();
        };
        let legacy = (self.dashboard_vips.is_some() && self.version < 16 && self.host != "donbot")
            .then(|| pihole_dashboard::shared_hostname(&self.ui_domain));
        legacy
            .into_iter()
            .chain(self.dashboard_service_hostname())
            .map(|name| render_site(self, service, &name, homer_origins, None, relay_peer))
            .collect()
    }

    fn render_with_dual_access(
        &self,
        inventory: Option<&dual_access::DnsInventory>,
        redirect: Option<&(String, String)>,
        relay_names: Option<&(String, String)>,
        companion: Option<&str>,
        relay_peer: Option<&str>,
    ) -> String {
        let acme = if self.acme_staging {
            "    acme_ca https://acme-staging-v02.api.letsencrypt.org/directory\n"
        } else {
            ""
        };
        let cache = if self.services.iter().any(|site| site.cache.is_some()) {
            cache::global()
        } else {
            ""
        };
        let calendar_log = if self.has_partiu_calendar() {
            "    log {\n        format filter {\n            wrap json\n            fields {\n                request delete\n                msg regexp partiu_cal_[A-Za-z0-9_-]+ REDACTED\n                error regexp partiu_cal_[A-Za-z0-9_-]+ REDACTED\n            }\n        }\n    }\n"
        } else if !cache.is_empty() {
            "    log {\n        format filter {\n            wrap json\n            fields {\n                request delete\n            }\n        }\n    }\n"
        } else {
            ""
        };
        let mut config = format!(
            "{{\n    admin off\n{acme}    acme_dns cloudflare {{env.CF_API_TOKEN}}\n{cache}{calendar_log}}}\n"
        );
        let homer_origins = self
            .services
            .iter()
            .filter(|site| site.name == "homer")
            .flat_map(|site| std::iter::once(&site.hostname).chain(&site.aliases))
            .map(|hostname| format!("https://{hostname}"))
            .collect::<Vec<_>>();
        for service in &self.services {
            for hostname in std::iter::once(&service.hostname).chain(&service.aliases) {
                config.push_str(&render_site(
                    self,
                    service,
                    hostname,
                    &homer_origins,
                    inventory.filter(|plan| plan.ui_hostnames.contains(hostname)),
                    relay_peer,
                ));
            }
        }
        config.push_str(&self.render_dashboard_service_names(&homer_origins, relay_peer));
        if let Some(tenant) = &self.tenant {
            config.push_str(&tenant.render());
        }
        if let Some(plan) = inventory {
            if let Ok(Some((alias, canonical))) = plan.dashboard_redirect(self) {
                if self.version != 15 {
                    config.push_str(&dual_access::render_redirect(&alias, &canonical));
                }
            }
            config.push_str(&dual_access::render_login_site(&plan.login_hostname));
            if let (Some((alias, canonical)), Some(upstream)) =
                (relay_names, &plan.homeassistant_upstream)
            {
                config.push_str(&dual_access::render_redirect(alias, canonical));
                config.push_str(&homeassistant_relay::render_public(
                    canonical,
                    upstream,
                    &plan.login_hostname,
                ));
                if let Some(hostname) = companion {
                    config.push_str(&homeassistant_relay::render_companion(hostname, upstream));
                }
            }
            if let Some(zone) = self
                .zone_domain
                .as_deref()
                .filter(|_| plan.ui_hostnames.contains(&self.machine_hostname))
            {
                config.push_str(&dual_access::render_redirect(zone, &self.machine_hostname));
                config.push_str(&dual_access::render_redirect(
                    &format!("www.{zone}"),
                    &self.machine_hostname,
                ));
            }
        }
        if let Some((alias, canonical)) = redirect {
            config.push_str(&dual_access::render_redirect(alias, canonical));
        }
        config
    }
}

fn render_site(
    sites: &CaddySites,
    service: &CaddySite,
    hostname: &str,
    homer_origins: &[String],
    dual_access: Option<&dual_access::DnsInventory>,
    relay_peer: Option<&str>,
) -> String {
    use std::fmt::Write as _;

    let mut config = format!("\n{hostname} {{\n    tls {{\n        resolvers 1.1.1.1 1.0.0.1\n    }}\n    route {{\n        header Strict-Transport-Security \"max-age=31536000\"\n");
    if sites.version == 15
        && sites.host == "donbot"
        && service.name == pihole_dashboard::SERVICE
        && sites.dashboard_service_hostname().as_deref() == Some(hostname)
    {
        let canonical = &service.hostname;
        let _ = writeln!(config, "        @dashboard_public not remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48\n        redir @dashboard_public https://{canonical}{{uri}} 308");
    }
    if service.access == SiteAccess::Tailnet && dual_access.is_none() {
        config.push_str("        @outside_tailnet not remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48\n        respond @outside_tailnet \"Access denied by Skillet tailnet policy\" 403\n");
    }
    if let Some(peer) =
        relay_peer.filter(|_| service.name == "homeassistant" && hostname == service.hostname)
    {
        if let Some(zone) = &sites.zone_domain {
            config.push_str(&homeassistant_relay::render_companion_receive(peer, zone));
        }
        config.push_str(&homeassistant_relay::render_receive(peer, &sites.ui_domain));
    }
    config.push_str(&sharing::render_pre_identity_routes(service, hostname));
    let dashboard_peer = match sites.pihole_dashboard {
        pihole_dashboard::Role::Dashboard => Some("home-members"),
        pihole_dashboard::Role::Receiver { dashboard } => Some(dashboard),
        pihole_dashboard::Role::Disabled => None,
    };
    if let Some(dashboard) = dashboard_peer {
        if service.name == "pihole"
            && service.tailnet_identity
            && service.access == SiteAccess::Tailnet
        {
            config.push_str(&pihole_dashboard::receiver_route(dashboard));
        }
    }
    if service.tailnet_identity {
        render_site_identity_policy(
            &mut config,
            service,
            hostname,
            homer_origins,
            dual_access,
            sites.arr_manager_services.contains(&service.name),
        );
    }
    if service.setup_pending {
        config.push_str("        respond \"Service setup is incomplete\" 503\n    }\n}\n");
        return config;
    }
    if service.origin_policy.is_canonical() && hostname != service.hostname {
        let _ = writeln!(
            config,
            "        redir https://{}{{uri}} 307\n    }}\n}}",
            service.hostname
        );
        return config;
    }
    if let Some(policy) = service
        .public_routes
        .filter(|policy| *policy != sharing::Policy::PartiuCalendarV1)
    {
        let private_hostname = sites
            .services
            .iter()
            .find(|site| {
                site.access == SiteAccess::Tailnet
                    && site.tailnet_identity
                    && sharing::site_name(&site.name) == service.name
            })
            .map(|site| site.hostname.as_str());
        config.push_str(&sharing::render(
            policy,
            &upstream_target(service),
            private_hostname,
        ));
        config.push_str("    }\n}\n");
        return config;
    }
    if service.name == pihole_dashboard::SERVICE
        && sites.pihole_dashboard == pihole_dashboard::Role::Dashboard
    {
        config.push_str(&pihole_dashboard::dashboard_routes(
            &sites.host,
            &sites.ui_domain,
        ));
    }
    if service.name == "homer" {
        render_homer_routes(&mut config, sites);
    }
    let upstream = render_upstream(service, hostname);
    if service.cache.is_some() {
        config.push_str(&cache::route(&upstream));
    }
    let _ = writeln!(config, "        reverse_proxy {upstream}\n    }}\n}}");
    config
}

fn render_site_identity_policy(
    config: &mut String,
    service: &CaddySite,
    hostname: &str,
    homer_origins: &[String],
    dual_access: Option<&dual_access::DnsInventory>,
    arr_manager: bool,
) {
    render_identity_policy(
        config,
        service,
        hostname,
        homer_origins,
        dual_access,
        arr_manager,
    );
    config.push_str(sharing::render_partiu_verified_identity(service));
    if service.anonymous_token_refresh {
        config.push_str("        @anonymous_refresh {\n            method GET\n            path /api/refresh\n        }\n        header @anonymous_refresh Content-Type application/json\n        header @anonymous_refresh Cache-Control no-store\n        respond @anonymous_refresh `{\"token\":\"skillet-tailnet-authenticated\"}` 200\n");
    }
}

fn render_identity_policy(
    config: &mut String,
    service: &CaddySite,
    hostname: &str,
    homer_origins: &[String],
    dual_access: Option<&dual_access::DnsInventory>,
    arr_manager: bool,
) {
    use std::fmt::Write as _;

    // My Home Assistant links enter from an external site. Permit only its
    // integration landing page as a top-level GET navigation without Origin;
    // API/subresource requests keep their cross-site checks, and forward_auth
    // still authorizes this request using the actual tailnet peer.
    let mut navigation_guard = if service.name == "homeassistant" {
        format!(
            " && !({{http.request.method}} == \"GET\" && {{http.request.uri.path}} == \"{}\" && {{http.request.header.Origin}} == \"\" && {{http.request.header.Sec-Fetch-Mode}} == \"navigate\" && {{http.request.header.Sec-Fetch-Dest}} == \"document\")",
            skillet_homeassistant::CONFIG_FLOW_REDIRECT_PATH
        )
    } else if dual_access.is_some() {
        // Google returns through a same-site callback, but browsers can retain
        // the cross-site fetch marker across the entire redirect chain.
        format!(
            " && !(!remote_ip(\"100.64.0.0/10\", \"fd7a:115c:a1e0::/48\") && {{http.request.method}} == \"GET\" && {{http.request.uri.path}} == \"{}\" && {{http.request.header.Origin}} == \"\" && {{http.request.header.Sec-Fetch-Mode}} == \"navigate\" && {{http.request.header.Sec-Fetch-Dest}} == \"document\")",
            dual_access::landing_path(&service.name)
        )
    } else {
        String::new()
    };
    navigation_guard.push_str(sharing::oidc_navigation_guard(service.public_routes));
    let cross_site_exceptions = if service.cross_site_get_paths.is_empty() {
        String::new()
    } else {
        let origin = format!("https://{hostname}");
        let exceptions = service
            .cross_site_get_paths
            .iter()
            .map(|path| {
                format!(
                    "({{http.request.method}} == \"GET\" && {{http.request.uri.path}} == \"{path}\" && ({{http.request.header.Origin}} == \"\" || {{http.request.header.Origin}} == \"{origin}\"))"
                )
            })
            .collect::<Vec<_>>()
            .join(" || ");
        format!(" && !({exceptions})")
    };
    let homepage_api =
        matches!(service.name.as_str(), "pihole" | "homeassistant") && !homer_origins.is_empty();
    if homepage_api {
        let own_origin = format!("https://{hostname}");
        let allowed_origins = homer_origins
            .iter()
            .filter(|origin| origin.as_str() != own_origin)
            .collect::<Vec<_>>();
        let denied = std::iter::once(format!(
            "{{http.request.header.Origin}} != \"{own_origin}\""
        ))
        .chain(
            allowed_origins
                .iter()
                .map(|origin| format!("{{http.request.header.Origin}} != \"{origin}\"")),
        )
        .collect::<Vec<_>>()
        .join(" && ");
        let mut cross_site_origins = String::new();
        for origin in &allowed_origins {
            let _ = write!(
                cross_site_origins,
                " && {{http.request.header.Origin}} != \"{origin}\""
            );
        }
        let _ = writeln!(
            config,
            "        @cross_origin expression `{{http.request.header.Origin}} != \"\" && {denied}`\n        respond @cross_origin 403\n        @cross_site expression `{{http.request.header.Sec-Fetch-Site}} == \"cross-site\" && {{http.request.header.Origin}} != \"{own_origin}\"{cross_site_origins}{navigation_guard}{cross_site_exceptions}`\n        respond @cross_site 403"
        );
        render_homer_cors(config, service.name.as_str(), &allowed_origins);
        // Browser preflights cannot carry the authorization material used by
        // the tailnet broker. Exact Origin checks above constrain this response;
        // actual API requests still pass through forward_auth.
        config.push_str(
            "        @homer_preflight method OPTIONS\n        respond @homer_preflight \"\" 204\n",
        );
    } else {
        let _ = writeln!(config, "        @cross_origin expression `{{http.request.header.Origin}} != \"\" && {{http.request.header.Origin}} != \"https://{hostname}\"`\n        respond @cross_origin 403");
        if navigation_guard.is_empty() && cross_site_exceptions.is_empty() {
            config.push_str("        @cross_site header Sec-Fetch-Site cross-site\n");
        } else {
            let _ = writeln!(
                config,
                "        @cross_site expression `{{http.request.header.Sec-Fetch-Site}} == \"cross-site\"{navigation_guard}{cross_site_exceptions}`"
            );
        }
        config.push_str("        respond @cross_site 403\n");
    }
    // A trailing '?' clears the inherited application query on the cloned auth
    // request; the backend keeps its original URI.
    if let Some(plan) = dual_access {
        config.push_str(&dual_access::render_auth(
            hostname,
            &plan.login_hostname,
            dual_access::landing_path(&service.name),
            arr_manager,
        ));
    } else if service.name == "homeassistant" {
        let _ = writeln!(
            config,
            "        @ha_mcp path {}\n        @human_ui not path {}",
            auth::HA_MCP_PATH,
            auth::HA_MCP_PATH
        );
        config.push_str("        forward_auth @ha_mcp unix//run/skillet-tailnet-ui/auth.sock {\n            uri /auth/ha-mcp?\n            header_up X-Skillet-Peer {http.request.remote}\n        }\n");
        config.push_str("        forward_auth @human_ui unix//run/skillet-tailnet-ui/auth.sock {\n            uri /auth?\n            header_up X-Skillet-Peer {http.request.remote}\n            copy_headers X-Skillet-User\n        }\n");
    } else {
        let scope = auth::arr_manager_header(arr_manager);
        let _ = writeln!(
            config,
            "        forward_auth unix//run/skillet-tailnet-ui/auth.sock {{\n            uri /auth?\n            header_up X-Skillet-Peer {{http.request.remote}}\n{scope}            copy_headers X-Skillet-User\n        }}"
        );
    }
}

fn valid_guard_path(path: &str) -> bool {
    path.len() > 1
        && path.starts_with('/')
        && !path.starts_with("//")
        && !path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte))
}

fn validate_cross_site_get_paths(service: &UiService) -> Result<(), CaddyError> {
    let mut guarded_paths = std::collections::BTreeSet::new();
    for path in &service.cross_site_get_paths {
        if !service.tailnet_identity
            || !service.public_names.is_empty()
            || !valid_guard_path(path)
            || !guarded_paths.insert(path)
        {
            return Err(CaddyError::InvalidConfiguration(format!(
                "service {} has an invalid cross-site GET path exception",
                service.name
            )));
        }
    }
    Ok(())
}

fn render_homer_cors(config: &mut String, service_name: &str, allowed_origins: &[&String]) {
    use std::fmt::Write as _;

    for (index, origin) in allowed_origins.iter().enumerate() {
        let allowed_methods = if service_name == "pihole" {
            // Pi-hole v6 creates an API session with POST /api/auth. Homer sends
            // this cross-origin request to load its Pi-hole widget.
            "GET, POST, OPTIONS"
        } else {
            "GET, OPTIONS"
        };
        let _ = writeln!(config, "        @homer_origin_{index} header Origin \"{origin}\"\n        header @homer_origin_{index} Access-Control-Allow-Origin \"{origin}\"\n        header @homer_origin_{index} Access-Control-Allow-Methods \"{allowed_methods}\"\n        header @homer_origin_{index} Access-Control-Allow-Headers \"Authorization, Content-Type\"\n        header @homer_origin_{index} Vary Origin");
    }
}

fn render_homer_routes(config: &mut String, sites: &CaddySites) {
    use std::fmt::Write as _;

    // Homer assets are in the image. Serve only generated config from the host.
    config.push_str("        @homer_config path /assets/config.yml\n        root @homer_config /etc/skillet/homer\n        header @homer_config Cache-Control no-store\n        file_server @homer_config\n");
    if let Some(pihole) = sites.services.iter().find(|site| site.name == "pihole") {
        let upstream = upstream_target(pihole);
        config.push_str(
            "        @homer_pihole_api {\n            method GET\n            path /pihole-api/api/stats/summary /pihole-api/api/dns/blocking\n        }\n        handle @homer_pihole_api {\n            uri strip_prefix /pihole-api\n",
        );
        let _ = writeln!(config, "            reverse_proxy {upstream} {{\n                header_up Host pi.hole\n                header_up Origin http://pi.hole\n                header_down -Access-Control-Allow-Origin\n            }}");
        config.push_str("        }\n");
    }
}

fn render_upstream(service: &CaddySite, hostname: &str) -> String {
    use std::fmt::Write as _;

    let mut upstream = upstream_target(service);
    if matches!(service.name.as_str(), "pihole" | "homeassistant") {
        upstream.push_str(" {\n            header_down -Access-Control-Allow-Origin");
        if service.name == "pihole" {
            // Pi-hole v6 serves the UI only for its configured webserver.domain.
            upstream.push_str(
                "\n            header_up Host pi.hole\n            header_up Origin http://pi.hole",
            );
        } else {
            // Exact Origin and identity checks already passed; present HA with its
            // own origin so its API accepts the dashboard request.
            let _ = write!(
                upstream,
                "\n            header_up Origin https://{hostname}"
            );
        }
        upstream.push_str("\n        }");
    }
    upstream
}

fn upstream_target(service: &CaddySite) -> String {
    match service.transport {
        UpstreamTransport::Bridge => format!("{}:{}", service.upstream, service.port),
        UpstreamTransport::HostLoopback => {
            format!("unix//run/skillet-ui-host/{}.sock", service.name)
        }
    }
}

fn build_sites(
    host: &str,
    ui_domain: &str,
    zone_domain: Option<&str>,
    machine_hostname: &str,
    services: &[UiService],
) -> Result<Vec<CaddySite>, CaddyError> {
    let mut sites = Vec::with_capacity(services.len());
    let mut all_hostnames = BTreeMap::from([(machine_hostname.to_string(), "machine")]);
    for service in services {
        validate_label(&service.name, "service name")?;
        validate_label(&service.upstream, "upstream name")?;
        if service.transport == UpstreamTransport::HostLoopback && !service.tailnet_identity {
            return Err(CaddyError::InvalidConfiguration(
                "host upstream requires identity protection".into(),
            ));
        }
        if service.anonymous_token_refresh && !service.tailnet_identity {
            return Err(CaddyError::InvalidConfiguration(
                "anonymous token refresh requires identity protection".into(),
            ));
        }
        validate_cross_site_get_paths(service)?;
        if service.port == 0 {
            return Err(CaddyError::InvalidConfiguration(format!(
                "service {} has an invalid upstream port",
                service.name
            )));
        }
        if sites
            .iter()
            .any(|site: &CaddySite| site.name == service.name)
        {
            return Err(CaddyError::InvalidConfiguration(format!(
                "duplicate UI service {}",
                service.name
            )));
        }
        let access = if service.public_names.is_empty() {
            SiteAccess::Tailnet
        } else {
            SiteAccess::Public
        };
        let public_names = resolve_public_names(service, zone_domain)?;
        let hostname = public_names
            .first()
            .cloned()
            .unwrap_or_else(|| format!("{}.{}.{}", service.name, host, ui_domain));
        validate_domain(&hostname)?;
        if all_hostnames
            .insert(hostname.clone(), "canonical UI")
            .is_some()
        {
            return Err(CaddyError::InvalidConfiguration(
                "duplicate UI hostname".to_string(),
            ));
        }
        let mut aliases = Vec::with_capacity(service.aliases.len());
        for alias in public_names.iter().skip(1) {
            if alias_conflicts(
                &mut all_hostnames,
                alias,
                machine_hostname,
                service,
                &aliases,
            )? {
                return Err(CaddyError::InvalidConfiguration(
                    "duplicate public hostname".into(),
                ));
            }
            aliases.push(alias.clone());
        }
        for alias in &service.aliases {
            let alias_hostname = resolve_alias(alias, host, ui_domain, zone_domain)?;
            if alias_conflicts(
                &mut all_hostnames,
                &alias_hostname,
                machine_hostname,
                service,
                &aliases,
            )? {
                return Err(CaddyError::InvalidConfiguration(format!(
                    "duplicate UI hostname for alias on service {}",
                    service.name
                )));
            }
            aliases.push(alias_hostname);
        }
        sites.push(CaddySite {
            origin_policy: service.origin_policy,
            setup_pending: false,
            public_routes: None,
            cache: service.cache,
            name: service.name.clone(),
            hostname,
            aliases,
            access,
            upstream: service.upstream.clone(),
            transport: service.transport,
            port: service.port,
            tailnet_identity: service.tailnet_identity,
            anonymous_token_refresh: service.anonymous_token_refresh,
            cross_site_get_paths: service.cross_site_get_paths.clone(),
        });
    }
    sharing::extend(&mut sites, services, zone_domain, &mut all_hostnames)?;
    Ok(sites)
}

fn resolve_public_names(
    service: &UiService,
    zone_domain: Option<&str>,
) -> Result<Vec<String>, CaddyError> {
    if service.cache.is_some()
        && (service.public_names.is_empty()
            || service.tailnet_identity
            || service.transport != UpstreamTransport::Bridge)
    {
        return Err(CaddyError::InvalidConfiguration(
            "caching requires an explicitly public bridge service".into(),
        ));
    }
    if service.origin_policy.is_canonical() && service.public_names.is_empty() {
        return Err(CaddyError::InvalidConfiguration(
            "canonical origin requires a public native-auth service".into(),
        ));
    }
    if !service.public_names.is_empty()
        && (service.tailnet_identity
            || service.anonymous_token_refresh
            || !service.aliases.is_empty()
            || service.transport != UpstreamTransport::Bridge)
    {
        return Err(CaddyError::InvalidConfiguration(
            "public services require a native-auth bridge upstream and zone-root names only".into(),
        ));
    }
    service
        .public_names
        .iter()
        .map(|name| {
            validate_label(name, "public service label")?;
            let zone = zone_domain.ok_or_else(|| {
                CaddyError::InvalidConfiguration(
                    "public services require the authoritative Cloudflare zone".into(),
                )
            })?;
            Ok(format!("{name}.{zone}"))
        })
        .collect::<Result<Vec<_>, CaddyError>>()
}

fn alias_conflicts(
    names: &mut BTreeMap<String, &'static str>,
    alias: &str,
    machine_hostname: &str,
    service: &UiService,
    existing_aliases: &[String],
) -> Result<bool, CaddyError> {
    validate_domain(alias)?;
    // The machine's A/AAAA name is also its private dashboard. Reserve it
    // from every other service and reject duplicate dashboard aliases.
    if alias == machine_hostname {
        return Ok(service.name != "homer"
            || !service.tailnet_identity
            || existing_aliases.iter().any(|name| name == alias));
    }
    Ok(names.insert(alias.to_string(), "UI alias").is_some())
}

fn resolve_alias(
    alias: &str,
    host: &str,
    ui_domain: &str,
    zone_domain: Option<&str>,
) -> Result<String, CaddyError> {
    let (relative, domain) = if let Some(relative) = alias.strip_suffix(".{zone}") {
        let zone = zone_domain.ok_or_else(|| {
            CaddyError::InvalidConfiguration(
                "zone-level UI alias requires the Cloudflare zone; redeliver Caddy credentials"
                    .into(),
            )
        })?;
        (relative, zone)
    } else {
        (alias, ui_domain)
    };
    Ok(format!("{}.{}", expand_alias(relative, host)?, domain))
}

fn expand_alias(alias: &str, host: &str) -> Result<String, CaddyError> {
    if alias.is_empty() || alias.len() > 253 || alias.starts_with('.') || alias.ends_with('.') {
        return Err(CaddyError::InvalidConfiguration(
            "invalid relative UI alias".to_string(),
        ));
    }
    let mut labels = Vec::new();
    for label in alias.split('.') {
        if label == "{host}" {
            labels.push(host);
        } else {
            if label.contains('{') || label.contains('}') {
                return Err(CaddyError::InvalidConfiguration(
                    "the {host} alias placeholder must be a complete DNS label".to_string(),
                ));
            }
            validate_label(label, "UI alias")?;
            labels.push(label);
        }
    }
    Ok(labels.join("."))
}

fn validate_label(label: &str, field: &str) -> Result<(), CaddyError> {
    let valid = !label.is_empty()
        && label.len() <= 63
        && label.as_bytes()[0].is_ascii_alphanumeric()
        && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    if valid {
        Ok(())
    } else {
        Err(CaddyError::InvalidConfiguration(format!(
            "invalid {field} DNS label"
        )))
    }
}

pub fn validate_domain(domain: &str) -> Result<(), CaddyError> {
    if domain.len() > 253 || domain.split('.').count() < 2 {
        return Err(CaddyError::InvalidConfiguration(
            "UI domain must be a fully qualified DNS domain".to_string(),
        ));
    }
    for label in domain.split('.') {
        validate_label(label, "UI domain")?;
    }
    Ok(())
}

/// Resolve an optional relative UI namespace beneath the authoritative zone.
pub fn resolve_ui_domain(zone: &str, prefix: Option<&str>) -> Result<String, CaddyError> {
    validate_domain(zone)?;
    let prefix = prefix.unwrap_or("ui").trim();
    for label in prefix.split('.') {
        validate_label(label, "relative UI domain prefix")?;
    }
    let domain = format!("{prefix}.{zone}");
    validate_domain(&domain)?;
    Ok(domain)
}

pub fn validate_domain_in_zone(domain: &str, zone: &str) -> Result<(), CaddyError> {
    validate_domain(domain)?;
    validate_domain(zone)?;
    if domain != zone && !domain.ends_with(&format!(".{zone}")) {
        return Err(CaddyError::InvalidConfiguration(
            "UI domain is outside the selected Cloudflare zone".to_string(),
        ));
    }
    Ok(())
}

pub fn apply<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    network_name: &str,
) -> Result<(), CaddyError>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    apply_config(system, files, sites, network_name, None, None)
}

/// Accept inter-host relay requests only on the private Home Assistant site.
pub fn apply_homeassistant_receiver<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    network_name: &str,
    peer: &str,
) -> Result<(), CaddyError>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    validate_label(peer, "Home Assistant relay peer")?;
    validate_domain(&format!("homeassistant.{peer}.{}", sites.ui_domain))?;
    apply_config(system, files, sites, network_name, None, Some(peer))
}

/// Apply an explicitly configured dual-access pilot after provisioning its auth service.
pub fn apply_dual_access<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    network_name: &str,
    services: &[&str],
    google: &dual_access::GoogleCredentials,
) -> Result<(), CaddyError>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let inventory = dual_access::DnsInventory::from_sites(sites, services)?;
    dual_access::apply_google_proxy(system, files, sites, &inventory, google)?;
    apply_config(system, files, sites, network_name, Some(&inventory), None)
}

fn apply_config<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    network_name: &str,
    dual_access: Option<&dual_access::DnsInventory>,
    relay_peer: Option<&str>,
) -> Result<(), CaddyError>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    if sites.pihole_dashboard == pihole_dashboard::Role::Dashboard {
        pihole_dashboard::apply(system, files, &sites.host)?;
    }
    let dreeve_config = sites.render_dreeve(dual_access)?;
    let (mut networks, auth_volumes) = backend_resources(system, files, sites, network_name)?;
    let redirect = dual_access
        .map(|inventory| inventory.files_redirect(sites))
        .transpose()?
        .flatten();
    let relay_names = dual_access
        .map(|inventory| inventory.homeassistant_names(sites))
        .transpose()?
        .flatten();
    let companion = dual_access
        .map(|inventory| inventory.homeassistant_companion(sites))
        .transpose()?
        .flatten();
    let caddyfile = sites.render_with_dual_access(
        dual_access,
        redirect.as_ref(),
        relay_names.as_ref(),
        companion.as_deref(),
        relay_peer,
    ) + &dreeve_config;
    if let Some(tenant) = &sites.tenant {
        networks.extend(tenant::apply(system, files, sites, tenant)?);
    }
    if dual_access.is_some() {
        networks.push(NetworkAttachment::Bridge(
            private_network(&sites.host, "oauth").unit_name,
        ));
    }
    let tailnet_filter = install_caddy_config(files, sites, &caddyfile)?;

    let mut config = PodmanConfig {
        name: "caddy".to_string(),
        image: sites.image().to_string(),
        network_attachments: networks,
        port_publications: [80, 443]
            .into_iter()
            .flat_map(|port| {
                ["::", "0.0.0.0"].map(|address| PortPublication {
                    host_address: match address {
                        "::" => std::net::Ipv6Addr::UNSPECIFIED.into(),
                        _ => std::net::Ipv4Addr::UNSPECIFIED.into(),
                    },
                    host_port: port,
                    container_port: port,
                    protocol: PortProtocol::Tcp,
                })
            })
            .collect(),
        storage_dependency: Some(MountDependency::shared_service_data()),
        process_identity: ProcessIdentity::ImageDefault,
        namespace_mapping: None,
        volumes: state_volumes(),
        secrets: vec![QuadletSecret {
            secret_name: "cloudflare_acme_token".to_string(),
            target: SecretTarget::Environment {
                env_var_name: "CF_API_TOKEN".to_string(),
            },
        }],
        config_revisions: caddy_config_revisions(caddyfile.into_bytes(), tailnet_filter),
        extra_config: caddy_unit_options(sites, dual_access.is_some()),
    };
    config.volumes.extend(auth_volumes);
    if sites.services.iter().any(|site| site.name == "homer") {
        config.volumes.push(Volume {
            host_path: "/etc/skillet/homer".into(),
            container_path: "/etc/skillet/homer".into(),
            // Homer and Caddy share the rendered config and Homer assets.
            // Use a shared SELinux label so either container can read it.
            options: Some("ro,z".into()),
            host_mode: None,
            host_ownership: None,
        });
    }
    // Preserve the caller's network configuration and let Podman create its
    // persistent directories on the shared data filesystem.
    for path in ["/var/lib/data/caddy/data", "/var/lib/data/caddy/config"] {
        files.ensure_directory(
            Path::new(path),
            Some(0o755),
            &Ownership::named(Some("root"), Some("root")),
        )?;
    }
    skillet_podman::container(system, files, config)?;
    if sites.pihole_dashboard == pihole_dashboard::Role::Dashboard {
        pihole_dashboard::apply_service(system, files, sites.dashboard_vips)?;
    }
    Ok(())
}

fn install_caddy_config<F: FileMutationResource + ?Sized>(
    files: &F,
    sites: &CaddySites,
    caddyfile: &str,
) -> Result<Option<Vec<u8>>, CaddyError> {
    let config_dir = Path::new("/etc/skillet/caddy");
    let owner = Ownership::named(Some("root"), Some("root"));
    files.ensure_directory(config_dir, Some(0o755), &owner)?;
    files.ensure_file(
        &config_dir.join("Caddyfile"),
        caddyfile.as_bytes(),
        Some(0o644),
        &owner,
    )?;
    if sites.needs_tailnet_peer() {
        let content = include_bytes!("auth/tailnet-ui.nft").to_vec();
        files.ensure_file(
            Path::new("/etc/skillet/tailnet-ui.nft"),
            &content,
            Some(0o600),
            &owner,
        )?;
        Ok(Some(content))
    } else {
        Ok(None)
    }
}

fn caddy_config_revisions(caddyfile: Vec<u8>, tailnet_filter: Option<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut revisions = vec![caddyfile];
    if let Some(filter) = tailnet_filter {
        revisions.push(filter);
    }
    revisions
}

fn caddy_unit_options(sites: &CaddySites, dual_access: bool) -> BTreeMap<String, Vec<String>> {
    let mut container = BTreeMap::new();
    container.insert(
        "Container".to_string(),
        vec![
            "AutoUpdate=registry".to_string(),
            "ContainerName=caddy".to_string(),
            skillet_datadog::process("caddy", "caddy run"),
        ],
    );
    container.insert("Service".to_string(), vec!["Restart=always".to_string()]);
    container.insert(
        "Unit".to_string(),
        vec![
            "Description=Caddy private UI reverse proxy".to_string(),
            "After=network-online.target".to_string(),
        ],
    );

    if sites.needs_identity_gate() {
        container.entry("Unit".into()).or_default().extend([
            "Requires=skillet-tailnet-ui.service".into(),
            "After=skillet-tailnet-ui.service".into(),
        ]);
        container.entry("Container".into()).or_default().extend([
            "Sysctl=net.ipv4.ip_forward=0".into(),
            "Sysctl=net.ipv6.conf.all.forwarding=0".into(),
        ]);
    }
    if sites.needs_tailnet_peer() {
        container.entry("Service".into()).or_default().extend([
            "ExecStartPre=/usr/sbin/nft -f /etc/skillet/tailnet-ui.nft".into(),
            "ExecStopPost=/usr/sbin/nft destroy table inet skillet_tailnet_ui".into(),
        ]);
    }
    if sites.services.iter().any(|site| site.cache.is_some()) {
        container
            .entry("Container".into())
            .or_default()
            .extend(cache::container_options());
    }
    if dual_access {
        container.entry("Unit".into()).or_default().extend([
            "Wants=skillet-oauth2-proxy.service".into(),
            "After=skillet-oauth2-proxy.service".into(),
        ]);
    }
    if sites.tenant.is_some() {
        container.entry("Unit".into()).or_default().extend([
            format!("Wants={}.service", tenant::PROXY),
            format!("After={}.service", tenant::PROXY),
        ]);
    }
    add_host_upstream_dependencies(&mut container, sites);
    container
}

fn add_host_upstream_dependencies(
    container: &mut BTreeMap<String, Vec<String>>,
    sites: &CaddySites,
) {
    for site in sites
        .services
        .iter()
        .filter(|site| site.transport == UpstreamTransport::HostLoopback)
    {
        container.entry("Unit".into()).or_default().extend([
            format!("Requires=skillet-ui-host-{}.service", site.name),
            format!("After=skillet-ui-host-{}.service", site.name),
        ]);
    }
}

fn backend_resources<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    network_name: &str,
) -> Result<(Vec<NetworkAttachment>, Vec<Volume>), CaddyError>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let policy = auth::Policy::new(sites.tailnet_users.clone())?;
    let mut networks = vec![NetworkAttachment::Bridge(network_name.to_string())];
    let mut auth_volumes = Vec::new();
    if sites.needs_identity_gate() {
        auth::apply(system, files, &policy)?;
        auth_volumes.push(Volume {
            host_path: "/run/skillet-tailnet-ui".into(),
            container_path: "/run/skillet-tailnet-ui".into(),
            options: Some("ro,z".into()),
            host_mode: None,
            host_ownership: None,
        });
        for site in sites
            .services
            .iter()
            .filter(|site| site.tailnet_identity && site.transport == UpstreamTransport::Bridge)
        {
            let network = private_network(&sites.host, &site.name);
            skillet_podman::ensure_network(system, files, &network)?;
            networks.push(NetworkAttachment::Bridge(network.unit_name));
        }
    }
    if let Some(policy) = &sites.dreeve {
        for (backend, _) in policy.accounts() {
            let network = private_network(&sites.host, backend);
            skillet_podman::ensure_network(system, files, &network)?;
            networks.push(NetworkAttachment::Bridge(network.unit_name));
        }
    }
    host_proxy::apply(system, files, sites, &mut auth_volumes)?;
    Ok((networks, auth_volumes))
}

/// A private backend whose strict firewall isolation allows only joined containers.
pub fn private_network(host: &str, service: &str) -> skillet_podman::PodmanNetwork {
    skillet_podman::isolated_network(&format!("{host}-{service}"))
}

fn state_volumes() -> Vec<Volume> {
    vec![
        Volume {
            host_path: "/etc/skillet/caddy".to_string(),
            container_path: "/etc/caddy".to_string(),
            options: Some("ro,Z".to_string()),
            host_mode: None,
            host_ownership: None,
        },
        Volume {
            host_path: "/var/lib/data/caddy/data".to_string(),
            container_path: "/data".to_string(),
            options: Some("Z".to_string()),
            host_mode: None,
            host_ownership: None,
        },
        Volume {
            host_path: "/var/lib/data/caddy/config".to_string(),
            container_path: "/config".to_string(),
            options: Some("Z".to_string()),
            host_mode: None,
            host_ownership: None,
        },
    ]
}

fn validate_dashboard_service(sites: &CaddySites) -> Result<(), CaddyError> {
    if let Some(addresses) = sites.dashboard_vips {
        addresses.validate()?;
        if sites.acme_staging
            || (sites.version >= 15
                && sites.dashboard_service_hostname().is_none_or(|name| {
                    validate_domain(&name).is_err()
                        || sites
                            .services
                            .iter()
                            .any(|site| site.hostname == name || site.aliases.contains(&name))
                }))
            || (sites.version == 13 && sites.google_oauth.is_none())
            || (sites.version == 14
                && (sites.host == "donbot"
                    || sites.services.iter().any(|site| {
                        let shared = pihole_dashboard::shared_hostname(&sites.ui_domain);
                        site.hostname == shared || site.aliases.contains(&shared)
                    })))
            || !pihole_dashboard::HOME_MEMBERS
                .iter()
                .any(|(host, _)| *host == sites.host)
            || (sites.host == "donbot" && sites.google_oauth.is_none())
            || !sites
                .services
                .iter()
                .any(|site| site.name == pihole_dashboard::SERVICE && site.tailnet_identity)
        {
            return Err(CaddyError::InvalidConfiguration(
                "invalid dashboard Service selection".into(),
            ));
        }
    }
    Ok(())
}

fn validate_payload_version(sites: &CaddySites) -> Result<(), CaddyError> {
    validate_dashboard_service(sites)?;
    if let Some(policy) = &sites.dreeve {
        policy.names(sites)?;
    }
    if !matches!(sites.version, 2..=sharing::PARTIU_PAYLOAD_VERSION)
        || (sites.version == sharing::PARTIU_PAYLOAD_VERSION) != sites.has_partiu_calendar()
        || (sites.version < sharing::PARTIU_PAYLOAD_VERSION
            && (sites.version == dreeve::PAYLOAD_VERSION) != sites.dreeve.is_some())
        || (sites.version < dreeve::PAYLOAD_VERSION
            && (sites.version >= 13) != sites.dashboard_vips.is_some())
        || (sites.version <= tenant::PAYLOAD_VERSION
            && (sites.version == tenant::PAYLOAD_VERSION) != sites.tenant.is_some())
        || (sites.version < tenant::PAYLOAD_VERSION
            && (sites.version == 11)
                != matches!(sites.public_dns_mode, Some(PublicDnsMode::Selected(_))))
    {
        return Err(CaddyError::InvalidConfiguration(format!(
            "unsupported payload version {}",
            sites.version
        )));
    }
    if (sites.public_dns_mode.is_some()
        || sites
            .services
            .iter()
            .any(|site| site.origin_policy.is_canonical()))
        && sites.version < 10
    {
        return Err(CaddyError::InvalidConfiguration(
            "public DNS mode requires payload version 10".into(),
        ));
    }
    if sites.zone_domain.is_some() && sites.version < 5 {
        return Err(CaddyError::InvalidConfiguration(
            "zone-level aliases require payload version 5".into(),
        ));
    }
    if (5..=8).contains(&sites.version) && sites.zone_domain.is_none() {
        return Err(CaddyError::InvalidConfiguration(
            "payload version 5 requires the Cloudflare zone".into(),
        ));
    }
    if sites.version >= 9
        && sites.zone_domain.is_none()
        && sites
            .services
            .iter()
            .any(|site| site.access == SiteAccess::Public)
    {
        return Err(CaddyError::InvalidConfiguration(
            "public ingress requires the Cloudflare zone".into(),
        ));
    }
    if sites.version < 7 && sites.services.iter().any(|site| site.cache.is_some()) {
        return Err(CaddyError::InvalidConfiguration(
            "cache policy requires payload version 7".into(),
        ));
    }
    if sites.version < 8
        && sites
            .services
            .iter()
            .any(|site| site.public_routes.is_some())
    {
        return Err(CaddyError::InvalidConfiguration(
            "public sharing routes require payload version 8".into(),
        ));
    }
    if sites.version < 9
        && sites
            .services
            .iter()
            .any(|site| !site.cross_site_get_paths.is_empty())
    {
        return Err(CaddyError::InvalidConfiguration(
            "cross-site GET exceptions require payload version 9".into(),
        ));
    }
    Ok(())
}

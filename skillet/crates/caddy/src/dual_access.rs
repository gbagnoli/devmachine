//! DNS names selected for a same-hostname tailnet and public UI deployment.

use crate::{CaddyError, CaddySites, SiteAccess};
use std::collections::BTreeSet;

pub(crate) const OAUTH2_PROXY_IMAGE: &str = "quay.io/oauth2-proxy/oauth2-proxy:latest";

#[derive(Debug, PartialEq, Eq)]
pub struct DnsInventory {
    pub suffix: String,
    pub login_hostname: String,
    pub ui_hostnames: BTreeSet<String>,
    pub homeassistant_upstream: Option<String>,
}

impl DnsInventory {
    /// Select identity-protected sites and only their names under the host's UI suffix.
    pub fn from_sites(sites: &CaddySites, services: &[&str]) -> Result<Self, CaddyError> {
        let suffix = sites.machine_hostname.clone();
        let subdomains = format!(".{suffix}");
        let login_hostname = format!("auth.{suffix}");
        crate::validate_domain(&login_hostname)?;
        if sites
            .services
            .iter()
            .any(|site| names(site).any(|name| name == login_hostname))
        {
            return Err(CaddyError::InvalidConfiguration(
                "dual-access login hostname is already assigned".into(),
            ));
        }
        let mut ui_hostnames = BTreeSet::new();
        let mut homeassistant_upstream = None;
        for name in services {
            if let Some(upstream_host) = name.strip_prefix("homeassistant@") {
                crate::validate_label(upstream_host, "Home Assistant relay host")?;
                let external = format!("homeassistant.{suffix}");
                let upstream = format!("homeassistant.{upstream_host}.{}", sites.ui_domain);
                crate::validate_domain(&external)?;
                crate::validate_domain(&upstream)?;
                if upstream_host == sites.host
                    || homeassistant_upstream.is_some()
                    || sites
                        .services
                        .iter()
                        .any(|site| names(site).any(|name| name == external))
                {
                    return Err(CaddyError::InvalidConfiguration(
                        "conflicting Home Assistant relay".into(),
                    ));
                }
                ui_hostnames.insert(external);
                homeassistant_upstream = Some(upstream);
                continue;
            }
            // Pre-dashboard payloads must retain their original inventory.
            if matches!(*name, crate::pihole_dashboard::SERVICE | "partiu")
                && !sites.services.iter().any(|site| site.name == *name)
            {
                continue;
            }
            let site = sites
                .services
                .iter()
                .find(|site| {
                    site.name == *name
                        && site.access == SiteAccess::Tailnet
                        && site.tailnet_identity
                })
                .ok_or_else(|| {
                    CaddyError::InvalidConfiguration(
                        "dual access requires a declared tailnet identity site".into(),
                    )
                })?;
            ui_hostnames.extend(
                names(site)
                    .filter(|name| *name == suffix || name.ends_with(&subdomains))
                    .map(str::to_owned),
            );
        }
        if let Some(policy) = &sites.dreeve {
            let names = policy.names(sites)?;
            ui_hostnames.insert(names.entry);
            ui_hostnames.extend(names.accounts);
        }
        if ui_hostnames.is_empty() {
            return Err(CaddyError::InvalidConfiguration(
                "dual access requires UI hostnames in the split DNS suffix".into(),
            ));
        }
        let inventory = Self {
            suffix,
            login_hostname,
            ui_hostnames,
            homeassistant_upstream,
        };
        inventory.dashboard_redirect(sites)?;
        Ok(inventory)
    }
}

fn names(site: &crate::CaddySite) -> impl Iterator<Item = &str> {
    std::iter::once(site.hostname.as_str()).chain(site.aliases.iter().map(String::as_str))
}

impl DnsInventory {
    pub fn dashboard_redirect(
        &self,
        sites: &CaddySites,
    ) -> Result<Option<(String, String)>, CaddyError> {
        let canonical = format!("{}.{}", crate::pihole_dashboard::SERVICE, self.suffix);
        let Some(zone) = sites
            .zone_domain
            .as_ref()
            .filter(|_| self.ui_hostnames.contains(&canonical))
        else {
            return Ok(None);
        };
        let alias = format!("pihole.{zone}");
        crate::validate_domain(&alias)?;
        if sites
            .services
            .iter()
            .any(|site| names(site).any(|name| name == alias))
        {
            return Err(CaddyError::InvalidConfiguration(
                "Pi-hole entry point is already assigned".into(),
            ));
        }
        Ok(Some((alias, canonical)))
    }

    /// Zone-level entry point for the canonical Files origin.
    pub fn files_redirect(
        &self,
        sites: &CaddySites,
    ) -> Result<Option<(String, String)>, CaddyError> {
        let canonical = format!("files.{}", self.suffix);
        let Some(zone) = sites
            .zone_domain
            .as_deref()
            .filter(|_| self.ui_hostnames.contains(&canonical))
        else {
            return Ok(None);
        };
        let alias = format!("files.{zone}");
        crate::validate_domain(&alias)?;
        if sites
            .services
            .iter()
            .any(|site| names(site).any(|name| name == alias))
        {
            return Err(CaddyError::InvalidConfiguration(
                "Files redirect hostname is already assigned".into(),
            ));
        }
        Ok(Some((alias, canonical)))
    }

    /// Public records for the OAuth-only relay and its short entry point.
    pub fn homeassistant_names(
        &self,
        sites: &CaddySites,
    ) -> Result<Option<(String, String)>, CaddyError> {
        if self.homeassistant_upstream.is_none() {
            return Ok(None);
        }
        let zone = sites.zone_domain.as_deref().ok_or_else(|| {
            CaddyError::InvalidConfiguration("Home Assistant relay requires a zone".into())
        })?;
        let alias = format!("home.{zone}");
        crate::validate_domain(&alias)?;
        if self.suffix == alias
            || self.login_hostname == alias
            || sites
                .services
                .iter()
                .any(|site| names(site).any(|name| name == alias))
        {
            return Err(CaddyError::InvalidConfiguration(
                "Home Assistant entry point is already assigned".into(),
            ));
        }
        Ok(Some((alias, format!("homeassistant.{}", self.suffix))))
    }

    pub fn homeassistant_companion(
        &self,
        sites: &CaddySites,
    ) -> Result<Option<String>, CaddyError> {
        let Some((alias, _)) = self.homeassistant_names(sites)? else {
            return Ok(None);
        };
        let hostname = alias.replacen("home.", "home-bypass.", 1);
        crate::validate_domain(&hostname)?;
        if sites
            .services
            .iter()
            .any(|site| names(site).any(|name| name == hostname))
        {
            return Err(CaddyError::InvalidConfiguration(
                "Home Assistant Companion hostname is already assigned".into(),
            ));
        }
        Ok(Some(hostname))
    }

    /// Pi-hole v6 local hosts entries for precisely the selected names.
    pub fn pihole_hosts(&self, addresses: &[std::net::IpAddr]) -> Result<Vec<String>, CaddyError> {
        if addresses.is_empty() || addresses.iter().any(|ip| !crate::auth::is_tailnet_ip(*ip)) {
            return Err(CaddyError::InvalidConfiguration(
                "split DNS requires tailnet addresses".into(),
            ));
        }
        let names = self
            .ui_hostnames
            .iter()
            .chain(std::iter::once(&self.login_hostname));
        Ok(names
            .flat_map(|name| {
                addresses
                    .iter()
                    .map(move |address| format!("{address} {name}"))
            })
            .collect())
    }
}

// The OAuth upstream is a private container on Caddy's auth network. Its
// /oauth2/auth endpoint returns 202 and X-Auth-Request-Email for an allowed
// session, or 401 when the browser must start a new session.
pub(crate) fn landing_path(service: &str) -> &'static str {
    match service {
        "pihole" => "/admin/",
        "gokapi" => "/admin",
        _ => "/",
    }
}

pub(crate) fn render_auth(
    hostname: &str,
    login_hostname: &str,
    landing: &str,
    arr_manager: bool,
) -> String {
    let scope = crate::auth::arr_manager_header(arr_manager);
    let tailnet = format!(
        r"
        header Cache-Control no-store
        request_header -X-Auth-Request-Email
        request_header -X-Forwarded-Email
        request_header -X-Forwarded-User
        @dual_tailnet remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48
        @dual_public not remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48
        forward_auth @dual_tailnet unix//run/skillet-tailnet-ui/auth.sock {{
            uri /auth?
            header_up X-Skillet-Peer {{http.request.remote}}
{scope}            copy_headers X-Skillet-User
        }}
"
    );
    tailnet + &render_google_auth(hostname, login_hostname, landing, "@dual_public ")
}

pub(crate) fn render_google_auth(
    hostname: &str,
    login_hostname: &str,
    landing: &str,
    matcher: &str,
) -> String {
    format!(
        r"
        reverse_proxy {matcher}skillet-oauth2-proxy:4180 {{
            method GET
            header_up -Authorization
            rewrite /oauth2/auth?
            @signed_in {{
                status 202
                header X-Auth-Request-Email *
            }}
            handle_response @signed_in {{
                request_header X-Skillet-User {{rp.header.X-Auth-Request-Email}}
            }}
            @login_required status 401
            handle_response @login_required {{
                @browser_navigation {{
                    method GET
                    header Sec-Fetch-Mode navigate
                }}
                redir @browser_navigation https://{login_hostname}/oauth2/start?rd=https://{hostname}{landing} 302
                respond 401
            }}
            handle_response {{
                respond 403
            }}
        }}
"
    )
}

pub(crate) fn render_login_site(hostname: &str) -> String {
    format!(
        r#"
{hostname} {{
    tls {{
        resolvers 1.1.1.1 1.0.0.1
    }}
    route {{
        header Strict-Transport-Security "max-age=31536000"
        header Cache-Control no-store
        @login path /oauth2/start /oauth2/callback
        reverse_proxy @login skillet-oauth2-proxy:4180 {{
            header_up -X-Auth-Request-Redirect
            header_up -X-Auth-Request-Email
            header_up -X-Skillet-User
        }}
        respond 404
    }}
}}
"#
    )
}

/// Nonsecret configuration. Supply the Google client ID, client secret and
/// cookie key separately through the `OAuth2` Proxy runtime environment.
pub fn google_proxy_config(
    inventory: &DnsInventory,
    users: &[String],
) -> Result<(String, String), CaddyError> {
    crate::validate_domain(&inventory.suffix)?;
    crate::validate_domain(&inventory.login_hostname)?;
    if users.is_empty()
        || users.iter().any(|user| {
            user.bytes()
                .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_uppercase())
                || user.split_once('@').is_none_or(|(local, domain)| {
                    local.is_empty() || crate::validate_domain(domain).is_err()
                })
        })
    {
        return Err(CaddyError::InvalidConfiguration(
            "dual access requires canonical lowercase email identities".into(),
        ));
    }
    let config = format!(
        r#"provider = "google"
http_address = "0.0.0.0:4180"
redirect_url = "https://{}/oauth2/callback"
reverse_proxy = true
upstreams = ["static://202"]
set_xauthrequest = true
authenticated_emails_file = "/etc/skillet-oauth2-proxy/allowed-emails"
cookie_name = "__Secure-skillet-ui"
cookie_domains = [".{}"]
whitelist_domains = ["{}", ".{}"]
cookie_secure = true
cookie_httponly = true
cookie_samesite = "lax"
cookie_expire = "8h"
skip_provider_button = true
code_challenge_method = "S256"
"#,
        inventory.login_hostname, inventory.suffix, inventory.suffix, inventory.suffix
    );
    Ok((config, format!("{}\n", users.join("\n"))))
}

#[derive(Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoogleCredentials {
    client_id: String,
    client_secret: String,
    cookie_secret: String,
}

impl GoogleCredentials {
    pub fn oidc_client(&self) -> (&str, &str) {
        (&self.client_id, &self.client_secret)
    }

    pub fn parse(payload: &str) -> Result<Self, CaddyError> {
        let credentials: Self =
            serde_json::from_str(payload).map_err(|_| google_credentials_error())?;
        credentials.validate()?;
        Ok(credentials)
    }

    pub fn validate(&self) -> Result<(), CaddyError> {
        if !self.client_id.ends_with(".apps.googleusercontent.com")
            || ![&self.client_id, &self.client_secret]
                .into_iter()
                .all(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_graphic()))
            || self.cookie_secret.len() != 43
            || !self
                .cookie_secret
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        {
            return Err(google_credentials_error());
        }
        Ok(())
    }
}

fn google_credentials_error() -> CaddyError {
    CaddyError::InvalidConfiguration("invalid Google OAuth credentials".into())
}

pub(crate) fn apply_google_proxy<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    inventory: &DnsInventory,
    credentials: &GoogleCredentials,
) -> Result<(), CaddyError>
where
    S: skillet_core::system::AccountLookupResource
        + skillet_core::system::PodmanSecretResource
        + skillet_core::system::ServiceResource
        + ?Sized,
    F: skillet_core::files::FileMutationResource + skillet_core::files::FileReadResource + ?Sized,
{
    let rendered = google_proxy_config(inventory, &sites.tailnet_users)?;
    apply_proxy(
        system,
        files,
        sites,
        credentials,
        ("skillet-oauth2-proxy", "ui_google"),
        rendered,
    )
}

pub(crate) fn apply_proxy<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    credentials: &GoogleCredentials,
    (name, prefix): (&str, &str),
    (config, allowlist): (String, String),
) -> Result<(), CaddyError>
where
    S: skillet_core::system::AccountLookupResource
        + skillet_core::system::PodmanSecretResource
        + skillet_core::system::ServiceResource
        + ?Sized,
    F: skillet_core::files::FileMutationResource + skillet_core::files::FileReadResource + ?Sized,
{
    use skillet_core::files::Ownership;
    use skillet_podman::{
        NetworkAttachment, PodmanConfig, ProcessIdentity, QuadletSecret, SecretTarget, Volume,
    };
    use std::{collections::BTreeMap, path::PathBuf};

    let network = crate::private_network(
        &sites.host,
        if name == crate::tenant::PROXY {
            crate::tenant::OAUTH_NETWORK
        } else {
            "oauth"
        },
    );
    skillet_podman::ensure_network(system, files, &network)?;
    let ownership = Ownership::named(Some("root"), Some("root"));
    let directory = PathBuf::from(format!("/etc/{name}"));
    files.ensure_directory(&directory, Some(0o755), &ownership)?;
    files.ensure_file(
        &directory.join("oauth2-proxy.cfg"),
        config.as_bytes(),
        Some(0o644),
        &ownership,
    )?;
    files.ensure_file(
        &directory.join("allowed-emails"),
        allowlist.as_bytes(),
        Some(0o644),
        &ownership,
    )?;
    let mut secrets = Vec::new();
    for (name, variable, value) in [
        (
            format!("{prefix}_client_id"),
            "OAUTH2_PROXY_CLIENT_ID",
            &credentials.client_id,
        ),
        (
            format!("{prefix}_client_secret"),
            "OAUTH2_PROXY_CLIENT_SECRET",
            &credentials.client_secret,
        ),
        (
            format!("{prefix}_cookie_secret"),
            "OAUTH2_PROXY_COOKIE_SECRET",
            &credentials.cookie_secret,
        ),
    ] {
        system.ensure_podman_secret(&name, value)?;
        secrets.push(QuadletSecret {
            secret_name: name,
            target: SecretTarget::Environment {
                env_var_name: variable.into(),
            },
        });
    }
    skillet_podman::container(
        system,
        files,
        PodmanConfig {
            name: name.into(),
            image: OAUTH2_PROXY_IMAGE.into(),
            network_attachments: vec![NetworkAttachment::Bridge(network.unit_name)],
            port_publications: Vec::new(),
            storage_dependency: None,
            process_identity: ProcessIdentity::ImageDefault,
            namespace_mapping: None,
            volumes: vec![Volume {
                host_path: directory.display().to_string(),
                container_path: directory.display().to_string(),
                options: Some("ro,Z".into()),
                host_mode: None,
                host_ownership: None,
            }],
            secrets,
            config_revisions: vec![config.into_bytes(), allowlist.into_bytes()],
            extra_config: BTreeMap::from([
                (
                    "Container".into(),
                    vec![
                        format!("ContainerName={name}"),
                        format!("Exec=--config=/etc/{name}/oauth2-proxy.cfg"),
                        "DropCapability=ALL".into(),
                        "NoNewPrivileges=true".into(),
                    ],
                ),
                ("Service".into(), vec!["Restart=on-failure".into()]),
            ]),
        },
    )?;
    Ok(())
}

pub(crate) fn render_redirect(alias: &str, canonical: &str) -> String {
    format!("\n{alias} {{\n    tls {{\n        resolvers 1.1.1.1 1.0.0.1\n    }}\n    header Strict-Transport-Security max-age=31536000\n    redir https://{canonical}{{uri}} 308\n}}\n")
}

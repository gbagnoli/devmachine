//! DNS names selected for a same-hostname tailnet and public UI deployment.

use crate::{CaddyError, CaddySites, SiteAccess};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct DnsInventory {
    pub suffix: String,
    pub login_hostname: String,
    pub ui_hostnames: BTreeSet<String>,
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
        for name in services {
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
        if ui_hostnames.is_empty() {
            return Err(CaddyError::InvalidConfiguration(
                "dual access requires UI hostnames in the split DNS suffix".into(),
            ));
        }
        Ok(Self {
            suffix,
            login_hostname,
            ui_hostnames,
        })
    }
}

fn names(site: &crate::CaddySite) -> impl Iterator<Item = &str> {
    std::iter::once(site.hostname.as_str()).chain(site.aliases.iter().map(String::as_str))
}

impl DnsInventory {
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
pub(crate) fn render_auth(hostname: &str, login_hostname: &str) -> String {
    format!(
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
            copy_headers X-Skillet-User
        }}
        reverse_proxy @dual_public skillet-oauth2-proxy:4180 {{
            method GET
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
                redir @browser_navigation https://{login_hostname}/oauth2/start?rd=https://{hostname}/ 302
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

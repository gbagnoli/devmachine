//! Google-only access to the isolated Magiusstaff Syncthing instance.
use super::{dual_access, CaddyError, CaddySites};

pub const SERVICE: &str = "syncthing-magiusstaff";
pub const OAUTH_NETWORK: &str = "oauth-magiusstaff";
pub const PAYLOAD_VERSION: u8 = 12;
pub const PROXY: &str = "skillet-oauth2-magiusstaff";

#[derive(Clone, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tenant {
    pub hostname: String,
    pub users: Vec<String>,
    pub google: dual_access::GoogleCredentials,
}

impl Tenant {
    pub fn configuration(&self) -> Result<(String, String), CaddyError> {
        self.google.validate()?;
        let (config, users) = dual_access::google_proxy_config(
            &dual_access::DnsInventory {
                suffix: self.hostname.clone(),
                login_hostname: self.hostname.clone(),
                ui_hostnames: std::collections::BTreeSet::new(),
                homeassistant_upstream: None,
            },
            &self.users,
        )?;
        let config = config
            .lines()
            .filter(|line| {
                !line.starts_with("cookie_domains") && !line.starts_with("whitelist_domains")
            })
            .collect::<Vec<_>>()
            .join("\n")
            .replace(
                "/etc/skillet-oauth2-proxy/",
                "/etc/skillet-oauth2-magiusstaff/",
            )
            .replace("__Secure-skillet-ui", "__Host-skillet-magiusstaff");
        Ok((format!("{config}\n"), users))
    }

    pub fn validate(&self, sites: &CaddySites) -> Result<(), CaddyError> {
        self.configuration()?;
        let zone = sites.zone_domain.as_deref().unwrap_or_default();
        if zone.is_empty()
            || !self.hostname.ends_with(&format!(".{zone}"))
            || self.hostname == sites.machine_hostname
            || self.hostname == format!("auth.{}", sites.machine_hostname)
            || sites
                .services
                .iter()
                .any(|site| site.hostname == self.hostname || site.aliases.contains(&self.hostname))
        {
            return Err(CaddyError::InvalidConfiguration(
                "invalid or conflicting tenant hostname".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn render(&self) -> String {
        let hostname = &self.hostname;
        let auth = dual_access::render_google_auth(hostname, hostname, "/", "")
            .replace("skillet-oauth2-proxy:4180", &format!("{PROXY}:4180"));
        format!(
            r#"
{hostname} {{
    tls {{
        resolvers 1.1.1.1 1.0.0.1
    }}
    route {{
        header Strict-Transport-Security max-age=31536000
        header Cache-Control no-store
        request_header -X-Skillet-User
        request_header -X-Auth-Request-Email
        request_header -X-Auth-Request-Redirect
        @login path /oauth2/start /oauth2/callback
        reverse_proxy @login {PROXY}:4180
        @other_oauth path /oauth2/*
        respond @other_oauth 404
        {auth}
        @foreign_origin {{
            header Origin *
            not header Origin https://{hostname}
        }}
        respond @foreign_origin 403
        reverse_proxy {SERVICE}:8384 {{
            header_up -Authorization
            header_up Cookie "(^|; *)__Host-skillet-magiusstaff[^=;]*=[^;]*" ""
        }}
    }}
}}
"#
        )
    }
}

pub(crate) fn apply<S, F>(
    system: &S,
    files: &F,
    sites: &CaddySites,
    tenant: &Tenant,
) -> Result<[skillet_podman::NetworkAttachment; 2], CaddyError>
where
    S: skillet_core::system::AccountLookupResource
        + skillet_core::system::AccountResource
        + skillet_core::system::PodmanSecretResource
        + skillet_core::system::ServiceResource
        + ?Sized,
    F: skillet_core::files::FileMutationResource + skillet_core::files::FileReadResource + ?Sized,
{
    tenant.validate(sites)?;
    dual_access::apply_proxy(
        system,
        files,
        sites,
        &tenant.google,
        (PROXY, "ui_magiusstaff"),
        tenant.configuration()?,
    )?;
    let network = super::private_network(&sites.host, SERVICE);
    skillet_podman::ensure_network(system, files, &network)?;
    Ok([
        skillet_podman::NetworkAttachment::Bridge(network.unit_name),
        skillet_podman::NetworkAttachment::Bridge(
            super::private_network(&sites.host, OAUTH_NETWORK).unit_name,
        ),
    ])
}

#[cfg(test)]
#[path = "tenant/tests.rs"]
mod tests;

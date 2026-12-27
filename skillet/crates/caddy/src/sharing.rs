//! Versioned public sharing surfaces. Everything else is denied before proxying.
use crate::{CaddyError, CaddySite, SiteAccess, UiService, UpstreamTransport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Gokapi224,
    PartiuCalendarV1,
}

pub const PARTIU_PAYLOAD_VERSION: u8 = 18;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub names: Vec<String>,
    pub policy: Policy,
}

/// Canonical identity of the public site owned by a private service declaration.
pub fn site_name(owner: &str) -> String {
    format!("{owner}-sharing")
}

pub(super) fn extend(
    sites: &mut Vec<CaddySite>,
    declarations: &[UiService],
    zone: Option<&str>,
    names: &mut BTreeMap<String, &str>,
) -> Result<(), CaddyError> {
    for declaration in declarations {
        let Some(sharing) = &declaration.sharing else {
            continue;
        };
        if !declaration.tailnet_identity
            || !declaration.public_names.is_empty()
            || declaration.transport != UpstreamTransport::Bridge
            || declaration.cache.is_some()
        {
            return Err(CaddyError::InvalidConfiguration(
                "sharing requires a private identity-protected bridge and public names".into(),
            ));
        }
        if sharing.policy == Policy::PartiuCalendarV1 {
            if !sharing.names.is_empty() || declaration.name != "partiu" {
                return Err(CaddyError::InvalidConfiguration(
                    "Partiu calendar feeds require the canonical private UI origin".into(),
                ));
            }
            let site = sites
                .iter_mut()
                .find(|site| site.name == declaration.name)
                .ok_or_else(|| CaddyError::InvalidConfiguration("sharing owner absent".into()))?;
            site.public_routes = Some(sharing.policy);
            continue;
        }
        if sharing.names.is_empty() {
            return Err(CaddyError::InvalidConfiguration(
                "sharing requires public names".into(),
            ));
        }
        let zone = zone.ok_or_else(|| {
            CaddyError::InvalidConfiguration("sharing requires the Cloudflare zone".into())
        })?;
        let mut resolved = Vec::new();
        for name in &sharing.names {
            super::validate_label(name, "sharing label")?;
            let hostname = format!("{name}.{zone}");
            if names.insert(hostname.clone(), "sharing").is_some() {
                return Err(CaddyError::InvalidConfiguration(
                    "duplicate sharing hostname".into(),
                ));
            }
            resolved.push(hostname);
        }
        let name = site_name(&declaration.name);
        if sites.iter().any(|site| site.name == name) {
            return Err(CaddyError::InvalidConfiguration(
                "duplicate sharing service".into(),
            ));
        }
        let mut site = sites
            .iter()
            .find(|site| site.name == declaration.name)
            .cloned()
            .ok_or_else(|| CaddyError::InvalidConfiguration("sharing owner absent".into()))?;
        site.name = name;
        site.hostname = resolved.remove(0);
        site.aliases = resolved;
        site.tailnet_identity = false;
        site.anonymous_token_refresh = false;
        site.access = SiteAccess::Public;
        site.public_routes = Some(sharing.policy);
        sites.push(site);
    }
    Ok(())
}

/// The pinned upstream router has four guest-upload API endpoints. They retain
/// native request-key validation; administrative API keys are never accepted there.
pub fn render(policy: Policy, upstream: &str, private_hostname: Option<&str>) -> String {
    // Gokapi constructs admin presigned URLs from its public base URL. Return
    // the browser to the private origin, where WhoIs and Gokapi authorize it.
    let admin_download = private_hostname.map_or_else(String::new, |host| {
        format!(
            r"        @presigned_download {{
            method GET
            path /downloadPresigned
            expression `{query}.matches('^key=[A-Za-z0-9]{{60}}$')`
        }}
        header @presigned_download Cache-Control no-store
        header @presigned_download Referrer-Policy no-referrer
        redir @presigned_download https://{host}/downloadPresigned?{query} 302
",
            query = "{http.request.uri.query}"
        )
    });

    match policy {
        Policy::PartiuCalendarV1 => String::new(),
        Policy::Gokapi224 => format!(
            r#"        @encoded_path expression `{{http.request.orig_uri}}.matches('^[^?]*%')`
        respond @encoded_path 403
{admin_download}        @sharing_home {{
            method GET HEAD
            path /
        }}
        handle @sharing_home {{
            header Content-Type "text/plain; charset=utf-8"
            header Cache-Control no-store
            respond "File sharing endpoint. Open a complete download or upload link provided by the sender." 200
        }}
        @share_read {{
            method GET HEAD
            path /d /d/* /dh/* /downloadFile /publicUpload /h/* /hotlink/* /error /favicon.ico /site.webmanifest /main.wasm /e2e.wasm /assets/* /css/* /js/* /static/*
        }}
        @share_post {{
            method POST
            path /d /downloadFile /api/uploadrequest/chunk/add /api/uploadrequest/chunk/complete /api/uploadrequest/chunk/reserve /api/uploadrequest/chunk/unreserve
        }}
        handle @share_read {{
            reverse_proxy {upstream} {{
                header_up -Authorization
            }}
        }}
        handle @share_post {{
            reverse_proxy {upstream} {{
                header_up -Authorization
            }}
        }}
        respond "Public sharing route denied" 403
"#
        ),
    }
}

#[cfg(test)]
mod tests;

/// Strip client identities before routes, then install declared public feed routes.
pub(super) fn render_pre_identity_routes(site: &CaddySite, hostname: &str) -> String {
    let mut config = String::from(
        "        request_header -X-Skillet-Peer\n        request_header -X-Skillet-Tag-Scope\n        request_header -X-Skillet-User\n        request_header -X-Webauth-User\n        request_header -Remote-User\n        request_header -Tailscale-User\n",
    );
    config.push_str(render_partiu_identity_scrub(site));
    config.push_str(&render_same_origin(site, hostname));
    config
}

/// Remove client-supplied shared-account identity before either provider gate.
pub(super) fn render_partiu_identity_scrub(site: &CaddySite) -> &'static str {
    if site.name == "partiu" {
        "        request_header -X-Partiu-Verified-User\n        request_header -X-Auth-Request-User\n        request_header -X-Auth-Request-Email\n        request_header -X-Forwarded-User\n        request_header -X-Forwarded-Email\n"
    } else {
        ""
    }
}

/// Propagate only the identity returned by the completed Google or tailnet gate.
pub(super) fn render_partiu_verified_identity(site: &CaddySite) -> &'static str {
    if site.name == "partiu" && site.tailnet_identity {
        "        @partiu_identity_missing expression `{http.request.header.X-Skillet-User} == \"\"`\n        respond @partiu_identity_missing 403\n        request_header X-Partiu-Verified-User {http.request.header.X-Skillet-User}\n"
    } else {
        ""
    }
}

/// Partiu's bearer-token endpoint lives on its canonical dashboard origin.
/// The raw URI excludes encoded paths, query strings and normalized variants.
pub(super) fn render_same_origin(site: &CaddySite, hostname: &str) -> String {
    if site.public_routes != Some(Policy::PartiuCalendarV1) || hostname != site.hostname {
        return String::new();
    }
    let upstream = super::upstream_target(site);
    format!(
        r"        @partiu_calendar {{
            method GET HEAD
            expression `{{http.request.orig_uri}}.matches('^/api/calendar-feeds/partiu_cal_[A-Za-z0-9_-]{{43}}/travel[.]ics$')`
        }}
        handle @partiu_calendar {{
            header Referrer-Policy no-referrer
            reverse_proxy {upstream} {{
                header_up -Authorization
                header_up -Cookie
                header_up -X-Auth-Request-User
                header_up -X-Auth-Request-Email
                header_up -X-Forwarded-User
                header_up -X-Forwarded-Email
                header_up -X-Skillet-User
                header_up -X-Skillet-Peer
                header_up -X-Skillet-Tag-Scope
                header_up -X-Webauth-User
                header_up -Remote-User
                header_up -Tailscale-User
                header_up -X-Partiu-Verified-User
            }}
        }}
"
    )
}

pub(super) fn oidc_navigation_guard(policy: Option<Policy>) -> &'static str {
    if policy == Some(Policy::PartiuCalendarV1) {
        " && !({http.request.method} == \"GET\" && {http.request.uri.path} == \"/api/auth/oidc/callback\" && {http.request.header.Origin} == \"\" && {http.request.header.Sec-Fetch-Mode} == \"navigate\" && {http.request.header.Sec-Fetch-Dest} == \"document\")"
    } else {
        ""
    }
}

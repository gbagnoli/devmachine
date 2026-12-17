//! Per-account routing for Dreeve through the shared dual-access login.
use crate::{dual_access, CaddyError};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

pub const ENTRY: &str = "dreever";
pub const PRIMARY: &str = "dreeve-primary";
pub const SECONDARY: &str = "dreeve-secondary";

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub google: String,
    pub tailnet: String,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub primary: Identity,
    pub secondary: Option<Identity>,
    #[serde(default)]
    pub publish_short_alias: bool,
}

fn invalid_policy() -> CaddyError {
    CaddyError::InvalidConfiguration("invalid or conflicting Dreeve identities".into())
}

impl Policy {
    pub fn accounts(&self) -> impl Iterator<Item = (&'static str, &Identity)> {
        std::iter::once((PRIMARY, &self.primary))
            .chain(self.secondary.iter().map(|identity| (SECONDARY, identity)))
    }

    pub fn validate(&self) -> Result<(), CaddyError> {
        for (_, identity) in self.accounts() {
            for login in [&identity.google, &identity.tailnet] {
                let (local, domain) = login.split_once('@').ok_or_else(invalid_policy)?;
                if local.is_empty()
                    || !local.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || b"._+-".contains(&byte)
                    })
                    || domain.bytes().any(|byte| byte.is_ascii_uppercase())
                    || crate::validate_domain(domain).is_err()
                {
                    return Err(invalid_policy());
                }
            }
        }
        if self.secondary.as_ref().is_some_and(|secondary| {
            secondary.google == self.primary.google || secondary.tailnet == self.primary.tailnet
        }) {
            return Err(invalid_policy());
        }
        Ok(())
    }

    /// Render canonical entry and account origins. The caller validates and
    /// registers their DNS names and attaches one private bridge per backend.
    pub fn render(&self, suffix: &str, login: &str) -> Result<String, CaddyError> {
        self.validate()?;
        crate::validate_domain(login)?;
        let entry = format!("{ENTRY}.{suffix}");
        crate::validate_domain(&entry)?;
        let mut output = site_start(&entry, login, false);
        for (backend, identity) in self.accounts() {
            let origin = format!("{backend}.{suffix}");
            crate::validate_domain(&origin)?;
            write_matcher(&mut output, backend, identity);
            let _ = writeln!(output, "        redir @{backend} https://{origin}/ 302");
        }
        output.push_str("        respond 403\n    }\n}\n");
        for (backend, identity) in self.accounts() {
            let origin = format!("{backend}.{suffix}");
            output.push_str(&site_start(&origin, login, true));
            write_matcher(&mut output, "owner", identity);
            let _ = writeln!(
                output,
                "        reverse_proxy @owner {backend}:8080 {{\n            header_up -X-Skillet-User\n        }}\n        respond 403\n    }}\n}}"
            );
        }
        Ok(output)
    }
}

fn site_start(hostname: &str, login: &str, account_site: bool) -> String {
    let path_check = if account_site {
        r#"({http.request.uri.path} == "/" || ({http.request.uri.path} == "/admin/login/oidc/callback" && {http.request.header.Origin} == ""))"#
    } else {
        r#"{http.request.uri.path} == "/""#
    };
    let mut site = format!(
        r#"
{hostname} {{
    tls {{
        resolvers 1.1.1.1 1.0.0.1
    }}
    route {{
        header Strict-Transport-Security "max-age=31536000"
        request_header -X-Skillet-User
        request_header -X-Skillet-Peer
        request_header -X-Skillet-Tag-Scope
        request_header -X-Webauth-User
        request_header -Remote-User
        request_header -Tailscale-User
        @foreign_origin expression `{{http.request.header.Origin}} != "" && {{http.request.header.Origin}} != "https://{hostname}"`
        respond @foreign_origin 403
        @foreign_request expression `{{http.request.header.Sec-Fetch-Site}} == "cross-site" && !({{http.request.method}} == "GET" && {path_check} && {{http.request.header.Sec-Fetch-Mode}} == "navigate" && {{http.request.header.Sec-Fetch-Dest}} == "document")`
        respond @foreign_request 403
"#
    );
    site.push_str(&dual_access::render_auth(hostname, login, "/", false));
    site
}

fn write_matcher(output: &mut String, name: &str, identity: &Identity) {
    // Match which auth adapter ran as well as its verified login. A login
    // attested by Google must never match another person's Tailnet mapping.
    let _ = writeln!(
        output,
        "        @{name} expression `(remote_ip('100.64.0.0/10', 'fd7a:115c:a1e0::/48') && {{http.request.header.X-Skillet-User}} == '{}') || (!remote_ip('100.64.0.0/10', 'fd7a:115c:a1e0::/48') && {{http.request.header.X-Skillet-User}} == '{}')`",
        identity.tailnet, identity.google
    );
}

pub const PAYLOAD_VERSION: u8 = 17;

pub struct Names {
    pub alias: String,
    pub entry: String,
    pub accounts: Vec<String>,
}

impl Policy {
    pub fn names(&self, sites: &crate::CaddySites) -> Result<Names, CaddyError> {
        self.validate()?;
        if self.accounts().any(|(_, identity)| {
            !sites.tailnet_users.contains(&identity.google)
                || !sites.tailnet_users.contains(&identity.tailnet)
        }) {
            return Err(CaddyError::InvalidConfiguration(
                "Dreeve identities must belong to the existing dual-access allowlist".into(),
            ));
        }
        let zone = sites
            .zone_domain
            .as_deref()
            .filter(|_| sites.google_oauth.is_some())
            .ok_or_else(|| {
                CaddyError::InvalidConfiguration("Dreeve requires a zone and Google login".into())
            })?;
        let suffix = &sites.machine_hostname;
        let names = Names {
            alias: format!("fit.{zone}"),
            entry: format!("{ENTRY}.{suffix}"),
            accounts: self
                .accounts()
                .map(|(name, _)| format!("{name}.{suffix}"))
                .collect(),
        };
        for name in std::iter::once(&names.alias)
            .chain(std::iter::once(&names.entry))
            .chain(&names.accounts)
        {
            crate::validate_domain(name)?;
            if name == suffix
                || sites
                    .services
                    .iter()
                    .any(|site| site.hostname == *name || site.aliases.contains(name))
            {
                return Err(CaddyError::InvalidConfiguration(
                    "Dreeve hostname already assigned".into(),
                ));
            }
        }
        Ok(names)
    }
}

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

//! Environment-scoped DNS inventory; no topology values are baked into images.
use crate::{
    cloudflare::Cloudflare,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::{Vault, VaultError},
};
use skillet_pihole::dns::{Input, Record};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Tailscale(#[from] crate::tailscale::TailscaleError),
    #[error("missing or invalid private DNS configuration at {0}; see the Pi-hole README")]
    Entry(String),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Config(#[from] skillet_pihole::dns::Error),
    #[error(transparent)]
    Cloudflare(#[from] crate::cloudflare::CloudflareError),
    #[error(transparent)]
    Caddy(#[from] skillet_caddy::CaddyError),
    #[error(transparent)]
    Guest(#[from] skillet_vm::Error),
}
pub fn prefix(policy: ProvisioningPolicy) -> String {
    format!("skillet/environments/{}/dns", policy.vault_name())
}
fn validate_collection_paths(root: &str, paths: &[String]) -> Result<(), Error> {
    // A misspelled collection group must not silently become an empty inventory.
    for path in paths {
        if let Some(relative) = path.strip_prefix(&format!("{root}/")) {
            if relative
                .split('/')
                .next()
                .is_some_and(|group| group.trim() == "entries" && group != "entries")
            {
                return Err(Error::Entry(path.clone()));
            }
        }
    }
    Ok(())
}

pub fn input(
    policy: ProvisioningPolicy,
    zone: &str,
    paths: &[String],
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<Input, Error> {
    let root = prefix(policy);
    let base_path = format!("{root}/local-prefix");
    let relative =
        lookup(&base_path, "Password")?.ok_or_else(|| Error::Entry(base_path.clone()))?;
    if !skillet_pihole::dns::valid_name(&relative) || !skillet_pihole::dns::valid_name(zone) {
        return Err(Error::Entry(base_path));
    }
    let base = format!("{relative}.{zone}");
    let ui_path = policy.ui_domain_entry();
    let ui_prefix = lookup(&ui_path, "Password")?;
    let ui_domain = skillet_caddy::resolve_ui_domain(zone, ui_prefix.as_deref())
        .map_err(|_| Error::Entry(ui_path))?
        .to_ascii_lowercase();
    let entries = format!("{root}/entries/");
    let mut records = Vec::new();
    let mut paths = paths.to_vec();
    paths.sort();
    validate_collection_paths(&root, &paths)?;
    for path in paths.iter().filter(|p| p.starts_with(&entries)) {
        let title = path
            .strip_prefix(&entries)
            .ok_or_else(|| Error::Entry(path.clone()))?;
        if title.contains('/') || !skillet_pihole::dns::valid_name(title) {
            return Err(Error::Entry(path.clone()));
        }
        let raw_names = lookup(path, "names")?
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| title.into());
        let names = raw_names
            .split([',', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|name| {
                if !skillet_pihole::dns::valid_name(name) {
                    return Err(Error::Entry(path.clone()));
                }
                Ok(format!("{name}.{base}"))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let mut addresses = Vec::new();
        if let Some(v) = lookup(path, "ipv4")?.filter(|s| !s.trim().is_empty()) {
            addresses.push(IpAddr::V4(
                v.trim()
                    .parse::<Ipv4Addr>()
                    .map_err(|_| Error::Entry(path.clone()))?,
            ));
        }
        if let Some(v) = lookup(path, "ipv6")?.filter(|s| !s.trim().is_empty()) {
            addresses.push(IpAddr::V6(
                v.trim()
                    .parse::<Ipv6Addr>()
                    .map_err(|_| Error::Entry(path.clone()))?,
            ));
        }
        records.push(Record { names, addresses });
    }
    // Physical addresses never enter disposable test configuration. Every production
    // resolver receives the same generated inventory, not just its own host record.
    if policy.environment() == Environment::Production {
        for profile in skillet_hosts::declared_profiles() {
            let Some(selection) = profile.host_network_selection() else {
                continue;
            };
            let host = profile.id.as_str();
            for (kind, selected) in [("wired", selection.wired), ("wifi", selection.wifi)] {
                if !selected {
                    continue;
                }
                let path = format!("skillet/hosts/{host}/network/{kind}");
                let ip = lookup(&path, "address")?
                    .ok_or_else(|| Error::Entry(path.clone()))?
                    .parse::<Ipv4Addr>()
                    .map_err(|_| Error::Entry(path))?;
                let name = if kind == "wired" || !selection.wired {
                    host.into()
                } else {
                    format!("{host}-wifi")
                };
                records.push(Record {
                    names: vec![format!("{name}.{base}")],
                    addresses: vec![ip.into()],
                });
            }
        }
    }
    let input = Input {
        version: 1,
        records,
    };
    input.validate()?;
    if input.records.iter().flat_map(|r| &r.names).any(|name| {
        name.eq_ignore_ascii_case(&ui_domain)
            || name
                .to_ascii_lowercase()
                .ends_with(&format!(".{ui_domain}"))
    }) {
        return Err(Error::Entry(entries));
    }
    Ok(input)
}

fn append_private_dashboard_record(
    input: &mut Input,
    vault: &Vault,
    zone: &str,
    policy: ProvisioningPolicy,
) -> Result<(), Error> {
    let prefix = vault.get(&policy.ui_domain_entry())?;
    let domain = skillet_caddy::resolve_ui_domain(zone, prefix.as_deref())?;
    let addresses = crate::tailscale::tailscale_credentials(vault)?.dashboard_addresses()?;
    input.records.push(Record {
        names: vec![skillet_caddy::pihole_dashboard::private_hostname(&domain)],
        addresses: vec![addresses.ipv4.into(), addresses.ipv6.into()],
    });
    Ok(())
}

pub fn deliver(
    host: &str,
    policy: ProvisioningPolicy,
    vault: &Vault,
    guest: &impl skillet_vm::transport::GuestTransport,
    activation: skillet_vm::credential::ActivationPolicy,
) -> Result<(), Error> {
    let profile = skillet_hosts::profile_for_name(host)
        .filter(|p| p.supports_service("pihole"))
        .ok_or_else(|| Error::Entry("host does not select Pi-hole".into()))?;
    let zone_id = vault
        .get(&policy.cloudflare_zone_entry())?
        .ok_or_else(|| Error::Entry(policy.cloudflare_zone_entry()))?;
    let token = vault
        .get("skillet/cloudflare/token-creator")?
        .ok_or_else(|| Error::Entry("skillet/cloudflare/token-creator".into()))?;
    let zone = Cloudflare::new().zone(&token, &zone_id)?;
    if zone.id != zone_id {
        return Err(Error::Entry(policy.cloudflare_zone_entry()));
    }
    let mut input = input(policy, &zone.name, &vault.entry_paths(), &|path, field| {
        vault.get_field(path, field)
    })?;
    let google_path = format!(
        "skillet/environments/{}/hosts/{host}/google/oauth",
        policy.vault_name()
    );
    if !profile.dual_access_services.is_empty() && vault.entry_paths().contains(&google_path) {
        let prefix = vault.get(&policy.ui_domain_entry())?;
        let domain = skillet_caddy::resolve_ui_domain(&zone.name, prefix.as_deref())?;
        let sites = skillet_caddy::CaddySites::from_host_with_zone(
            host,
            &skillet_caddy::UiEnvironment {
                ui_domain: domain,
                acme_staging: policy.acme_staging(),
            },
            &profile.ui_services(),
            Some(&zone.name),
        )?;
        let mut inventory = skillet_caddy::dual_access::DnsInventory::from_sites(
            &sites,
            profile.dual_access_services,
        )?;
        let output = guest.execute(
            &skillet_vm::transport::GuestCommand {
                program: "/usr/bin/sudo",
                arguments: &["-n", "podman", "exec", "tailscale", "tailscale", "ip"],
            },
            None,
        )?;
        if !output.status.success() {
            return Err(Error::Entry(
                "could not read guest tailnet addresses".into(),
            ));
        }
        let addresses = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::parse::<IpAddr>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| Error::Entry("invalid guest tailnet address".into()))?;
        if policy.environment() == Environment::Production
            && profile.pihole_dashboard == skillet_caddy::pihole_dashboard::Role::Dashboard
        {
            let name = format!(
                "{}.{}",
                skillet_caddy::pihole_dashboard::SERVICE,
                inventory.suffix
            );
            // The public short name redirects to this host name. Let LAN
            // resolvers follow public DNS for both ends of that redirect.
            inventory.ui_hostnames.remove(&name);
        }
        append_dreeve_names(&mut inventory, &profile, policy, vault);
        append_pilot_records(&mut input, inventory, addresses)?;
    }
    if policy.environment() == Environment::Production
        && profile.pihole_dashboard == skillet_caddy::pihole_dashboard::Role::Dashboard
        && (host != "donbot" || vault.entry_paths().contains(&google_path))
    {
        append_private_dashboard_record(&mut input, vault, &zone.name, policy)?;
    }
    if policy.environment() == Environment::Production
        && profile.pihole_dashboard != skillet_caddy::pihole_dashboard::Role::Disabled
    {
        let credentials = crate::tailscale::tailscale_credentials(vault)?;
        append_tailnet_devices(&mut input, crate::tailscale::dns_devices(&credentials)?)?;
    }
    skillet_vm::credential::install(
        guest,
        host,
        skillet_pihole::dns::CREDENTIAL,
        skillet_pihole::dns::UNIT,
        activation,
        input.payload()?.as_bytes(),
    )?;
    Ok(())
}
fn append_dreeve_names(
    inventory: &mut skillet_caddy::dual_access::DnsInventory,
    profile: &skillet_hosts::HostProfile,
    policy: ProvisioningPolicy,
    vault: &Vault,
) {
    if profile.supports_service("dreeve")
        && policy.environment() == Environment::Production
        && vault
            .entry_paths()
            .contains(&"skillet/dreeve/application/primary".into())
    {
        let suffix = &inventory.suffix;
        inventory.ui_hostnames.extend([
            format!("{}.{suffix}", skillet_caddy::dreeve::ENTRY),
            format!("{}.{suffix}", skillet_caddy::dreeve::PRIMARY),
        ]);
        if vault
            .entry_paths()
            .contains(&skillet_dreeve::Slot::Secondary.garmin_entry().into())
        {
            inventory
                .ui_hostnames
                .insert(format!("{}.{suffix}", skillet_caddy::dreeve::SECONDARY));
        }
    }
}

fn append_tailnet_devices(
    input: &mut Input,
    devices: Vec<crate::tailscale::DnsDevice>,
) -> Result<(), Error> {
    let mut seen = std::collections::BTreeSet::new();
    for device in devices {
        if !device.authorized
            || device.is_external
            || device
                .tags
                .iter()
                .any(|tag| tag == crate::tailscale::SMOKE_TAG)
        {
            continue;
        }
        let name = device.name.trim_end_matches('.').to_ascii_lowercase();
        if !name.ends_with(".ts.net")
            || !skillet_pihole::dns::valid_name(&name)
            || device
                .addresses
                .iter()
                .any(|ip| !skillet_caddy::auth::is_tailnet_ip(*ip) || !seen.insert(*ip))
        {
            return Err(Error::Entry(
                "invalid or ambiguous Tailscale DNS inventory".into(),
            ));
        }
        input.records.push(Record {
            names: vec![name],
            addresses: device.addresses,
        });
    }
    if seen.is_empty() {
        return Err(Error::Entry("Tailscale DNS inventory is empty".into()));
    }
    input.validate()?;
    Ok(())
}

fn append_pilot_records(
    input: &mut Input,
    inventory: skillet_caddy::dual_access::DnsInventory,
    addresses: Vec<IpAddr>,
) -> Result<(), Error> {
    inventory.pihole_hosts(&addresses)?;
    input.records.push(Record {
        names: inventory
            .ui_hostnames
            .into_iter()
            .chain([inventory.login_hostname])
            .collect(),
        addresses,
    });
    input.validate()?;
    Ok(())
}

#[cfg(test)]
#[path = "pihole_dns/tests.rs"]
mod tests;

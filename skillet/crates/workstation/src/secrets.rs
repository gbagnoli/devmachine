//! Read-only vault requirement auditing and its shared human documentation.
use crate::{
    configuration_templates,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::VaultError,
};
use serde::Deserialize;
use skillet_hosts::HostProfile;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};
use thiserror::Error;

const CATALOG: &str = include_str!("secret-requirements.json");
const INTRO: &str = "# Skillet secrets checklist\n\nVault: `$XDG_DATA_HOME/skillet/secrets.kdbx` (default:\n`~/.local/share/skillet/secrets.kdbx`). Paths are **group path + entry title**.\nUnless an entry documents other fields, put its value in **Password** and\nleave **Username** empty. `<environment>` is `prod` or `test`; `<host>` is the\ncanonical host name. Only prepare entries for enabled modules.\n\nAudit with `skillet secrets check` (all declared hosts, production), or\n`skillet secrets check --host clamps --environment test`. It checks required fields and their formats, without provider calls or generating secrets.\nMissing optional/generated/planned entries do not fail the check.\n\n<!-- Generated from skillet/crates/workstation/src/secret-requirements.json. -->\n";

#[derive(Debug, Error)]
pub enum CheckError {
    #[error("invalid secret requirements catalog: {0}")]
    Catalog(#[from] serde_json::Error),
    #[error("secret requirements catalog is inconsistent: {0}")]
    InvalidCatalog(String),
    #[error(transparent)]
    Template(#[from] configuration_templates::ConfigurationTemplateError),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    SwitchInventory(#[from] crate::switch_inventory::SwitchInventoryError),
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Required,
    Optional,
    Generated,
    Planned,
}

impl Status {
    const fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Optional => "Optional",
            Self::Generated => "Generated",
            Self::Planned => "Planned",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequirementGroup {
    module: String,
    required_by: Vec<String>,
    #[serde(default)]
    environments: Vec<String>,
    description: String,
    audit_host: Option<String>,
    template: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    status: Status,
    help: String,
    #[serde(default)]
    fields: Vec<FieldRequirement>,
    #[serde(default)]
    required_by: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldRequirement {
    name: String,
    #[serde(default)]
    rule: FieldRule,
    #[serde(default)]
    values: Vec<String>,
    #[serde(default)]
    optional: bool,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FieldRule {
    #[default]
    Nonempty,
    Hostname,
    Httpsorigin,
    Positiveid,
    Port,
    Choice,
    Sender,
    Tailnetusers,
    Tailnetuser,
    Ipv4,
    Mask,
    Interface,
    Ssid,
    Wifikey,
    Hatoken,
    Hapassword,
    Mqttpassword,
    Hex32,
    Hex64,
    Switchlist,
}

impl FieldRequirement {
    fn valid(&self, value: &str) -> bool {
        if matches!(self.rule, FieldRule::Switchlist) {
            return crate::switch_inventory::parse_names(value).is_ok();
        }
        if value.trim().is_empty() {
            return false;
        }
        match self.rule {
            FieldRule::Nonempty | FieldRule::Switchlist => true,
            FieldRule::Hatoken => skillet_homeassistant::backup::valid_token(value),
            FieldRule::Hapassword => skillet_homeassistant::backup::valid_password(value),
            FieldRule::Mqttpassword => skillet_homeassistant::zigbee::valid_password(value),
            FieldRule::Hex32 => skillet_media::valid_key(value),
            FieldRule::Hex64 => {
                value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
            }
            FieldRule::Port => value.parse::<u16>().is_ok_and(|port| port != 0),
            FieldRule::Choice => self.values.iter().any(|allowed| allowed == value),
            FieldRule::Httpsorigin => url::Url::parse(value).is_ok_and(|url| {
                url.scheme() == "https" && url.origin().ascii_serialization() == value
            }),
            FieldRule::Positiveid => value.parse::<u64>().is_ok_and(|id| id != 0),
            FieldRule::Hostname => valid_hostname(value),
            FieldRule::Sender => skillet_smtp::valid_sender(value),
            FieldRule::Ipv4 => skillet_network::valid_ipv4(value),
            FieldRule::Mask => skillet_network::prefix_from_mask(value).is_some(),
            FieldRule::Interface => skillet_network::valid_interface(value),
            FieldRule::Ssid => skillet_network::valid_ssid(value),
            FieldRule::Wifikey => skillet_network::valid_wifi_key(value),
            FieldRule::Tailnetuser => skillet_gokapi::valid_user(value),
            FieldRule::Tailnetusers => skillet_caddy::auth::Policy::parse_users(value).is_ok(),
        }
    }
}

fn valid_hostname(value: &str) -> bool {
    if value.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    let value = value.strip_suffix('.').unwrap_or(value);
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn catalog() -> Result<Vec<RequirementGroup>, CheckError> {
    let modules: Vec<RequirementGroup> = serde_json::from_str(CATALOG)?;
    if modules
        .windows(2)
        .any(|pair| pair[0].module.to_lowercase() >= pair[1].module.to_lowercase())
    {
        return Err(CheckError::InvalidCatalog(
            "modules must be alphabetical".into(),
        ));
    }
    Ok(modules)
}

/// Missing/invalid entry metadata only; never retains or renders secret values.
pub struct MissingEntry {
    pub module: String,
    pub path: String,
    pub guide: String,
    pub invalid: bool,
}

pub struct CheckReport {
    pub checked: usize,
    /// Vault entry paths whose declared fields passed validation. Never values.
    pub present: Vec<String>,
    pub missing: Vec<MissingEntry>,
    pub optional_absent: Vec<String>,
    pub notices: Vec<String>,
}

/// Find unreferenced Skillet entry paths across all supplied profiles and both
/// environments. Optional/generated entries and legacy readers count as used;
/// planned requirements do not. Personal vault entries are outside this audit.
pub fn unused_paths(
    profiles: &[HostProfile],
    stored: &[String],
) -> Result<Vec<String>, CheckError> {
    let mut used = BTreeSet::new();
    for module in catalog()? {
        for profile in profiles.iter().filter(|profile| {
            selected(&module, profile) || module.audit_host.as_deref() == Some(profile.id.as_str())
        }) {
            for environment in ["prod", "test"] {
                let references = module
                    .template
                    .as_deref()
                    .map(|service| {
                        configuration_templates::secret_paths(
                            service,
                            profile.id.as_str(),
                            environment,
                        )
                    })
                    .transpose()?;
                for entry in module
                    .entries
                    .iter()
                    .filter(|entry| entry_selected(entry, profile))
                {
                    if entry.status == Status::Planned {
                        continue;
                    }
                    let path = expand(&entry.path, profile.id.as_str(), environment);
                    if entry.status != Status::Required
                        || references
                            .as_ref()
                            .is_none_or(|paths| paths.contains(&path))
                    {
                        used.insert(path);
                    }
                }
                if let Some(paths) = references {
                    used.extend(paths);
                }
            }
        }
    }
    Ok(stored
        .iter()
        .filter(|path| {
            path.starts_with("skillet/") && !used.iter().any(|pattern| matches_entry(pattern, path))
        })
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}

/// Include dynamically referenced switch entries in the ordinary unused-entry
/// audit without ever reading their password values.
pub fn unused_paths_with_lookup(
    profiles: &[HostProfile],
    stored: &[String],
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<Vec<String>, CheckError> {
    let mut unused = unused_paths(profiles, stored)?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let references = crate::switch_inventory::referenced_entry_paths(
        profiles,
        ProvisioningPolicy::new(Environment::Production),
        stored,
        lookup,
    )?;
    for path in references {
        unused.remove(&path);
    }
    Ok(unused.into_iter().collect())
}

fn matches_entry(pattern: &str, path: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix("<record>") {
        return path
            .strip_prefix(prefix)
            .is_some_and(skillet_pihole::dns::valid_name);
    }
    let Some((prefix, suffix)) = pattern.split_once("<instance>") else {
        return pattern == path;
    };
    path.strip_prefix(prefix)
        .and_then(|v| v.strip_suffix(suffix))
        .is_some_and(|instance| skillet_vm::RunIdentity::new("fixture", instance).is_ok())
}

fn selected(module: &RequirementGroup, profile: &HostProfile) -> bool {
    module
        .required_by
        .iter()
        .any(|service| selected_capability(service, profile))
}

fn selected_for_policy(
    module: &RequirementGroup,
    profile: &HostProfile,
    policy: ProvisioningPolicy,
) -> bool {
    module.required_by.iter().any(|service| {
        selected_capability(service, profile)
            && (service != "ddns"
                || policy.environment() != Environment::Production
                || profile.supports_production_service("ddns"))
    })
}

fn entry_selected(entry: &Entry, profile: &HostProfile) -> bool {
    entry.required_by.is_empty()
        || entry
            .required_by
            .iter()
            .any(|service| selected_capability(service, profile))
}

fn selected_capability(service: &str, profile: &HostProfile) -> bool {
    if service == "pihole-password" {
        return profile
            .credential_consumers()
            .iter()
            .any(|consumer| consumer.credential == skillet_hosts::PIHOLE_WEB_PASSWORD_CREDENTIAL);
    }
    if service == "network-wired" {
        profile
            .host_network_selection()
            .is_some_and(|selection| selection.wired)
    } else if service == "network-wifi" {
        profile
            .host_network_selection()
            .is_some_and(|selection| selection.wifi)
    } else if service == "idrac-recovery" {
        profile.idrac_recovery
    } else if service == "storage" {
        true
    } else if service == "dual-access-ui" {
        !profile.dual_access_services.is_empty()
    } else if service == "tailnet-ui" {
        profile.ui_services().iter().any(|ui| ui.tailnet_identity)
    } else if service == "ui" {
        !profile.ui_services().is_empty()
    } else {
        profile.supports_service(service)
    }
}

fn expand(path: &str, host: &str, environment: &str) -> String {
    path.replace("<host>", host)
        .replace("<environment>", environment)
}

/// Check required manual entries for the selected canonical profiles.
/// Generated values may be absent; their presence alone does not prove recovery.
pub fn check(
    profiles: &[HostProfile],
    policy: ProvisioningPolicy,
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<CheckReport, CheckError> {
    let mut required = BTreeMap::new();
    for module in catalog()? {
        if !module.environments.is_empty()
            && !module
                .environments
                .iter()
                .any(|env| env == policy.vault_name())
        {
            continue;
        }
        for profile in profiles
            .iter()
            .filter(|profile| selected_for_policy(&module, profile, policy))
        {
            let host = profile.id.as_str();
            let paths = module
                .template
                .as_deref()
                .map(|service| {
                    configuration_templates::secret_paths(service, host, policy.vault_name())
                })
                .transpose()?;
            let entries = module
                .entries
                .iter()
                .filter(|entry| entry.status == Status::Required && entry_selected(entry, profile));
            let documented = entries
                .map(|entry| (expand(&entry.path, host, policy.vault_name()), entry))
                .collect::<BTreeMap<_, _>>();
            let paths = paths.unwrap_or_else(|| documented.keys().cloned().collect());
            for path in paths {
                let entry = documented.get(&path).ok_or_else(|| {
                    CheckError::InvalidCatalog(format!(
                        "document template reference {path} in {}",
                        module.module
                    ))
                })?;
                required.entry(path).or_insert_with(|| {
                    (
                        module.module.clone(),
                        format!("{} {}", module.description, entry.help),
                        entry.fields.clone(),
                    )
                });
            }
        }
    }
    let mut report = CheckReport {
        checked: required.len(),
        present: Vec::new(),
        missing: Vec::new(),
        optional_absent: Vec::new(),
        notices: Vec::new(),
    };
    for (path, (module, guide, fields)) in required {
        match validate_entry(path.clone(), module, guide, fields, lookup)? {
            Some(entry) => report.missing.push(entry),
            None => report.present.push(path),
        }
    }
    report.missing.sort_by(|a, b| {
        a.module
            .to_lowercase()
            .cmp(&b.module.to_lowercase())
            .then(a.path.cmp(&b.path))
    });
    Ok(report)
}

fn validate_entry(
    path: String,
    module: String,
    mut guide: String,
    mut fields: Vec<FieldRequirement>,
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<Option<MissingEntry>, CheckError> {
    if fields.is_empty() {
        fields.push(FieldRequirement {
            name: "Password".into(),
            rule: FieldRule::Nonempty,
            values: Vec::new(),
            optional: false,
        });
    }
    let mut invalid_fields = Vec::new();
    let mut present = false;
    let mut invalid = false;
    for field in fields {
        match lookup(&path, &field.name) {
            Ok(Some(value)) => {
                present = true;
                if !field.valid(&value) {
                    invalid_fields.push(field.name);
                }
            }
            Ok(None) if field.optional => {}
            Ok(None) => invalid_fields.push(field.name),
            Err(VaultError::Invalid(_)) => {
                invalid = true;
                invalid_fields.push(field.name);
            }
            Err(error) => return Err(error.into()),
        }
    }
    if invalid_fields.is_empty() {
        return Ok(None);
    }
    let _ = write!(
        guide,
        " Missing or invalid fields: {}.",
        invalid_fields.join(", ")
    );
    Ok(Some(MissingEntry {
        module,
        path,
        guide,
        invalid: invalid || present,
    }))
}

fn check_switch_entries(
    report: &mut CheckReport,
    profiles: &[HostProfile],
    policy: ProvisioningPolicy,
    stored: &[String],
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<(), CheckError> {
    let all_profiles = skillet_hosts::declared_profiles();
    let switch_audit =
        crate::switch_inventory::audit(profiles, &all_profiles, policy, stored, lookup)?;
    report.checked += switch_audit.checked;
    report.present.extend(
        switch_audit
            .present
            .into_iter()
            .filter(|path| !switch_audit.missing.iter().any(|issue| issue.path == *path)),
    );
    let switch_help = catalog()?
        .into_iter()
        .find(|module| module.module == "Network Switch Monitoring")
        .map_or_else(String::new, |module| module.description);
    for issue in switch_audit.missing {
        let mut guide = switch_help.clone();
        if !issue.fields.is_empty() {
            let _ = write!(
                guide,
                " Missing or invalid fields: {}.",
                issue.fields.join(", ")
            );
        }
        if let Some(detail) = issue.detail {
            let _ = write!(guide, " Reason: {detail}.");
        }
        report.missing.push(MissingEntry {
            module: "Network Switch Monitoring".into(),
            path: issue.path,
            guide,
            invalid: issue.invalid,
        });
    }
    Ok(())
}

/// Audit predeployment account entries in the explicit vault check only.
pub fn check_vault(
    profiles: &[HostProfile],
    policy: ProvisioningPolicy,
    stored: &[String],
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<CheckReport, CheckError> {
    let mut report = check_with_entries(profiles, policy, stored, lookup)?;
    for module in catalog()? {
        let Some(host) = module.audit_host.as_deref() else {
            continue;
        };
        if (!module.environments.is_empty()
            && !module
                .environments
                .iter()
                .any(|env| env == policy.vault_name()))
            || !profiles.iter().any(|profile| profile.id.as_str() == host)
        {
            continue;
        }
        if module.module == "Dreeve" {
            for slot in [
                skillet_dreeve::Slot::Primary,
                skillet_dreeve::Slot::Secondary,
            ] {
                if !stored.iter().any(|path| path == slot.garmin_entry()) {
                    continue;
                }
                let application = format!("skillet/dreeve/application/{}", slot.name());
                for field in ["google-login", "tailscale-login"] {
                    if lookup(&application, field)?.is_none() {
                        report.notices.push(format!(
                            "{application} has no {field}. Provider login uses the configured fallback; google-login is required if Garmin Username is absent."
                        ));
                    }
                }
            }
        }
        let already_selected = profiles
            .iter()
            .any(|profile| selected_for_policy(&module, profile, policy));
        for entry in module.entries {
            if entry.status == Status::Optional && !stored.contains(&entry.path) {
                if entry.path == skillet_dreeve::Slot::Secondary.garmin_entry() {
                    report.optional_absent.push(entry.path);
                }
                continue;
            }
            if already_selected || !matches!(entry.status, Status::Required | Status::Optional) {
                continue;
            }
            report.checked += 1;
            let path = entry.path;
            match validate_entry(
                path.clone(),
                module.module.clone(),
                format!("{} {}", module.description, entry.help),
                entry.fields,
                lookup,
            )? {
                Some(issue) => report.missing.push(issue),
                None => report.present.push(path),
            }
        }
    }
    report.present.sort();
    Ok(report)
}

/// Audit dynamic DNS inventory through the same pure compiler used by delivery.
pub fn check_with_entries(
    profiles: &[HostProfile],
    policy: ProvisioningPolicy,
    stored: &[String],
    lookup: &impl Fn(&str, &str) -> Result<Option<String>, VaultError>,
) -> Result<CheckReport, CheckError> {
    let mut report = check(profiles, policy, lookup)?;
    check_switch_entries(&mut report, profiles, policy, stored, lookup)?;
    let mut audited = report
        .present
        .iter()
        .cloned()
        .chain(report.missing.iter().map(|entry| entry.path.clone()))
        .collect::<BTreeSet<_>>();
    for module in catalog()? {
        if !module.environments.is_empty()
            && !module.environments.iter().any(|e| e == policy.vault_name())
        {
            continue;
        }
        for profile in profiles
            .iter()
            .filter(|profile| selected_for_policy(&module, profile, policy))
        {
            for entry in module.entries.iter().filter(|e| {
                matches!(e.status, Status::Optional | Status::Generated)
                    && entry_selected(e, profile)
                    // Structured DNS collections use the delivery compiler below;
                    // their Password field is intentionally unused.
                    && !e.path.ends_with("<record>")
            }) {
                let pattern = expand(&entry.path, profile.id.as_str(), policy.vault_name());
                if pattern
                    .strip_prefix("skillet/environments/")
                    .is_some_and(|suffix| suffix.split('/').next() != Some(policy.vault_name()))
                {
                    continue;
                }
                for path in stored.iter().filter(|path| matches_entry(&pattern, path)) {
                    if !audited.insert(path.clone()) {
                        continue;
                    }
                    report.checked += 1;
                    match validate_entry(
                        path.clone(),
                        module.module.clone(),
                        format!("{} {}", module.description, entry.help),
                        entry.fields.clone(),
                        lookup,
                    )? {
                        Some(mut invalid) => {
                            invalid.invalid = true;
                            report.missing.push(invalid);
                        }
                        None => report.present.push(path.clone()),
                    }
                }
            }
        }
    }
    if profiles.iter().any(|p| p.supports_service("pihole")) {
        let prefix = format!("{}/entries/", crate::pihole_dns::prefix(policy));
        let entries = stored
            .iter()
            .filter(|p| {
                p.starts_with(&prefix)
                    && p.strip_prefix(&prefix)
                        .is_some_and(skillet_pihole::dns::valid_name)
            })
            .cloned()
            .collect::<Vec<_>>();
        report.checked += entries.len();
        // Provider-free validation uses a reserved zone; live delivery resolves
        // and validates the real provider zone before any guest mutation.
        if let Err(error) = crate::pihole_dns::input(policy, "example.invalid", stored, lookup) {
            let path = match error {
                crate::pihole_dns::Error::Vault(error) => return Err(error.into()),
                crate::pihole_dns::Error::Entry(path) => path,
                _ => prefix,
            };
            let schema = catalog()?
                .into_iter()
                .find(|m| m.module == "Pi-hole")
                .and_then(|m| m.entries.into_iter().find(|e| e.path.ends_with("<record>")))
                .map_or_else(String::new, |entry| entry.help);
            report.missing.push(MissingEntry {
                module: "Pi-hole".into(), path,
                guide: format!("Invalid private DNS inventory or generated-host/UI namespace conflict. Use the exact dns/entries group name without whitespace. {schema}"), invalid: true,
            });
        } else {
            report.present.extend(entries);
        }
    }
    report.present.sort();
    report.present.dedup();
    Ok(report)
}

/// Render the same instructions used by the checker as the root checklist.
pub fn documentation() -> Result<String, CheckError> {
    let mut output = INTRO.to_string();
    for module in catalog()? {
        // Writing to String is infallible.
        let _ = write!(output, "\n## {}\n\n{}\n", module.module, module.description);
        if !module.entries.is_empty() {
            output.push_str(
                "\n| Entry | Status | Fields / how to obtain them |\n| --- | --- | --- |\n",
            );
            for entry in module.entries {
                let _ = writeln!(
                    output,
                    "| `{}` | {} | {} |",
                    entry.path,
                    entry.status.label(),
                    entry.help
                );
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
#[path = "secrets/tests.rs"]
mod tests;

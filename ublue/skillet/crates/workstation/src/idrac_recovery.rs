//! Production recovery credential and Cloudflare resource reconciliation.
use crate::{
    cloudflare::{recovery_tunnel::RecoveryRoute, Cloudflare, CloudflareError},
    deployment,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::{SecretStore, Vault, VaultError, VaultSecretStore},
};
use serde::{Deserialize, Serialize};
use skillet_hosts::idrac_recovery::{
    Input, APPLY_UNIT, CONFIG_CREDENTIAL, CONFIG_FIELDS, SCALEWAY_CREDENTIAL,
};
use skillet_vm::{
    credential::{self, ActivationPolicy},
    transport::GuestTransport,
};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("missing iDRAC recovery field {0}")]
    Missing(&'static str),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Provider(#[from] CloudflareError),
    #[error(transparent)]
    Deployment(#[from] deployment::DeploymentError),
    #[error(transparent)]
    Guest(#[from] skillet_vm::Error),
    #[error(transparent)]
    Host(#[from] skillet_hosts::ApplyError),
    #[error("invalid iDRAC recovery receipt or payload")]
    Json(#[from] serde_json::Error),
}

#[derive(Deserialize, Serialize)]
struct Owner {
    id: uuid::Uuid,
    zone: String,
    hosts: [String; 2],
}

fn https_host(value: &str) -> Result<String, Error> {
    let url = url::Url::parse(value).map_err(|_| Error::Invalid("invalid iDRAC HTTPS origin"))?;
    if url.scheme() != "https"
        || url.origin().ascii_serialization() != value
        || url.port().is_some()
    {
        return Err(Error::Invalid(
            "use a plain HTTPS origin for each iDRAC host or issuer",
        ));
    }
    url.host_str()
        .map(str::to_owned)
        .ok_or(Error::Invalid("invalid iDRAC HTTPS origin"))
}

pub fn deliver(
    host: &str,
    policy: ProvisioningPolicy,
    vault: &mut Vault,
    key_file: Option<&Path>,
    guest: &impl GuestTransport,
    activation: ActivationPolicy,
) -> Result<(), Error> {
    if policy.environment() != Environment::Production
        || !skillet_hosts::profile_for_name(host).is_some_and(|profile| profile.idrac_recovery)
    {
        return Err(Error::Invalid(
            "iDRAC recovery requires its selected production host",
        ));
    }
    let entry = format!("skillet/environments/prod/hosts/{host}/idrac-recovery");
    let field = |name| {
        vault
            .get_field(&entry, name)?
            .filter(|value| !value.trim().is_empty())
            .ok_or(Error::Missing(name))
    };
    let scaleway = field("Password")?;
    let settings = CONFIG_FIELDS
        .into_iter()
        .map(|name| Ok((name.into(), field(name)?)))
        .collect::<Result<std::collections::BTreeMap<_, _>, Error>>()?;
    let mut input = Input {
        version: 1,
        settings,
        tunnel_token: String::new(),
    };
    input.configuration()?;
    let names = [
        https_host(&input.settings["RECOVERY_ORIGIN"])?,
        https_host(&input.settings["CONSOLE_ORIGIN"])?,
    ];
    let issuer = https_host(&input.settings["ACCESS_ISSUER"])?;
    let team = issuer
        .strip_suffix(".cloudflareaccess.com")
        .filter(|team| !team.is_empty() && !team.contains('.'))
        .ok_or(Error::Invalid(
            "iDRAC Access issuer must be a Cloudflare team domain",
        ))?;
    let zone_id = vault
        .get(&policy.cloudflare_zone_entry())?
        .ok_or(Error::Invalid("missing production Cloudflare zone ID"))?;
    let manager = vault
        .get("skillet/cloudflare/token-creator")?
        .ok_or(Error::Invalid("missing Cloudflare token creator"))?;
    deployment::verify_host(host, guest)?;
    let api = Cloudflare::new();
    let zone = api.zone(&manager, zone_id.trim())?;
    let account = Cloudflare::account_id(&zone)?;
    if names[0] == names[1]
        || !names
            .iter()
            .all(|name| name.ends_with(&format!(".{}", zone.name)))
    {
        return Err(Error::Invalid(
            "recovery origins must be distinct names in the configured Cloudflare zone",
        ));
    }
    let routes = [
        RecoveryRoute {
            hostname: &names[0],
            port: 18080,
        },
        RecoveryRoute {
            hostname: &names[1],
            port: 15800,
        },
    ];
    let audience = &input.settings["ACCESS_AUDIENCE"];
    api.verify_recovery_access(&manager, account, audience, &routes)?;

    let owner_path = format!("{entry}-tunnel-owner");
    let mut store = VaultSecretStore::new(vault, key_file);
    let owner = tunnel_owner(&mut store, &owner_path, &zone.id, &names)?;
    let tunnel_name = format!("skillet-{host}-idrac-{}", owner.id);
    let tunnel = api.ensure_recovery_tunnel(&manager, account, &tunnel_name)?;
    input.tunnel_token =
        api.configure_recovery_tunnel(&manager, account, tunnel, team, audience, &routes)?;
    api.publish_recovery_dns(&manager, &zone.id, tunnel, &tunnel_name, &routes)?;
    let input = serde_json::to_vec(&input)?;
    credential::install_set(
        guest,
        host,
        APPLY_UNIT,
        activation,
        &[
            (CONFIG_CREDENTIAL, input.as_slice()),
            (SCALEWAY_CREDENTIAL, scaleway.as_bytes()),
        ],
    )?;
    Ok(())
}

fn tunnel_owner(
    store: &mut impl SecretStore,
    path: &str,
    zone: &str,
    names: &[String; 2],
) -> Result<Owner, Error> {
    let owner = if let Some(record) = store.get(path)? {
        serde_json::from_str::<Owner>(&record)?
    } else {
        let owner = Owner {
            id: uuid::Uuid::new_v4(),
            zone: zone.into(),
            hosts: names.clone(),
        };
        store.save_verified(path, &serde_json::to_string(&owner)?)?;
        owner
    };
    if owner.zone != zone || &owner.hosts != names {
        return Err(Error::Invalid(
            "recovery tunnel receipt belongs to a different zone or hostname pair",
        ));
    }
    store.ensure_unchanged()?;
    Ok(owner)
}

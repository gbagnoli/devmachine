//! Resolve Dreeve account inputs at the workstation boundary.
use crate::{
    credential_delivery::CredentialDeliveryError,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::Vault,
};
use skillet_caddy::dreeve::{Identity, Policy};
use skillet_dreeve::{ApplicationAccount, Deployment, Slot};

pub struct Inputs {
    pub policy: Policy,
    pub deployment: Deployment,
}

pub fn configured(
    host: &str,
    policy: ProvisioningPolicy,
    vault: &Vault,
) -> Result<Option<Inputs>, CredentialDeliveryError> {
    (policy.environment() == Environment::Production
        && skillet_hosts::profile_for_name(host)
            .is_some_and(|profile| profile.supports_service("dreeve"))
        && vault
            .entry_paths()
            .contains(&"skillet/dreeve/application/primary".into()))
    .then(|| load(vault))
    .transpose()
}

fn load(vault: &Vault) -> Result<Inputs, CredentialDeliveryError> {
    let paths = vault.entry_paths();
    let (primary, primary_application) = load_account(vault, Slot::Primary)?;
    let secondary = paths
        .contains(&Slot::Secondary.garmin_entry().to_string())
        .then(|| load_account(vault, Slot::Secondary))
        .transpose()?;
    let (secondary, secondary_application) = secondary.unzip();
    let publish_short_alias = match vault
        .get_field("skillet/dreeve/application/primary", "publish-alias")?
        .as_deref()
    {
        None | Some("no") => false,
        Some("yes") => true,
        Some(_) => {
            return Err(CredentialDeliveryError::Invalid(
                "Dreeve publish-alias must be yes or no".into(),
            ))
        }
    };
    let policy = Policy {
        primary,
        secondary,
        publish_short_alias,
    };
    policy
        .validate()
        .map_err(|error| CredentialDeliveryError::Invalid(error.to_string()))?;
    Ok(Inputs {
        policy,
        deployment: Deployment {
            version: 1,
            primary: primary_application,
            secondary: secondary_application,
        },
    })
}

fn load_account(
    vault: &Vault,
    slot: Slot,
) -> Result<(Identity, ApplicationAccount), CredentialDeliveryError> {
    let field = |path: &str, name: &str| {
        vault
            .get_field(path, name)?
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                CredentialDeliveryError::Invalid(format!("KeePassXC entry {path} requires {name}"))
            })
    };
    let garmin = slot.garmin_entry();
    let email = field(garmin, "Username")?;
    if !skillet_smtp::valid_sender(&email) {
        return Err(CredentialDeliveryError::Invalid(format!(
            "KeePassXC entry {garmin} requires a valid Garmin email"
        )));
    }
    field(garmin, "Password")?;
    let path = format!("skillet/dreeve/application/{}", slot.name());
    let identity = Identity {
        google: vault
            .get_field(&path, "google-login")?
            .unwrap_or_else(|| email.clone()),
        tailnet: vault
            .get_field(&path, "tailscale-login")?
            .unwrap_or_else(|| email.clone()),
    };
    let application = ApplicationAccount {
        admin_username: field(&path, "Username")?,
        admin_password_hash: field(&path, "Password")?,
        app_secret: field(&path, "app-secret")?,
        garmin_email: email,
        garmin_since: vault
            .get_field(garmin, "since")?
            .unwrap_or_else(|| if slot == Slot::Primary { "-30d" } else { "now" }.into()),
    };
    Ok((identity, application))
}

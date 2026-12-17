//! Resolve Dreeve account inputs at the workstation boundary.
use crate::{
    credential_delivery::CredentialDeliveryError,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::Vault,
};
use skillet_caddy::dreeve::{Identity, Policy};
use skillet_dreeve::{ApplicationAccount, Deployment, GoogleOidc, Slot};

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
    let version = if primary_application.google_oidc.is_some()
        || secondary_application
            .as_ref()
            .is_some_and(|account| account.google_oidc.is_some())
    {
        2
    } else {
        1
    };
    Ok(Inputs {
        policy,
        deployment: Deployment {
            version,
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
    let google_oidc = google_oidc(vault, &path, &identity.google)?;
    let admin_password_hash = match vault.get_field(&path, "oidc-only")?.as_deref() {
        None | Some("no") => field(&path, "Password")?,
        Some("yes") if google_oidc.is_some() => String::new(),
        _ => {
            return Err(CredentialDeliveryError::Invalid(format!(
                "{path}: oidc-only needs Google OIDC and must be yes or no"
            )))
        }
    };
    let application = ApplicationAccount {
        admin_username: field(&path, "Username")?,
        admin_password_hash,
        google_oidc,
        app_secret: field(&path, "app-secret")?,
        garmin_email: email,
        garmin_since: vault
            .get_field(garmin, "since")?
            .unwrap_or_else(|| if slot == Slot::Primary { "-30d" } else { "now" }.into()),
    };
    Ok((identity, application))
}

fn google_oidc(
    vault: &Vault,
    path: &str,
    email: &str,
) -> Result<Option<GoogleOidc>, CredentialDeliveryError> {
    let client = vault.get_field(path, "oidc-client-id")?;
    let secret = vault.get_field(path, "oidc-client-secret")?;
    match (client, secret) {
        (None, None) => Ok(None),
        (Some(client_id), Some(client_secret)) => {
            let oidc = GoogleOidc {
                client_id,
                client_secret,
                allowed_email: email.into(),
            };
            oidc.validate()
                .map_err(|error| CredentialDeliveryError::Invalid(format!("{path}: {error}")))?;
            Ok(Some(oidc))
        }
        _ => Err(CredentialDeliveryError::Invalid(format!(
            "{path} requires both oidc-client-id and oidc-client-secret"
        ))),
    }
}

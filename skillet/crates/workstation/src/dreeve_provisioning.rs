//! Resolve Dreeve account inputs at the workstation boundary.
use crate::{
    credential_delivery::CredentialDeliveryError,
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::Vault,
};
use skillet_caddy::{
    dreeve::{Identity, Policy},
    dual_access::GoogleCredentials,
};
use skillet_dreeve::{ApplicationAccount, Deployment, GoogleOidc, Slot};

pub struct Inputs {
    pub policy: Policy,
    pub deployment: Deployment,
}

pub fn configured(
    host: &str,
    policy: ProvisioningPolicy,
    vault: &Vault,
    google: Option<&GoogleCredentials>,
) -> Result<Option<Inputs>, CredentialDeliveryError> {
    (policy.environment() == Environment::Production
        && skillet_hosts::profile_for_name(host)
            .is_some_and(|profile| profile.supports_service("dreeve"))
        && vault
            .entry_paths()
            .contains(&"skillet/dreeve/application/primary".into()))
    .then(|| {
        let google = google.ok_or_else(|| {
            CredentialDeliveryError::Invalid(
                "Dreeve requires the existing host Google OAuth entry".into(),
            )
        })?;
        load(vault, google.oidc_client())
    })
    .transpose()
}

fn load(vault: &Vault, google_client: (&str, &str)) -> Result<Inputs, CredentialDeliveryError> {
    let paths = vault.entry_paths();
    let (primary, primary_application) = load_account(vault, Slot::Primary, google_client)?;
    let secondary = paths
        .contains(&Slot::Secondary.garmin_entry().to_string())
        .then(|| load_account(vault, Slot::Secondary, google_client))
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
            version: 2,
            primary: primary_application,
            secondary: secondary_application,
        },
    })
}

fn load_account(
    vault: &Vault,
    slot: Slot,
    (client_id, client_secret): (&str, &str),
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
    let path = format!("skillet/dreeve/application/{}", slot.name());
    let retained_email = vault
        .get_field(garmin, "Username")?
        .filter(|value| !value.trim().is_empty());
    let google = vault
        .get_field(&path, "google-login")?
        .or_else(|| retained_email.clone())
        .ok_or_else(|| {
            CredentialDeliveryError::Invalid(format!(
                "{path} requires google-login when the optional Garmin Username is absent"
            ))
        })?;
    let identity = Identity {
        tailnet: vault
            .get_field(&path, "tailscale-login")?
            .unwrap_or_else(|| google.clone()),
        google,
    };
    let google_oidc = GoogleOidc {
        client_id: client_id.into(),
        client_secret: client_secret.into(),
        allowed_email: identity.google.clone(),
    };
    google_oidc
        .validate()
        .map_err(|error| CredentialDeliveryError::Invalid(format!("{path}: {error}")))?;
    let admin_password_hash = match vault.get_field(&path, "oidc-only")?.as_deref() {
        None | Some("no") => field(&path, "Password")?,
        Some("yes") => String::new(),
        _ => {
            return Err(CredentialDeliveryError::Invalid(format!(
                "{path}: oidc-only must be yes or no"
            )))
        }
    };
    let application = ApplicationAccount {
        admin_username: field(&path, "Username")?,
        admin_password_hash,
        google_oidc: Some(google_oidc),
        app_secret: field(&path, "app-secret")?,
        garmin_email: retained_email.unwrap_or_default(),
        garmin_since: vault
            .get_field(garmin, "since")?
            .unwrap_or_else(|| if slot == Slot::Primary { "-30d" } else { "now" }.into()),
    };
    Ok((identity, application))
}

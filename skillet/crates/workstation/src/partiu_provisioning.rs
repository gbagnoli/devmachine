//! Resolve Partiu settings and deliver them as one encrypted guest credential.
use crate::{
    credential_delivery::{self, CredentialDeliveryError},
    provisioning_policy::{Environment, ProvisioningPolicy},
    vault::SecretStore,
};
use skillet_caddy::dual_access::GoogleCredentials;
use skillet_partiu::{AiSuggestions, OidcSettings, Settings, APPLY_UNIT, CREDENTIAL};
use skillet_vm::{credential, transport::GuestTransport};

const SECRET_KEY: &str = "skillet/partiu/secret-key";
const CARTO_KEY: &str = "skillet/partiu/carto-api-key";
const AVIATIONSTACK_KEY: &str = "skillet/partiu/aviationstack-api-key";
const AI_PROVIDER: &str = "skillet/partiu/ai-suggestions-provider";
const AI_MODEL: &str = "skillet/partiu/ai-suggestions-model";
const AI_BASE_URL: &str = "skillet/partiu/ai-suggestions-base-url";
const AI_API_KEY: &str = "skillet/partiu/ai-suggestions-api-key";

pub fn deliver(
    host: &str,
    policy: ProvisioningPolicy,
    instance: Option<&str>,
    store: &mut impl SecretStore,
    guest: &impl GuestTransport,
    activation: credential::ActivationPolicy,
    google: Option<(&GoogleCredentials, &str)>,
) -> Result<(), CredentialDeliveryError> {
    let profile = skillet_hosts::profile_for_name(host)
        .filter(|profile| profile.supports_service("partiu"))
        .ok_or_else(|| invalid("host does not declare Partiu"))?;
    let key_path = if policy.environment() == Environment::Test {
        let instance = instance
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            .ok_or_else(|| invalid("test Partiu delivery requires a valid instance name"))?;
        format!("skillet/environments/test/hosts/{host}/instances/{instance}/partiu/secret-key")
    } else {
        SECRET_KEY.to_owned()
    };
    let secret_key = if let Some(value) = store.get(&key_path)? {
        value
    } else {
        if credential_delivery::remote_credential_present(profile.id.as_str(), CREDENTIAL, guest)? {
            return Err(invalid("Partiu credential exists but its KeePassXC secret key is missing; restore it before delivery"));
        }
        let state_path = profile
            .services
            .iter()
            .find_map(|service| match service.config {
                skillet_hosts::ServiceConfig::Partiu(config) => Some(config.state_path),
                _ => None,
            })
            .ok_or_else(|| invalid("Partiu state path is missing from the host declaration"))?;
        if retained_state_present(state_path, guest)? {
            return Err(invalid("Partiu state exists but its KeePassXC secret key is missing; restore it before delivery"));
        }
        let value = credential_delivery::random_password()?;
        store.ensure_unchanged()?;
        store.save_verified(&key_path, &value)?;
        store.ensure_unchanged()?;
        value
    };
    let production = policy.environment() == Environment::Production;
    let optional = |path: &str| {
        if production {
            store.get(path).map(|v| v.filter(|s| !s.trim().is_empty()))
        } else {
            Ok(None)
        }
    };
    let ai_provider = optional(AI_PROVIDER)?;
    let ai_model = optional(AI_MODEL)?;
    let ai_base_url = optional(AI_BASE_URL)?;
    let configured_key = optional(AI_API_KEY)?;
    let ai_suggestions =
        match (ai_provider, ai_model, ai_base_url, configured_key) {
            (None, None, None, None) => None,
            (Some(provider), model, base_url, api_key) => Some(AiSuggestions {
                provider,
                model,
                base_url,
                api_key,
            }),
            _ => return Err(invalid(
                "AI suggestions require an explicit provider; model, API key and base URL depend on provider",
            )),
        };
    let oidc = google.map(|(google, origin)| {
        let (client_id, client_secret) = google.oidc_client();
        OidcSettings {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri: format!("{}/api/auth/oidc/callback", origin.trim_end_matches('/')),
        }
    });
    let settings = Settings {
        secret_key,
        carto_api_key: optional(CARTO_KEY)?,
        aviationstack_api_key: optional(AVIATIONSTACK_KEY)?,
        ai_suggestions,
        oidc,
    };
    settings
        .validate()
        .map_err(|_| invalid("invalid Partiu settings"))?;
    let payload = serde_json::to_vec(&settings)
        .map_err(|_| invalid("could not serialize Partiu settings"))?;
    credential::install(
        guest,
        profile.id.as_str(),
        CREDENTIAL,
        APPLY_UNIT,
        activation,
        &payload,
    )?;
    Ok(())
}

fn invalid(message: &str) -> CredentialDeliveryError {
    CredentialDeliveryError::Invalid(message.into())
}

fn retained_state_present(
    path: &str,
    guest: &impl GuestTransport,
) -> Result<bool, CredentialDeliveryError> {
    let receipt = format!("{path}/{}", skillet_partiu::KEY_RECEIPT);
    let database = format!("{path}/data/partiu.db");
    let output = guest.execute(&skillet_vm::transport::GuestCommand {
        program: "/usr/bin/sudo",
        arguments: &["-n", "/bin/sh", "-c", "if [ -e \"$1\" ] || [ -L \"$1\" ] || [ -e \"$2\" ] || [ -L \"$2\" ]; then printf present; else printf absent; fi", "skillet-partiu-state-check", &receipt, &database],
    }, None)?;
    if !output.status.success() {
        return Err(invalid(
            "Partiu retained-state check failed; no replacement key was generated",
        ));
    }
    match output.stdout.as_slice() {
        b"present" => Ok(true),
        b"absent" => Ok(false),
        _ => Err(invalid(
            "host returned an unrecognized Partiu retained-state result",
        )),
    }
}

#[cfg(test)]
#[path = "partiu_provisioning/tests.rs"]
mod tests;

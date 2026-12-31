//! Guest runtime declaration for the single Partiu instance.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use skillet_core::{
    files::{FileError, FileMutationResource, FileReadResource, Ownership, StorageResource},
    system::{AccountLookupResource, PodmanSecretResource, ServiceResource, SystemError},
};
use skillet_podman::{
    MountDependency, NetworkAttachment, PodmanConfig, ProcessIdentity, QuadletSecret, SecretTarget,
    Volume,
};
use std::{collections::BTreeMap, path::Path};
use thiserror::Error;

pub mod backup;
pub mod proxy;

pub const IMAGE: &str = "ghcr.io/gbagnoli/partiu:latest";
pub const PORT: u16 = 8000;
pub const CREDENTIAL: &str = "partiu_settings";
pub const APPLY_UNIT: &str = "skillet-partiu-apply.service";
pub const KEY_RECEIPT: &str = ".skillet-secret-key.sha256";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    pub state_path: &'static str,
    pub backup_path: &'static str,
    pub backup_subvolume: &'static str,
    pub owner: &'static str,
    pub group: &'static str,
    pub openai_email_fallback: bool,
}

fn is_native_openai_base_url(url: &str) -> bool {
    url.trim_end_matches('/') == "https://api.openai.com/v1"
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiSuggestions {
    pub provider: String,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcSettings {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedAdmin {
    pub user_id: u64,
    pub logins: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub secret_key: String,
    pub carto_api_key: Option<String>,
    pub aviationstack_api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsplash_access_key: Option<String>,
    pub ai_suggestions: Option<AiSuggestions>,
    pub oidc: Option<OidcSettings>,
    #[serde(default)]
    pub shared_admin: Option<SharedAdmin>,
}

impl Settings {
    pub fn validate(&self) -> Result<(), Error> {
        if self.secret_key.len() != 64 || !self.secret_key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Invalid("secret key"));
        }
        for key in [
            self.carto_api_key.as_deref(),
            self.aviationstack_api_key.as_deref(),
            self.unsplash_access_key.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !valid_secret(key) {
                return Err(Error::Invalid("API key"));
            }
        }
        if let Some(ai) = &self.ai_suggestions {
            if !matches!(
                ai.provider.as_str(),
                "anthropic" | "openai" | "openai-compatible" | "ollama"
            ) || ai.model.as_ref().is_some_and(|s| !valid_word(s))
                || (ai.provider != "anthropic" && ai.model.is_none())
                || ai.api_key.as_ref().is_some_and(|s| !valid_secret(s))
                || (matches!(ai.provider.as_str(), "anthropic" | "openai") && ai.api_key.is_none())
                || (matches!(ai.provider.as_str(), "openai-compatible" | "ollama")
                    && ai.base_url.is_none())
                || ai.base_url.as_ref().is_some_and(|s| !valid_url(s))
            {
                return Err(Error::Invalid("AI suggestions"));
            }
        }
        if let Some(oidc) = &self.oidc {
            if !valid_word(&oidc.client_id)
                || !valid_secret(&oidc.client_secret)
                || !valid_url(&oidc.redirect_uri)
                || !oidc.redirect_uri.ends_with("/api/auth/oidc/callback")
            {
                return Err(Error::Invalid("Google OIDC"));
            }
        }
        if let Some(shared) = &self.shared_admin {
            if shared.user_id == 0
                || shared.user_id > i64::MAX as u64
                || shared.logins.len() != 2
                || shared.logins[0].eq_ignore_ascii_case(&shared.logins[1])
                || shared.logins.iter().any(|login| {
                    login.is_empty()
                        || login.len() > 254
                        || !login.contains('@')
                        || login
                            .bytes()
                            .any(|b| b.is_ascii_whitespace() || !b.is_ascii_graphic())
                })
                || self.oidc.is_some()
            {
                return Err(Error::Invalid("shared admin"));
            }
        }
        Ok(())
    }
}
fn valid_secret(s: &str) -> bool {
    !s.is_empty() && s.len() <= 4096 && s.bytes().all(|b| b.is_ascii_graphic())
}
fn valid_word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-:/".contains(&b))
}
fn valid_url(s: &str) -> bool {
    valid_secret(s)
        && !s.contains(['"', '\'', '\\', '%'])
        && url::Url::parse(s).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid Partiu {0}")]
    Invalid(&'static str),
    #[error(
        "Partiu encryption key differs from initialized state; restore the original vault entry"
    )]
    KeyBinding,
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    System(#[from] SystemError),
    #[error(transparent)]
    Podman(#[from] skillet_podman::PodmanError),
    #[error("invalid Partiu settings document")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
impl Config {
    pub fn validate(self) -> Result<(), Error> {
        let state = Path::new(self.state_path);
        let backup = Path::new(self.backup_path);
        let subvolume = Path::new(self.backup_subvolume);
        if !state.starts_with("/var/lib/data")
            || state == Path::new("/var/lib/data")
            || !backup.starts_with(subvolume)
            || backup == subvolume
            || !subvolume.starts_with("/var/lib/data")
            || subvolume == Path::new("/var/lib/data")
            || state.starts_with(backup)
            || backup.starts_with(state)
            || [self.state_path, self.backup_path, self.backup_subvolume]
                .iter()
                .any(|p| {
                    p.split('/').any(|x| matches!(x, "." | "..")) || p.contains(['\n', '\r', ':'])
                })
        {
            return Err(Error::Invalid("paths"));
        }
        Ok(())
    }
}
fn env_secret(name: &str, env_var_name: &str) -> QuadletSecret {
    QuadletSecret {
        secret_name: name.into(),
        target: SecretTarget::Environment {
            env_var_name: env_var_name.into(),
        },
    }
}

fn bind_key<F: FileMutationResource + FileReadResource + ?Sized>(
    files: &F,
    root: &Path,
    key: &str,
) -> Result<(), Error> {
    let digest = format!("{:x}", Sha256::digest(key.as_bytes()));
    let receipt = root.join(KEY_RECEIPT);
    if let Some(existing) = files.read_regular_file(&receipt)? {
        if existing != digest.as_bytes() {
            return Err(Error::KeyBinding);
        }
    } else {
        if files.read_file(&root.join("data/partiu.db"))?.is_some() {
            return Err(Error::KeyBinding);
        }
        files.create_file_if_absent(
            &receipt,
            digest.as_bytes(),
            Some(0o600),
            &Ownership::named(Some("root"), Some("root")),
        )?;
        if files.read_regular_file(&receipt)?.as_deref() != Some(digest.as_bytes()) {
            return Err(Error::KeyBinding);
        }
    }
    Ok(())
}

fn runtime_options<S: PodmanSecretResource + ?Sized>(
    system: &S,
    config: Config,
    settings: &Settings,
) -> Result<(Vec<QuadletSecret>, Vec<String>), Error> {
    let mut secrets = Vec::new();
    let mut add_secret = |name: &str, env: &str, value: &str| -> Result<(), Error> {
        system.ensure_podman_secret(name, value)?;
        secrets.push(env_secret(name, env));
        Ok(())
    };
    add_secret("partiu_secret_key", "SECRET_KEY", &settings.secret_key)?;
    if let Some(shared_admin) = &settings.shared_admin {
        let value =
            serde_json::to_string(shared_admin).map_err(|_| Error::Invalid("shared admin"))?;
        add_secret("partiu_proxy_admin", "PARTIU_PROXY_ADMIN", &value)?;
    }
    for (name, env, value) in [
        (
            "partiu_carto_api_key",
            "CARTO_API_KEY",
            settings.carto_api_key.as_deref(),
        ),
        (
            "partiu_aviationstack_api_key",
            "AVIATIONSTACK_API_KEY",
            settings.aviationstack_api_key.as_deref(),
        ),
        (
            "partiu_unsplash_access_key",
            "UNSPLASH_ACCESS_KEY",
            settings.unsplash_access_key.as_deref(),
        ),
    ] {
        if let Some(value) = value {
            add_secret(name, env, value)?;
        }
    }
    let mut options = vec![
        "ContainerName=partiu".into(),
        "Environment=SECURE_COOKIES=true".into(),
        "Environment=DEMO_MODE=false".into(),
        "Environment=DISABLE_SCHEDULER=false".into(),
        "Environment=DB_PATH=/app/data/partiu.db".into(),
        "Environment=EMAIL_LOG_LEVEL=DEBUG".into(),
        "Environment=EMAIL_LOG_MAX_BYTES=10485760".into(),
        "Environment=EMAIL_LOG_BACKUP_COUNT=5".into(),
        "Environment=EMAIL_LOG_INCLUDE_SUBJECT=false".into(),
        "Environment=PARSER_SAMPLES_ENABLED=true".into(),
        "Environment=PARSER_SAMPLES_RETENTION_DAYS=90".into(),
        "Environment=PARSER_SAMPLES_MAX_PER_USER=500".into(),
        "Environment=PARSER_SAMPLES_MAX_STORAGE_MB=250".into(),
        format!(
            "Environment=IMAGE_SEARCH_PROVIDER={}",
            if settings.unsplash_access_key.is_some() {
                "unsplash"
            } else {
                "commons"
            }
        ),
        "Environment=UV_CACHE_DIR=/tmp/uv-cache".into(),
        "EnvironmentFile=/run/skillet/partiu/proxy.env".into(),
        "Environment=TZ=Etc/UTC".into(),
        skillet_datadog::process("partiu", "uvicorn backend.main:app"),
    ];
    options.extend(email_ai_options(config, settings.ai_suggestions.as_ref()));
    if let Some(ai) = &settings.ai_suggestions {
        options.push(format!(
            "Environment=AI_SUGGESTIONS_PROVIDER={}",
            ai.provider
        ));
        if let Some(model) = &ai.model {
            options.push(format!("Environment=AI_SUGGESTIONS_MODEL={model}"));
        }
        if let Some(url) = &ai.base_url {
            options.push(format!("Environment=AI_SUGGESTIONS_BASE_URL={url}"));
        }
        if let Some(key) = &ai.api_key {
            add_secret(
                "partiu_ai_suggestions_api_key",
                "AI_SUGGESTIONS_API_KEY",
                key,
            )?;
        }
    }
    if let Some(oidc) = &settings.oidc {
        options.extend([
            "Environment=OIDC_ISSUER=https://accounts.google.com".into(),
            "Environment=OIDC_PROVIDER_NAME=Google".into(),
            "Environment=OIDC_LINK_BY_USERNAME=false".into(),
            "Environment=PASSWORD_LOGIN=enabled".into(),
            format!("Environment=OIDC_CLIENT_ID={}", oidc.client_id),
            format!("Environment=OIDC_REDIRECT_URI={}", oidc.redirect_uri),
        ]);
        add_secret(
            "partiu_oidc_client_secret",
            "OIDC_CLIENT_SECRET",
            &oidc.client_secret,
        )?;
    }
    Ok((secrets, options))
}

fn email_ai_options(config: Config, suggestions: Option<&AiSuggestions>) -> Vec<String> {
    let Some(ai) = suggestions else {
        return vec!["Environment=AI_EMAIL_MODE=disabled".into()];
    };
    let Some(model) = ai.model.as_ref() else {
        return vec!["Environment=AI_EMAIL_MODE=disabled".into()];
    };
    if !config.openai_email_fallback
        || ai.provider != "openai"
        || ai
            .base_url
            .as_deref()
            .is_some_and(|url| !is_native_openai_base_url(url))
    {
        return vec!["Environment=AI_EMAIL_MODE=disabled".into()];
    }
    let mut options = vec![
        "Environment=AI_EMAIL_MODE=review".into(),
        format!("Environment=AI_EMAIL_PROVIDER={}", ai.provider),
        format!("Environment=AI_EMAIL_MODEL={model}"),
        "Environment=AI_EMAIL_USE_SUGGESTIONS_CREDENTIALS=true".into(),
        "Environment=AI_EMAIL_DAILY_LIMIT=20".into(),
        "Environment=AI_EMAIL_MAX_OUTPUT_TOKENS=4096".into(),
        "Environment=AI_EMAIL_TIMEOUT=90".into(),
    ];
    if ai.base_url.is_some() {
        options.push("Environment=AI_EMAIL_BASE_URL=https://api.openai.com/v1".into());
    }
    options
}

pub fn apply<S, F>(
    system: &S,
    files: &F,
    config: Config,
    network: &str,
    settings: &Settings,
) -> Result<(), Error>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + StorageResource + ?Sized,
{
    config.validate()?;
    settings.validate()?;
    let user = system
        .user_by_name(config.owner)?
        .ok_or(Error::Invalid("owner"))?;
    let group = system
        .group_by_name(config.group)?
        .ok_or(Error::Invalid("group"))?;
    if user.uid == 0 || group.gid == 0 || network.is_empty() {
        return Err(Error::Invalid("identity or network"));
    }
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    files.require_btrfs_subvolume(Path::new(config.backup_subvolume))?;
    let root = Path::new(config.state_path);
    files.ensure_directory(
        root,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    bind_key(files, root, &settings.secret_key)?;
    let owner = Ownership::named(Some(config.owner), Some(config.group));
    let state = root.join("data");
    files.ensure_directory(&state, Some(0o700), &owner)?;
    files.ensure_directory(Path::new(config.backup_path), Some(0o700), &owner)?;
    let (secrets, options) = runtime_options(system, config, settings)?;
    let serialized = serde_json::to_vec(settings)?;
    let revision = format!("{:x}", Sha256::digest(&serialized));
    let root_owner = Ownership::named(Some("root"), Some("root"));
    let proxy_unit = include_str!("proxy.service")
        .replace("NETWORK_UNIT", &format!("{network}-network.service"));
    let mut changed = false;
    for (name, contents) in [
        (backup::UNIT, include_bytes!("backup.service").as_slice()),
        (backup::TIMER, include_bytes!("backup.timer").as_slice()),
        (proxy::UNIT, proxy_unit.as_bytes()),
    ] {
        changed |= files.ensure_file(
            &Path::new("/etc/systemd/system").join(name),
            contents,
            Some(0o644),
            &root_owner,
        )?;
    }
    if changed {
        system.daemon_reload()?;
    }
    skillet_podman::container(
        system,
        files,
        PodmanConfig {
            name: "partiu".into(),
            image: IMAGE.into(),
            network_attachments: vec![NetworkAttachment::Bridge(network.into())],
            port_publications: vec![],
            storage_dependency: Some(MountDependency::shared_service_data()),
            process_identity: ProcessIdentity::Numeric {
                uid: user.uid,
                gid: group.gid,
            },
            namespace_mapping: None,
            volumes: vec![Volume {
                host_path: state.to_string_lossy().into_owned(),
                container_path: "/app/data".into(),
                options: Some("Z".into()),
                host_mode: None,
                host_ownership: None,
            }],
            secrets,
            config_revisions: vec![revision.into_bytes()],
            extra_config: BTreeMap::from([
                ("Container".into(), options),
                (
                    "Unit".into(),
                    vec![
                        format!("Requires={}", proxy::UNIT),
                        format!("After={}", proxy::UNIT),
                    ],
                ),
                ("Service".into(), vec!["Restart=always".into()]),
                ("Install".into(), vec!["WantedBy=multi-user.target".into()]),
            ]),
        },
    )?;
    // Drop the detached Podman secret only after the Quadlet no longer binds
    // it; this also makes retries safe after an interrupted removal apply.
    if settings.shared_admin.is_none() {
        system.delete_podman_secret("partiu_proxy_admin")?;
    }
    if settings.unsplash_access_key.is_none() {
        system.delete_podman_secret("partiu_unsplash_access_key")?;
    }
    system.service_enable(backup::TIMER)?;
    system.service_start(backup::TIMER)?;
    Ok(())
}

#[cfg(test)]
mod tests;

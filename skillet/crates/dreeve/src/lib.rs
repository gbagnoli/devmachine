//! Runtime declarations for isolated Dreeve instances.
use skillet_core::files::{FileError, FileResource, OwnerIdentity, Ownership};
use skillet_core::system::{
    AccountLookupResource, PodmanSecretResource, ServiceResource, SystemError,
};
use skillet_podman::{
    MountDependency, NetworkAttachment, PodmanConfig, PodmanError, ProcessIdentity, QuadletSecret,
    SecretTarget, Volume,
};
use std::collections::BTreeMap;
use std::path::Path;
use thiserror::Error;

pub const APP_IMAGE: &str = "ghcr.io/dreeveapp/dreeve@sha256:eaa4b34ba6790f50df068ad8d45fc8035c4511bfdfd3d4d24f22b6c3169d5e51";
pub const GARMIN_IMAGE: &str = "ghcr.io/dreeveapp/dreeve-garmin-connector@sha256:d0da6b23995e48ccf9efaeeb22b6591f4ab7f870e75f756cd26037037dabf9e6";
pub const PORT: u16 = 8080;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot {
    Primary,
    Secondary,
}

impl Slot {
    pub fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }

    pub fn garmin_entry(self) -> &'static str {
        match self {
            Self::Primary => "skillet/dreeve/garmin/primary",
            Self::Secondary => "skillet/dreeve/garmin/secondary",
        }
    }

    pub fn container_name(self) -> String {
        format!("dreeve-{}", self.name())
    }
}

pub struct Instance<'a> {
    pub slot: Slot,
    pub origin: &'a str,
    pub uid: u32,
    pub gid: u32,
    pub admin_username: &'a str,
}

pub struct Credentials<'a> {
    pub app_secret: &'a str,
    pub admin_password_hash: &'a str,
}

pub struct GarminAccount<'a> {
    pub email: &'a str,
    pub password: &'a str,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("missing Garmin credentials at {0}")]
    MissingGarminAccount(&'static str),
    #[error("invalid Dreeve {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Files(#[from] FileError),
    #[error(transparent)]
    System(#[from] SystemError),
    #[error(transparent)]
    Podman(#[from] PodmanError),
}

impl Instance<'_> {
    fn root(&self) -> String {
        format!("/var/lib/data/dreeve/{}", self.slot.name())
    }

    fn validate(&self) -> Result<(), Error> {
        if !url::Url::parse(self.origin).is_ok_and(|url| {
            url.scheme() == "https" && url.origin().ascii_serialization() == self.origin
        }) {
            return Err(Error::Invalid("HTTPS origin"));
        }
        if self.uid == 0 || self.gid == 0 || !valid_env(self.admin_username) {
            return Err(Error::Invalid("instance identity"));
        }
        Ok(())
    }

    fn volume(&self, leaf: &str, target: &str, shared: bool) -> Volume {
        Volume {
            host_path: format!("{}/{leaf}", self.root()),
            container_path: target.into(),
            options: Some(if shared { "z" } else { "Z" }.into()),
            host_mode: Some(0o700),
            host_ownership: Some(Ownership {
                uid: Some(OwnerIdentity::Id(self.uid)),
                gid: Some(OwnerIdentity::Id(self.gid)),
            }),
        }
    }

    fn shared_volumes(&self) -> Vec<Volume> {
        [
            ("build", "/var/www/build"),
            ("database", "/var/www/storage/database"),
            ("files", "/var/www/storage/files"),
            ("watch", "/var/www/watch"),
            ("backups", "/var/www/backups"),
        ]
        .into_iter()
        .map(|(leaf, target)| self.volume(leaf, target, true))
        .collect()
    }

    fn identity_environment(&self) -> Vec<String> {
        vec![
            format!("Environment=PUID={}", self.uid),
            format!("Environment=PGID={}", self.gid),
            "Environment=TZ=UTC".into(),
        ]
    }
}

fn valid_env(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"@._+-:".contains(&byte))
}

fn selected_account<'a>(
    slot: Slot,
    account: Option<&'a GarminAccount<'_>>,
) -> Result<Option<&'a GarminAccount<'a>>, Error> {
    match account {
        None if slot == Slot::Primary => Err(Error::MissingGarminAccount(slot.garmin_entry())),
        Some(account)
            if !valid_env(account.email)
                || !account.email.contains('@')
                || account.password.trim().is_empty() =>
        {
            Err(Error::Invalid("Garmin account credentials"))
        }
        account => Ok(account),
    }
}

fn container(
    name: String,
    image: &str,
    network: &str,
    volumes: Vec<Volume>,
    secrets: Vec<QuadletSecret>,
    environment: Vec<String>,
) -> PodmanConfig {
    PodmanConfig {
        name,
        image: image.into(),
        network_attachments: vec![NetworkAttachment::Bridge(network.into())],
        port_publications: Vec::new(),
        storage_dependency: Some(MountDependency::shared_service_data()),
        process_identity: ProcessIdentity::ImageDefault,
        namespace_mapping: None,
        volumes,
        secrets,
        config_revisions: Vec::new(),
        extra_config: BTreeMap::from([
            ("Container".into(), environment),
            ("Service".into(), vec!["Restart=always".into()]),
            ("Install".into(), vec!["WantedBy=multi-user.target".into()]),
        ]),
    }
}

fn env_secret(name: &str, value_name: &str) -> QuadletSecret {
    QuadletSecret {
        secret_name: name.into(),
        target: SecretTarget::Environment {
            env_var_name: value_name.into(),
        },
    }
}

/// Converge a web/daemon pair on the caller's private Caddy bridge.
pub fn apply<S, F>(
    system: &S,
    files: &F,
    instance: &Instance<'_>,
    network: &str,
    credentials: &Credentials<'_>,
    account: Option<&GarminAccount<'_>>,
) -> Result<(), Error>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileResource + ?Sized,
{
    if selected_account(instance.slot, account)?.is_none() {
        return Ok(());
    }
    instance.validate()?;
    if credentials.app_secret.len() < 32
        || !valid_env(credentials.app_secret)
        || !credentials.admin_password_hash.starts_with("$2")
        || credentials.admin_password_hash.len() != 60
        || !credentials
            .admin_password_hash
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"$/.".contains(&byte))
    {
        return Err(Error::Invalid("application credentials"));
    }
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    let name = instance.slot.container_name();
    let app_secret = format!("{name}-app-secret");
    let admin_hash = format!("{name}-admin-hash");
    system.ensure_podman_secret(&app_secret, credentials.app_secret)?;
    system.ensure_podman_secret(&admin_hash, credentials.admin_password_hash)?;

    let mut environment = instance.identity_environment();
    environment.extend([
        format!("Environment=APP_URL={}", instance.origin),
        format!("Environment=ADMIN_USERNAME={}", instance.admin_username),
        "Environment=IMPORT_MODE=files".into(),
    ]);
    for (unit, command) in [
        (name.clone(), None),
        (
            format!("{name}-daemon"),
            Some("Exec=bin/console app:daemon:run"),
        ),
    ] {
        let mut directives = environment.clone();
        directives.extend(command.map(str::to_string));
        skillet_podman::container(
            system,
            files,
            container(
                unit,
                APP_IMAGE,
                network,
                instance.shared_volumes(),
                vec![
                    env_secret(&app_secret, "APP_SECRET"),
                    env_secret(&admin_hash, "ADMIN_PASSWORD_HASH"),
                ],
                directives,
            ),
        )?;
    }
    Ok(())
}

/// Converge the connector after interactive enrollment has persisted its session.
/// The caller provides an isolated outbound network and verifies enrollment first.
pub fn apply_enrolled_garmin<S, F>(
    system: &S,
    files: &F,
    instance: &Instance<'_>,
    egress_network: &str,
    since: &str,
    account: Option<&GarminAccount<'_>>,
) -> Result<(), Error>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileResource + ?Sized,
{
    let Some(account) = selected_account(instance.slot, account)? else {
        return Ok(());
    };
    instance.validate()?;
    if !valid_env(since) {
        return Err(Error::Invalid("Garmin sync configuration"));
    }
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    let name = format!("{}-garmin", instance.slot.container_name());
    let email = format!("{name}-email");
    system.ensure_podman_secret(&email, account.email)?;
    let mut environment = instance.identity_environment();
    environment.extend([
        "Environment=GARMIN_EMAIL_FILE=/run/secrets/garmin-email".into(),
        format!("Environment=SINCE={since}"),
    ]);
    skillet_podman::container(
        system,
        files,
        container(
            name,
            GARMIN_IMAGE,
            egress_network,
            vec![
                instance.volume("watch", "/watch", true),
                instance.volume("garmin-state", "/state", false),
                instance.volume("garmin-tokens", "/tokens", false),
            ],
            vec![QuadletSecret {
                secret_name: email,
                target: SecretTarget::File {
                    target_path: "garmin-email".into(),
                    mode: Some("0400".into()),
                    uid: Some(instance.uid),
                    gid: Some(instance.gid),
                },
            }],
            environment,
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;

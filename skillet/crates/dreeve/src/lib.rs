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
    pub google_oidc: Option<&'a GoogleOidc>,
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
    Activation(#[from] skillet_core::activation::ActivationError),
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
    mut environment: Vec<String>,
) -> PodmanConfig {
    environment.push(format!("ContainerName={name}"));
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
    apply_web(system, files, instance, network, credentials)
}

fn valid_password_hash(hash: &str) -> bool {
    hash.starts_with("$2")
        && hash.len() == 60
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"$/.".contains(&byte))
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoogleOidc {
    pub client_id: String,
    pub client_secret: String,
    pub allowed_email: String,
}

impl GoogleOidc {
    pub fn validate(&self) -> Result<(), Error> {
        if self.client_id.ends_with(".apps.googleusercontent.com")
            && valid_env(&self.client_id)
            && !self.client_secret.is_empty()
            && self
                .client_secret
                .bytes()
                .all(|byte| byte.is_ascii_graphic())
            && valid_env(&self.allowed_email)
            && self.allowed_email.matches('@').count() == 1
        {
            Ok(())
        } else {
            Err(Error::Invalid("Google OIDC settings"))
        }
    }
}

fn apply_web<S, F>(
    system: &S,
    files: &F,
    instance: &Instance<'_>,
    network: &str,
    credentials: &Credentials<'_>,
) -> Result<(), Error>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileResource + ?Sized,
{
    instance.validate()?;
    if credentials.app_secret.len() < 32
        || !valid_env(credentials.app_secret)
        || (credentials.admin_password_hash.is_empty() && credentials.google_oidc.is_none())
        || (!credentials.admin_password_hash.is_empty()
            && !valid_password_hash(credentials.admin_password_hash))
    {
        return Err(Error::Invalid("application credentials"));
    }
    if let Some(oidc) = credentials.google_oidc {
        oidc.validate()?;
    }
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    let name = instance.slot.container_name();
    let app_secret = format!("{name}-app-secret");
    system.ensure_podman_secret(&app_secret, credentials.app_secret)?;
    let mut secrets = vec![(app_secret, "APP_SECRET")];
    let mut environment = instance.identity_environment();
    environment.extend([
        format!("Environment=APP_URL={}", instance.origin),
        format!("Environment=ADMIN_USERNAME={}", instance.admin_username),
        "Environment=IMPORT_MODE=files".into(),
    ]);
    if credentials.admin_password_hash.is_empty() {
        environment.push("Environment=ADMIN_PASSWORD_HASH=".into());
    } else {
        let admin_hash = format!("{name}-admin-hash");
        system.ensure_podman_secret(&admin_hash, credentials.admin_password_hash)?;
        secrets.push((admin_hash, "ADMIN_PASSWORD_HASH"));
    }
    if let Some(oidc) = credentials.google_oidc {
        let client_secret = format!("{name}-oidc-client");
        system.ensure_podman_secret(&client_secret, &oidc.client_secret)?;
        secrets.push((client_secret, "OIDC_CLIENT_SECRET"));
        environment.extend([
            "Environment=OIDC_ISSUER_URL=https://accounts.google.com".into(),
            format!("Environment=OIDC_CLIENT_ID={}", oidc.client_id),
            format!("Environment=OIDC_ALLOWED_USERS={}", oidc.allowed_email),
        ]);
    }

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
                secrets
                    .iter()
                    .map(|(name, variable)| env_secret(name, variable))
                    .collect(),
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
    apply_garmin(
        system,
        files,
        instance,
        egress_network,
        since,
        account.email,
    )
}

fn apply_garmin<S, F>(
    system: &S,
    files: &F,
    instance: &Instance<'_>,
    egress_network: &str,
    since: &str,
    email_address: &str,
) -> Result<(), Error>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileResource + ?Sized,
{
    if !valid_env(since) || !valid_env(email_address) || !email_address.contains('@') {
        return Err(Error::Invalid("Garmin sync configuration"));
    }
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    let name = format!("{}-garmin", instance.slot.container_name());
    let email = format!("{name}-email");
    system.ensure_podman_secret(&email, email_address)?;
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

pub const CREDENTIAL: &str = "dreeve_application";
pub const APPLY_UNIT: &str = "skillet-dreeve-apply.service";

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationAccount {
    pub admin_username: String,
    pub admin_password_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_oidc: Option<GoogleOidc>,
    pub app_secret: String,
    pub garmin_email: String,
    pub garmin_since: String,
}

/// Encrypted runtime manifest assembled from validated workstation vault entries.
/// Garmin passwords are kept out of this manifest.
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub version: u8,
    pub primary: ApplicationAccount,
    pub secondary: Option<ApplicationAccount>,
}

impl Deployment {
    pub fn parse(payload: &str) -> Result<Self, Error> {
        let deployment: Self =
            serde_json::from_str(payload).map_err(|_| Error::Invalid("deployment credential"))?;
        let has_oidc = deployment
            .accounts()
            .any(|(_, account)| account.google_oidc.is_some());
        if !matches!(deployment.version, 1 | 2) || (deployment.version == 2) != has_oidc {
            return Err(Error::Invalid("deployment credential version"));
        }
        Ok(deployment)
    }

    pub fn accounts(&self) -> impl Iterator<Item = (Slot, &ApplicationAccount)> {
        std::iter::once((Slot::Primary, &self.primary)).chain(
            self.secondary
                .iter()
                .map(|account| (Slot::Secondary, account)),
        )
    }
}

impl ApplicationAccount {
    pub fn apply<S, F>(
        &self,
        system: &S,
        files: &F,
        slot: Slot,
        origin: &str,
        identity: (u32, u32),
        network: &str,
    ) -> Result<(), Error>
    where
        S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
        F: FileResource + ?Sized,
    {
        let instance = Instance {
            slot,
            origin,
            uid: identity.0,
            gid: identity.1,
            admin_username: &self.admin_username,
        };
        apply_web(
            system,
            files,
            &instance,
            network,
            &Credentials {
                app_secret: &self.app_secret,
                admin_password_hash: &self.admin_password_hash,
                google_oidc: self.google_oidc.as_ref(),
            },
        )?;
        let tokens = instance.volume("garmin-tokens", "/tokens", false);
        files.ensure_directory(
            Path::new(&tokens.host_path),
            tokens.host_mode,
            &tokens.host_ownership.unwrap_or_default(),
        )?;
        let receipt = format!("{}/garmin-tokens/skillet-enrolled", instance.root());
        let enrolled = files.read_regular_file(Path::new(&receipt))?;
        let email = enrolled
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .filter(|email| valid_env(email) && email.matches('@').count() == 1);
        if let Some(email) = email {
            if !self.garmin_email.is_empty() && self.garmin_email != email {
                return Err(Error::Invalid(
                    "Garmin enrollment account differs from configured account",
                ));
            }
            let egress = skillet_podman::isolated_network(&format!("{network}-garmin"));
            skillet_podman::ensure_network(system, files, &egress)?;
            apply_garmin(
                system,
                files,
                &instance,
                &egress.unit_name,
                &self.garmin_since,
                email,
            )?;
        } else {
            tracing::warn!("Garmin enrollment missing or invalid for {}. Run garmin-login.sh {} on this host, then reapply to start sync.", slot.name(), slot.name());
        }
        apply_backup(system, files, slot, identity)
    }
}

fn apply_backup<S: ServiceResource + ?Sized, F: FileResource + ?Sized>(
    system: &S,
    files: &F,
    slot: Slot,
    (uid, gid): (u32, u32),
) -> Result<(), Error> {
    let name = slot.container_name();
    let service = format!("{name}-backup.service");
    let timer = format!("{name}-backup.timer");
    let service_contents = format!(
        "[Unit]\nDescription=Back up {name}\nAfter={name}.service\nRequiresMountsFor=/var/lib/data\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/podman exec --user {uid}:{gid} {name} bin/console app:backup:create\n"
    );
    let timer_contents = format!(
        "[Unit]\nDescription=Nightly backup of {name}\n\n[Timer]\nOnCalendar=daily\nPersistent=true\nRandomizedDelaySec=1h\n\n[Install]\nWantedBy=timers.target\n"
    );
    let directory = Path::new("/etc/systemd/system");
    let ownership = Ownership::named(Some("root"), Some("root"));
    for (unit, contents) in [(&service, &service_contents), (&timer, &timer_contents)] {
        files.ensure_file(
            &directory.join(unit),
            contents.as_bytes(),
            Some(0o644),
            &ownership,
        )?;
    }
    skillet_core::activation::activate(
        system,
        files,
        &skillet_core::activation::ActivationRequest {
            state_path: directory.join(format!(".{name}-backup.applied")),
            service: timer.clone(),
            revision: (service_contents + &timer_contents).into_bytes(),
            definition_changed: false,
            reload_daemon: true,
            consumer_kind: skillet_core::activation::ConsumerKind::Persistent,
        },
    )?;
    system.service_enable(&timer)?;
    Ok(())
}

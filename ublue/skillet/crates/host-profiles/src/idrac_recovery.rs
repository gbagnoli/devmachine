//! Install recovery-console infrastructure for callers that opt in.
use crate::ApplyError;
use skillet_core::{
    activation::{activate, ActivationRequest, ConsumerKind},
    files::{FileMutationResource, FileReadResource, Ownership},
    system::{AccountLookupResource, AccountResource, ServiceResource, SystemError},
};
use std::path::Path;

const ACCOUNT: &str = "idrac-recovery";
const SERVICE: &str = "skillet-idrac-recovery.service";
const POLICY: &[u8] = include_bytes!("idrac_recovery/skillet-idrac-recovery.cil");
const UNIT: &str = include_str!("idrac_recovery/skillet-idrac-recovery.service");
const QUADLET: &[u8] = include_bytes!("idrac_recovery/idrac-recovery.container");

pub const APPLY_UNIT: &str = "skillet-idrac-recovery-apply.service";
pub const CONFIG_CREDENTIAL: &str = "idrac_recovery_input";
pub const SCALEWAY_CREDENTIAL: &str = "idrac_scaleway_key";
pub const CONFIG_FIELDS: [&str; 8] = [
    "RECOVERY_ORIGIN",
    "CONSOLE_ORIGIN",
    "ACCESS_ISSUER",
    "ACCESS_AUDIENCE",
    "ACCESS_EMAIL",
    "SCALEWAY_ZONE",
    "SCALEWAY_SERVER_ID",
    "BMC_IPV4",
];

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub version: u8,
    pub settings: std::collections::BTreeMap<String, String>,
    pub tunnel_token: String,
}

impl Input {
    pub fn configuration(&self) -> Result<String, ApplyError> {
        use std::fmt::Write as _;
        if self.version != 1 || self.settings.len() != CONFIG_FIELDS.len() {
            return Err(ApplyError::FixtureInput(
                "invalid iDRAC configuration version or fields".into(),
            ));
        }
        let mut env = String::new();
        for field in CONFIG_FIELDS {
            let value = self
                .settings
                .get(field)
                .filter(|value| {
                    !value.is_empty()
                        && value.len() <= 2048
                        && value
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b":/@._+-".contains(&byte))
                })
                .ok_or_else(|| ApplyError::FixtureInput(format!("invalid iDRAC field {field}")))?;
            let _ = writeln!(env, "{field}={value}");
        }
        if !matches!(
            self.settings["SCALEWAY_ZONE"].as_str(),
            "fr-par-1" | "fr-par-2" | "nl-ams-1"
        ) || !self.settings["SCALEWAY_SERVER_ID"]
            .parse::<u64>()
            .is_ok_and(|id| id > 0)
            || !skillet_network::valid_ipv4(&self.settings["BMC_IPV4"])
        {
            return Err(ApplyError::FixtureInput(
                "invalid iDRAC Scaleway zone, server ID or endpoint".into(),
            ));
        }
        Ok(env)
    }
}

fn stage_unit<S: ServiceResource + ?Sized, F: FileMutationResource + ?Sized>(
    system: &S,
    files: &F,
) -> Result<(), ApplyError> {
    let root = Ownership::named(Some("root"), Some("root"));
    let path = Path::new("/etc/systemd/system").join(APPLY_UNIT);
    if files.ensure_file(
        &path,
        include_bytes!("idrac_recovery/skillet-idrac-recovery-apply.service"),
        Some(0o644),
        &root,
    )? {
        system.daemon_reload()?;
    }
    Ok(())
}

pub(super) fn dashboard_link(
    files: &dyn FileReadResource,
) -> Result<Option<skillet_homer::Link>, ApplyError> {
    let Some(settings) =
        files.read_regular_file(Path::new("/etc/skillet/idrac-recovery/web.env"))?
    else {
        return Ok(None);
    };
    let settings = std::str::from_utf8(&settings)
        .map_err(|_| ApplyError::FixtureInput("invalid iDRAC recovery settings encoding".into()))?;
    let hostname = settings
        .lines()
        .find_map(|line| line.strip_prefix("RECOVERY_ORIGIN=https://"))
        .filter(|hostname| !hostname.is_empty())
        .ok_or_else(|| ApplyError::FixtureInput("missing iDRAC recovery HTTPS origin".into()))?;
    Ok(Some(skillet_homer::Link {
        group: skillet_homer::HOME_INFRA,
        name: "Donbot Recovery".into(),
        hostname: hostname.into(),
        path: None,
        endpoint: None,
        service_type: None,
        icon: Some("fas fa-tools"),
        logo: None,
        api_version: None,
        api_key: None,
    }))
}

pub(super) fn apply(
    system: &dyn skillet_core::system::SystemResource,
    files: &dyn skillet_core::files::FileResource,
    credentials: &skillet_core::credentials::CredentialInputs,
) -> Result<(), ApplyError> {
    use sha2::{Digest, Sha256};
    let input: Input = serde_json::from_str(credentials.require(CONFIG_CREDENTIAL)?)
        .map_err(|_| ApplyError::FixtureInput("invalid iDRAC configuration credential".into()))?;
    let env = input.configuration()?;
    if input.tunnel_token.trim().is_empty()
        || credentials.require(SCALEWAY_CREDENTIAL)?.trim().is_empty()
    {
        return Err(ApplyError::FixtureInput(
            "missing iDRAC provider credential".into(),
        ));
    }
    let root = Ownership::named(Some("root"), Some("root"));
    let group = Ownership::named(Some("root"), Some(ACCOUNT));
    let uid = system
        .user_by_name(ACCOUNT)?
        .filter(|identity| identity.uid != 0)
        .ok_or_else(|| {
            SystemError::Command(
                "missing iDRAC recovery account; apply the full phase first".into(),
            )
        })?
        .uid;
    let dropins = Path::new("/etc/systemd/system/skillet-idrac-recovery.service.d");
    files.ensure_directory(dropins, Some(0o755), &root)?;
    let config =
        include_str!("idrac_recovery/credential.conf").replace("@ACCOUNT_UID@", &uid.to_string());
    let credential_changed = files.ensure_file(
        &dropins.join("credential.conf"),
        config.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let env_changed = files.ensure_file(
        Path::new("/etc/skillet/idrac-recovery/web.env"),
        env.as_bytes(),
        Some(0o640),
        &group,
    )?;
    let revision = Sha256::digest(
        [
            config.as_bytes(),
            env.as_bytes(),
            credentials.require(SCALEWAY_CREDENTIAL)?.as_bytes(),
        ]
        .concat(),
    );
    activate(
        system,
        files,
        &ActivationRequest {
            service: SERVICE.into(),
            state_path: "/var/lib/skillet/idrac-recovery/vault.applied".into(),
            revision: revision.to_vec(),
            definition_changed: credential_changed || env_changed,
            reload_daemon: true,
            consumer_kind: ConsumerKind::Persistent,
        },
    )?;
    system.service_enable(SERVICE)?;

    let secret_changed =
        system.ensure_podman_secret("idrac-recovery-tunnel", &input.tunnel_token)?;
    let quadlet = include_bytes!("idrac_recovery/skillet-idrac-cloudflared.container");
    let quadlets = Path::new("/etc/containers/systemd");
    files.ensure_directory(quadlets, Some(0o755), &root)?;
    let quadlet_changed = files.ensure_file(
        &quadlets.join("skillet-idrac-cloudflared.container"),
        quadlet,
        Some(0o644),
        &root,
    )?;
    // The durable Quadlet Install section provides boot activation.
    activate(
        system,
        files,
        &ActivationRequest {
            service: "skillet-idrac-cloudflared.service".into(),
            state_path: "/var/lib/skillet/idrac-recovery/tunnel.applied".into(),
            revision: [
                quadlet.as_slice(),
                Sha256::digest(input.tunnel_token.as_bytes()).as_slice(),
            ]
            .concat(),
            definition_changed: quadlet_changed || secret_changed,
            reload_daemon: true,
            consumer_kind: ConsumerKind::Persistent,
        },
    )?;
    Ok(())
}

pub fn install<S, F>(system: &S, files: &F) -> Result<(), ApplyError>
where
    S: AccountLookupResource + AccountResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    system.ensure_group(ACCOUNT, None)?;
    let gid = system
        .group_by_name(ACCOUNT)?
        .ok_or_else(|| SystemError::Command("missing recovery account group".into()))?
        .gid;
    system.ensure_user(ACCOUNT, None, Some(gid))?;
    stage_unit(system, files)?;
    let account = Ownership::named(Some(ACCOUNT), Some(ACCOUNT));
    let root = Ownership::named(Some("root"), Some("root"));
    let uid = system
        .user_by_name(ACCOUNT)?
        .filter(|identity| identity.uid != 0)
        .ok_or_else(|| SystemError::Command("missing unprivileged recovery account".into()))?
        .uid;
    // The global storage configuration points at the rootful store. All Podman
    // clients for this account, including its user API service, need the same
    // private storage configuration.
    let account_config = Path::new("/home/idrac-recovery/.config");
    let storage_directory = account_config.join("containers");
    files.ensure_directory(account_config, Some(0o700), &account)?;
    files.ensure_directory(&storage_directory, Some(0o700), &account)?;
    files.ensure_file(
        &storage_directory.join("storage.conf"),
        format!(
            "[storage]\ndriver = \"overlay\"\nrunroot = \"/run/user/{uid}/containers\"\ngraphroot = \"/home/idrac-recovery/.local/share/containers/storage\"\n"
        )
        .as_bytes(),
        Some(0o600),
        &account,
    )?;
    let quadlet_directory = Path::new("/etc/containers/systemd/users").join(uid.to_string());
    files.ensure_directory(&quadlet_directory, Some(0o755), &root)?;
    let persistent = Path::new("/var/lib/idrac-recovery");
    files.ensure_directory(persistent, Some(0o755), &root)?;
    files.ensure_directory(&persistent.join("controller"), Some(0o700), &account)?;
    let settings = Path::new("/etc/skillet/idrac-recovery");
    let state = Path::new("/var/lib/skillet/idrac-recovery");
    files.ensure_directory(settings, Some(0o755), &root)?;
    files.ensure_directory(state, Some(0o700), &root)?;
    let policy = files.ensure_file(
        &settings.join("skillet-idrac-recovery.cil"),
        POLICY,
        Some(0o644),
        &root,
    )?;
    let unit_content = UNIT.replace("@ACCOUNT_UID@", &uid.to_string());
    let unit = files.ensure_file(
        &Path::new("/etc/systemd/system").join(SERVICE),
        unit_content.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let quadlet = files.ensure_file(
        &quadlet_directory.join("idrac-recovery.container"),
        QUADLET,
        Some(0o644),
        &root,
    )?;
    if files
        .read_regular_file(&settings.join("web.env"))?
        .is_some()
        && files
            .read_regular_file(Path::new(
                "/etc/systemd/system/skillet-idrac-recovery.service.d/credential.conf",
            ))?
            .is_none()
    {
        activate(
            system,
            files,
            &ActivationRequest {
                service: SERVICE.into(),
                state_path: state.join("applied"),
                revision: [POLICY, unit_content.as_bytes(), QUADLET].concat(),
                definition_changed: policy || unit || quadlet,
                reload_daemon: true,
                consumer_kind: ConsumerKind::Persistent,
            },
        )?;
        system.service_enable(SERVICE)?;
    } else {
        // Make the staged unit visible for operator inspection.
        if unit {
            system.daemon_reload()?;
        }
    }
    Ok(())
}

use askama::Template;
use sha2::{Digest, Sha256};
use skillet_core::activation::{self, ActivationOutcome, ActivationRequest, ConsumerKind};
use skillet_core::files::{FileError, FileMutationResource, FileReadResource, Ownership};
use skillet_core::system::{
    AccountLookupResource, PodmanSecretResource, ServiceResource, SystemError,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::{
    net::IpAddr,
    path::{Path, PathBuf},
    str::FromStr,
};
use thiserror::Error;
use tracing::info;

#[derive(Error, Debug)]
pub enum PodmanError {
    #[error("System error: {0}")]
    System(#[from] SystemError),
    #[error("File error: {0}")]
    File(#[from] FileError),
    #[error("Activation error: {0}")]
    Activation(#[from] skillet_core::activation::ActivationError),
    #[error("User mapping error: {0}")]
    UserMapping(String),
    #[error("Invalid Podman network unit name: {0}")]
    InvalidNetworkName(String),
    #[error("Podman directive {0} conflicts with the typed container identity")]
    ConflictingIdentityDirective(&'static str),
    #[error("invalid or conflicting typed Podman container directive: {0}")]
    ConflictingContainerDirective(&'static str),
    #[error("invalid Podman port publication")]
    InvalidPortPublication,
    #[error("invalid Podman storage dependency: {0}")]
    InvalidStorageDependency(&'static str),
    #[error("Network configuration changed for {0}; stop its consumers, remove the Podman network and its applied marker, then apply again")]
    NetworkConfigChanged(String),
    #[error("No valid {kind} subordinate-ID range for account {account}")]
    MissingSubordinateRange { kind: &'static str, account: String },
    #[error("Invalid subordinate-ID range in {path} for account {account}")]
    InvalidSubordinateRange { path: &'static str, account: String },
    #[error(
        "Subordinate-ID range for account {account} is too small for container ID {container_id}"
    )]
    SubordinateRangeTooSmall { account: String, container_id: u32 },
}

#[derive(Template)]
#[template(path = "quadlet.container.j2", escape = "none")]
struct QuadletTemplate {
    sections: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProcessIdentity {
    ImageDefault,
    Numeric { uid: u32, gid: u32 },
    Named { user: String, group: Option<String> },
}

/// Explicitly map one existing host account to the configured numeric
/// container identity through the user's subordinate-ID ranges.
pub struct UserNamespaceMapping {
    pub host_user: HostUser,
}

pub enum HostUser {
    Name(String),
    Uid(u32),
}

pub struct Volume {
    pub host_path: String,
    pub container_path: String,
    pub options: Option<String>,
    pub host_mode: Option<u32>,
    /// Metadata applied only to the bind-mount root. Descendant data is never
    /// recursively changed by generic volume convergence.
    pub host_ownership: Option<Ownership>,
}

pub enum SecretTarget {
    File {
        target_path: String,
        mode: Option<String>,
        uid: Option<u32>,
        gid: Option<u32>,
    },
    Environment {
        env_var_name: String,
    },
}

pub struct QuadletSecret {
    pub secret_name: String,
    pub target: SecretTarget,
}

impl QuadletSecret {
    pub fn to_directive(&self) -> String {
        match &self.target {
            SecretTarget::File {
                target_path,
                mode,
                uid,
                gid,
            } => {
                let mut s = format!("Secret={},target={}", self.secret_name, target_path);
                if let Some(m) = mode {
                    let _ = write!(s, ",mode={m}");
                }
                if let Some(u) = uid {
                    let _ = write!(s, ",uid={u}");
                }
                if let Some(g) = gid {
                    let _ = write!(s, ",gid={g}");
                }
                s
            }
            SecretTarget::Environment { env_var_name } => {
                format!(
                    "Secret={},type=env,target={}",
                    self.secret_name, env_var_name
                )
            }
        }
    }
}

pub struct PodmanConfig {
    pub name: String,
    pub image: String,
    pub network_attachments: Vec<NetworkAttachment>,
    pub port_publications: Vec<PortPublication>,
    pub storage_dependency: Option<MountDependency>,
    pub process_identity: ProcessIdentity,
    pub namespace_mapping: Option<UserNamespaceMapping>,
    pub volumes: Vec<Volume>,
    pub secrets: Vec<QuadletSecret>,
    /// Content consumed at container startup outside the Quadlet definition.
    pub config_revisions: Vec<Vec<u8>>,
    pub extra_config: BTreeMap<String, Vec<String>>,
}

/// A Quadlet-managed Podman network shared by containers needing
/// container-to-container traffic or DNS service discovery.
pub struct PodmanNetwork {
    /// The `.network` Quadlet unit name, without its extension.
    pub unit_name: String,
    /// Options written to the unit's `[Network]` section.
    pub options: Vec<String>,
}

/// A DNS-enabled isolated application bridge, independent of ingress policy.
pub fn isolated_network(name: &str) -> PodmanNetwork {
    PodmanNetwork {
        unit_name: name.into(),
        options: vec![
            "Driver=bridge".into(),
            "Internal=false".into(),
            "DisableDNS=false".into(),
            "IPv6=true".into(),
            "Options=isolate=strict".into(),
            format!("NetworkName={name}"),
        ],
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetworkAttachment {
    Host,
    Bridge(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortProtocol {
    Tcp,
    Udp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortPublication {
    /// Matching IPv4/IPv6 unspecified bindings are rendered as one dual-stack publication.
    pub host_address: IpAddr,
    pub host_port: u16,
    pub container_port: u16,
    pub protocol: PortProtocol,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MountDependency {
    pub mount_path: PathBuf,
    pub mount_unit: String,
    pub prepare_unit: Option<String>,
}

impl MountDependency {
    pub fn shared_service_data() -> Self {
        Self {
            mount_path: PathBuf::from("/var/lib/data"),
            mount_unit: "var-lib-data.mount".to_string(),
            prepare_unit: Some("skillet-data-prepare.service".to_string()),
        }
    }

    fn validate(&self) -> Result<(), PodmanError> {
        if !self.mount_path.is_absolute()
            || self.mount_path == Path::new("/")
            || self
                .mount_path
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err(PodmanError::InvalidStorageDependency("mount path"));
        }
        validate_unit_name(&self.mount_unit, "mount unit")?;
        if let Some(unit) = &self.prepare_unit {
            validate_unit_name(unit, "prepare unit")?;
        }
        Ok(())
    }

    fn unit_directives(&self) -> Vec<String> {
        let mut directives = Vec::new();
        if let Some(prepare) = &self.prepare_unit {
            directives.push(format!("Requires={prepare}"));
            directives.push(format!("After={prepare}"));
        }
        directives.push(format!("BindsTo={}", self.mount_unit));
        directives.push(format!("After={}", self.mount_unit));
        directives.push(format!(
            "AssertPathIsMountPoint={}",
            self.mount_path.display()
        ));
        directives
    }
}

impl PortPublication {
    fn to_directive(&self) -> Result<String, PodmanError> {
        if self.host_port == 0 || self.container_port == 0 {
            return Err(PodmanError::InvalidPortPublication);
        }
        let address = match self.host_address {
            IpAddr::V4(address) => address.to_string(),
            IpAddr::V6(address) => format!("[{address}]"),
        };
        let protocol = match self.protocol {
            PortProtocol::Tcp => "tcp",
            PortProtocol::Udp => "udp",
        };
        Ok(format!(
            "PublishPort={address}:{}:{}/{}",
            self.host_port, self.container_port, protocol
        ))
    }
}

// Netavark versions can overlap family-specific wildcard mappings. Use the
// native dual-stack form when the caller requests both families, without
// broadening a single-family or explicitly addressed publication.
fn port_publication_directives(
    publications: &[PortPublication],
) -> Result<Vec<String>, PodmanError> {
    let mut directives = Vec::new();
    for publication in publications {
        let mut directive = publication.to_directive()?;
        let paired = publication.host_address.is_unspecified()
            && publications.iter().any(|other| {
                other.host_address.is_unspecified()
                    && other.host_address.is_ipv4() != publication.host_address.is_ipv4()
                    && other.host_port == publication.host_port
                    && other.container_port == publication.container_port
                    && other.protocol == publication.protocol
            });
        if paired {
            let (_, ports) = directive
                .rsplit_once(':')
                .ok_or(PodmanError::InvalidPortPublication)?;
            directive = format!("PublishPort={}:{ports}", publication.host_port);
        }
        if !directives.contains(&directive) {
            directives.push(directive);
        }
    }
    Ok(directives)
}

/// Configure Aardvark's host-wide listener before applying services that
/// publish DNS on the host. This policy belongs to host composition, not to
/// each container that happens to use a bridge network.
pub fn ensure_dns_listener_port<F: FileMutationResource + ?Sized>(
    files: &F,
    port: u16,
) -> Result<bool, PodmanError> {
    let config_dir = Path::new("/etc/containers/containers.conf.d");
    files.ensure_directory(
        config_dir,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    Ok(files.ensure_file(
        &config_dir.join("90-skillet-aardvark.conf"),
        format!("[network]\ndns_bind_port={port}\n").as_bytes(),
        Some(0o644),
        &Ownership::named(Some("root"), Some("root")),
    )?)
}

pub fn ensure_network<S, F>(
    system: &S,
    files: &F,
    network: &PodmanNetwork,
) -> Result<(), PodmanError>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let content = render_network(network)?;
    let marker_path =
        Path::new("/var/lib/skillet/networks").join(format!("{}.applied", network.unit_name));
    if let Some(applied) = files.read_file(&marker_path)? {
        if applied != content.as_bytes() {
            return Err(PodmanError::NetworkConfigChanged(network.unit_name.clone()));
        }
    }
    let quadlet_dir = Path::new("/etc/containers/systemd");
    files.ensure_directory(
        quadlet_dir,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    if files.ensure_file(
        &quadlet_dir.join(format!("{}.network", network.unit_name)),
        content.as_bytes(),
        Some(0o644),
        &Ownership::named(Some("root"), Some("root")),
    )? {
        system.daemon_reload()?;
    }
    let state_dir = Path::new("/var/lib/skillet/networks");
    files.ensure_directory(
        state_dir,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    files.ensure_file(
        &marker_path,
        content.as_bytes(),
        Some(0o644),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    Ok(())
}

#[allow(clippy::similar_names)]
pub fn container<S, F>(
    system: &S,
    files: &F,
    config: PodmanConfig,
) -> Result<ActivationOutcome, PodmanError>
where
    S: AccountLookupResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    validate_process_identity(&config)?;
    validate_container_settings(&config)?;
    let name = &config.name;
    info!("Ensuring podman container: {name}");

    let mut extra_config = config.extra_config;
    let config_revisions = config.config_revisions;
    for network in &config.network_attachments {
        let directive = match network {
            NetworkAttachment::Host => "Network=host".to_string(),
            NetworkAttachment::Bridge(name) => {
                validate_network_attachment_name(name)?;
                format!("Network={name}.network")
            }
        };
        extra_config
            .entry("Container".to_string())
            .or_default()
            .push(directive);
    }
    for directive in port_publication_directives(&config.port_publications)? {
        extra_config
            .entry("Container".to_string())
            .or_default()
            .push(directive);
    }
    if let Some(dependency) = &config.storage_dependency {
        extra_config
            .entry("Unit".to_string())
            .or_default()
            .extend(dependency.unit_directives());
    }

    add_process_identity(
        system,
        files,
        &config.process_identity,
        config.namespace_mapping.as_ref(),
        &mut extra_config,
    )?;

    // 3. Ensure volumes and secrets
    let container_section = extra_config.entry("Container".to_string()).or_default();
    container_section.push(format!("Image={}", config.image));

    for vol in config.volumes {
        // Ownership is part of this typed volume declaration and affects only
        // the root directory. `None` preserves application-managed metadata.
        let ownership = vol.host_ownership.unwrap_or_default();
        files.ensure_directory(Path::new(&vol.host_path), vol.host_mode, &ownership)?;

        let mut vol_line = format!("Volume={}:{}", vol.host_path, vol.container_path);
        if let Some(opt) = vol.options {
            let _ = write!(vol_line, ":{opt}");
        }
        container_section.push(vol_line);
    }

    let secret_ids = config
        .secrets
        .iter()
        .map(|secret| system.podman_secret_id(&secret.secret_name))
        .collect::<Result<Vec<_>, _>>()?;
    for secret in config.secrets {
        container_section.push(secret.to_directive());
    }

    let one_shot = extra_config
        .get("Service")
        .is_some_and(|lines| lines.iter().any(|line| line == "Type=oneshot"));
    if !one_shot && !extra_config.contains_key("Install") {
        extra_config.insert(
            "Install".to_string(),
            vec!["WantedBy=multi-user.target".to_string()],
        );
    }

    // Sort lines in each section for deterministic output
    for lines in extra_config.values_mut() {
        lines.sort();
    }

    // 4. Render and ensure Quadlet file
    let changed = render_and_ensure_quadlet(
        system,
        files,
        name,
        extra_config,
        &secret_ids,
        &config_revisions,
    )?;

    Ok(changed)
}

fn validate_network_attachment_name(name: &str) -> Result<(), PodmanError> {
    let valid = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character));
    if valid {
        Ok(())
    } else {
        Err(PodmanError::ConflictingContainerDirective("Network"))
    }
}

fn validate_container_settings(config: &PodmanConfig) -> Result<(), PodmanError> {
    let mut network_names = std::collections::BTreeSet::new();
    let mut has_host_network = false;
    for attachment in &config.network_attachments {
        match attachment {
            NetworkAttachment::Host => {
                has_host_network = true;
            }
            NetworkAttachment::Bridge(name) => {
                validate_network_attachment_name(name)?;
                if !network_names.insert(name) {
                    return Err(PodmanError::ConflictingContainerDirective("Network"));
                }
            }
        }
    }
    if has_host_network && (!network_names.is_empty() || config.network_attachments.len() > 1) {
        return Err(PodmanError::ConflictingContainerDirective("Network"));
    }
    let mut publications = std::collections::BTreeSet::new();
    for publication in &config.port_publications {
        if publication.host_port == 0 || publication.container_port == 0 {
            return Err(PodmanError::InvalidPortPublication);
        }
        let key = (
            publication.host_address,
            publication.host_port,
            publication.container_port,
            match publication.protocol {
                PortProtocol::Tcp => 0,
                PortProtocol::Udp => 1,
            },
        );
        if !publications.insert(key) {
            return Err(PodmanError::ConflictingContainerDirective("PublishPort"));
        }
    }
    for line in config.extra_config.get("Container").into_iter().flatten() {
        if line.starts_with("Network=") {
            return Err(PodmanError::ConflictingContainerDirective("Network"));
        }
        if line.starts_with("PublishPort=") {
            return Err(PodmanError::ConflictingContainerDirective("PublishPort"));
        }
    }
    if let Some(dependency) = &config.storage_dependency {
        dependency.validate()?;
    }
    Ok(())
}

fn validate_unit_name(value: &str, context: &'static str) -> Result<(), PodmanError> {
    let valid = !value.is_empty()
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-@".contains(character));
    if valid {
        Ok(())
    } else {
        Err(PodmanError::InvalidStorageDependency(context))
    }
}

fn render_network(network: &PodmanNetwork) -> Result<String, PodmanError> {
    let valid_name = !network.unit_name.is_empty()
        && network
            .unit_name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
        && network
            .unit_name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character));
    if !valid_name {
        return Err(PodmanError::InvalidNetworkName(network.unit_name.clone()));
    }

    let mut options = network.options.clone();
    options.sort();
    let mut content = String::from("[Network]\n");
    for option in options {
        content.push_str(&option);
        content.push('\n');
    }
    Ok(content)
}

fn resolve_host_user<S: AccountLookupResource + ?Sized>(
    system: &S,
    mapping: &UserNamespaceMapping,
) -> Result<(u32, u32, String), PodmanError> {
    let (username, uid, gid) = match &mapping.host_user {
        HostUser::Name(n) => {
            let u = system
                .user_by_name(n)?
                .ok_or_else(|| PodmanError::UserMapping(format!("User {n} not found on host")))?;
            (n.clone(), u.uid, u.primary_gid)
        }
        HostUser::Uid(u) => {
            let u_info = system
                .user_by_uid(*u)?
                .ok_or_else(|| PodmanError::UserMapping(format!("UID {u} not found on host")))?;
            (u_info.name, *u, u_info.primary_gid)
        }
    };
    Ok((uid, gid, username))
}

fn validate_identity_component(value: &str) -> Result<(), PodmanError> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(PodmanError::UserMapping(
            "invalid named container identity component".to_string(),
        ));
    }
    Ok(())
}

#[allow(clippy::similar_names)]
fn add_process_identity<S, F>(
    system: &S,
    files: &F,
    identity: &ProcessIdentity,
    mapping: Option<&UserNamespaceMapping>,
    extra_config: &mut BTreeMap<String, Vec<String>>,
) -> Result<(), PodmanError>
where
    S: AccountLookupResource + ?Sized,
    F: FileReadResource + ?Sized,
{
    let container = extra_config.entry("Container".to_string()).or_default();
    match identity {
        ProcessIdentity::Numeric { uid, gid } if mapping.is_none() => {
            container.push(format!("User={uid}:{gid}"));
        }
        ProcessIdentity::ImageDefault | ProcessIdentity::Numeric { .. } => {}
        ProcessIdentity::Named { user, group } => {
            if let Some(group) = group {
                container.push(format!("User={user}:{group}"));
            } else {
                container.push(format!("User={user}"));
            }
        }
    }
    let Some(mapping) = mapping else {
        return Ok(());
    };
    let ProcessIdentity::Numeric { uid, gid } = identity else {
        return Err(PodmanError::UserMapping(
            "namespace mapping requires an explicit numeric container identity".to_string(),
        ));
    };
    let (host_uid, host_gid, username) = resolve_host_user(system, mapping)?;
    let sub_uid = discover_subid_range(files, "/etc/subuid", &username, "UID")?;
    let sub_gid = discover_subid_range(files, "/etc/subgid", &username, "GID")?;
    calculate_user_mappings(
        UserMappingInputs {
            uid_container: *uid,
            gid_container: *gid,
            uid_host: host_uid,
            gid_host: host_gid,
            username: &username,
            sub_uid,
            sub_gid,
        },
        extra_config,
    )
}

/// The same identity directives used by Quadlet, for focused one-shot consumers.
pub fn process_identity_directives<
    S: AccountLookupResource + ?Sized,
    F: FileReadResource + ?Sized,
>(
    system: &S,
    files: &F,
    identity: &ProcessIdentity,
    mapping: Option<&UserNamespaceMapping>,
) -> Result<Vec<String>, PodmanError> {
    let mut directives = BTreeMap::new();
    add_process_identity(system, files, identity, mapping, &mut directives)?;
    Ok(directives.remove("Container").unwrap_or_default())
}

fn validate_process_identity(config: &PodmanConfig) -> Result<(), PodmanError> {
    for line in config.extra_config.get("Container").into_iter().flatten() {
        for (key, prefix) in [
            ("User", "User="),
            ("UIDMap", "UIDMap="),
            ("GIDMap", "GIDMap="),
        ] {
            if line.starts_with(prefix) {
                return Err(PodmanError::ConflictingIdentityDirective(key));
            }
        }
    }
    match &config.process_identity {
        ProcessIdentity::ImageDefault => {
            if config.namespace_mapping.is_some() {
                return Err(PodmanError::UserMapping(
                    "namespace mapping requires an explicit numeric container identity".to_string(),
                ));
            }
        }
        ProcessIdentity::Numeric { .. } => {}
        ProcessIdentity::Named { user, group } => {
            validate_identity_component(user)?;
            if let Some(group) = group {
                validate_identity_component(group)?;
            }
            if config.namespace_mapping.is_some() {
                return Err(PodmanError::UserMapping(
                    "namespace mapping requires an explicit numeric container identity".to_string(),
                ));
            }
        }
    }
    Ok(())
}

// uid/gid subid ranges are intentionally parallel; the one-letter
// difference is the whole point
#[allow(clippy::similar_names)]
fn calculate_user_mappings(
    inputs: UserMappingInputs<'_>,
    extra_config: &mut BTreeMap<String, Vec<String>>,
) -> Result<(), PodmanError> {
    let UserMappingInputs {
        uid_container,
        gid_container,
        uid_host,
        gid_host,
        username,
        sub_uid,
        sub_gid,
    } = inputs;
    validate_subordinate_range(sub_uid, username, uid_container)?;
    validate_subordinate_range(sub_gid, username, gid_container)?;

    let container_section = extra_config.entry("Container".to_string()).or_default();
    container_section.push(format!("User={uid_container}:{gid_container}"));

    // UIDMap
    if uid_container > 0 {
        container_section.push(format!("UIDMap=0:{}:{uid_container}", sub_uid.start));
    }
    container_section.push(format!("UIDMap={uid_container}:{uid_host}:1"));
    let rem_u = sub_uid.size - uid_container - 1;
    if rem_u > 0 {
        container_section.push(format!(
            "UIDMap={}:{}:{rem_u}",
            uid_container + 1,
            sub_uid.start + uid_container + 1
        ));
    }

    // GIDMap
    if gid_container > 0 {
        container_section.push(format!("GIDMap=0:{}:{gid_container}", sub_gid.start));
    }
    container_section.push(format!("GIDMap={gid_container}:{gid_host}:1"));
    let rem_g = sub_gid.size - gid_container - 1;
    if rem_g > 0 {
        container_section.push(format!(
            "GIDMap={}:{}:{rem_g}",
            gid_container + 1,
            sub_gid.start + gid_container + 1
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
#[allow(clippy::struct_field_names)]
struct UserMappingInputs<'a> {
    uid_container: u32,
    gid_container: u32,
    uid_host: u32,
    gid_host: u32,
    username: &'a str,
    sub_uid: SubordinateRange,
    sub_gid: SubordinateRange,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SubordinateRange {
    start: u32,
    size: u32,
}

fn discover_subid_range<F: FileReadResource + ?Sized>(
    files: &F,
    path: &'static str,
    username: &str,
    kind: &'static str,
) -> Result<SubordinateRange, PodmanError> {
    let contents =
        files
            .read_file(Path::new(path))?
            .ok_or_else(|| PodmanError::MissingSubordinateRange {
                kind,
                account: username.to_string(),
            })?;
    let contents =
        std::str::from_utf8(&contents).map_err(|_| PodmanError::InvalidSubordinateRange {
            path,
            account: username.to_string(),
        })?;
    let mut matching = contents
        .lines()
        .filter(|line| line.split(':').next() == Some(username));
    let line = matching
        .next()
        .ok_or_else(|| PodmanError::MissingSubordinateRange {
            kind,
            account: username.to_string(),
        })?;
    if matching.next().is_some() {
        return Err(PodmanError::InvalidSubordinateRange {
            path,
            account: username.to_string(),
        });
    }
    let mut fields = line.split(':');
    let _name = fields.next();
    let start = fields.next().and_then(|value| u32::from_str(value).ok());
    let size = fields.next().and_then(|value| u32::from_str(value).ok());
    match (start, size, fields.next()) {
        (Some(start), Some(size), None) if size > 0 && start.checked_add(size).is_some() => {
            Ok(SubordinateRange { start, size })
        }
        _ => Err(PodmanError::InvalidSubordinateRange {
            path,
            account: username.to_string(),
        }),
    }
}

fn validate_subordinate_range(
    range: SubordinateRange,
    account: &str,
    container_id: u32,
) -> Result<(), PodmanError> {
    if range.size <= container_id {
        return Err(PodmanError::SubordinateRangeTooSmall {
            account: account.to_string(),
            container_id,
        });
    }
    Ok(())
}

fn render_and_ensure_quadlet<S, F>(
    system: &S,
    files: &F,
    name: &str,
    sections: BTreeMap<String, Vec<String>>,
    secret_ids: &[String],
    config_revisions: &[Vec<u8>],
) -> Result<ActivationOutcome, PodmanError>
where
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let template = QuadletTemplate { sections };
    let content = template.render().map_err(|e| {
        FileError::Io(std::io::Error::other(format!(
            "Template rendering failed: {e}"
        )))
    })?;

    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    for revision in config_revisions {
        hasher.update((revision.len() as u64).to_le_bytes());
        hasher.update(revision);
    }
    for id in secret_ids {
        hasher.update([0]);
        hasher.update(id.as_bytes());
    }
    let revision = hex::encode(hasher.finalize());
    let state_dir = Path::new("/var/lib/skillet/containers");
    files.ensure_directory(
        state_dir,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;
    let applied_path = state_dir.join(format!("{name}.applied"));

    let quadlet_dir = Path::new("/etc/containers/systemd");
    files.ensure_directory(
        quadlet_dir,
        Some(0o755),
        &Ownership::named(Some("root"), Some("root")),
    )?;

    let quadlet_path = quadlet_dir.join(format!("{name}.container"));
    let changed = files.ensure_file(
        &quadlet_path,
        content.as_bytes(),
        Some(0o644),
        &Ownership::named(Some("root"), Some("root")),
    )?;

    let outcome = activation::activate(
        system,
        files,
        &ActivationRequest {
            service: name.to_string(),
            state_path: applied_path,
            revision: revision.into_bytes(),
            definition_changed: changed,
            reload_daemon: true,
            consumer_kind: ConsumerKind::Persistent,
        },
    )?;
    Ok(outcome)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

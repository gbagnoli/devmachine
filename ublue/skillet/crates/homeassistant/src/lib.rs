//! Optional Home Assistant Container deployment; application state stays application-owned.
use skillet_core::{
    files::{FileError, FileMutationResource, FileReadResource, Ownership, StorageResource},
    system::{
        AccountLookupResource, AccountResource, PodmanSecretResource, ServiceResource, SystemError,
    },
};
use skillet_podman::{
    MountDependency, NetworkAttachment, PodmanConfig, PodmanError, ProcessIdentity, Volume,
};
use std::{collections::BTreeMap, path::Path};
use thiserror::Error;

pub mod backup;
mod bluetooth;
pub mod companion_backup;
mod listener;
pub mod metrics;
pub mod zigbee;
pub const IMAGE: &str = "ghcr.io/home-assistant/home-assistant:stable";
pub const DATA: &str = "/var/lib/data/homeassistant";
pub const PORT: u16 = 8123;
/// Frontend landing page used by external My Home Assistant integration links.
pub const CONFIG_FLOW_REDIRECT_PATH: &str = "/_my_redirect/config_flow_start";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    pub bluetooth: bool,
    pub backup_subvolume: &'static str,
    pub files_root: &'static str,
    pub backup_files: &'static str,
    pub owner: &'static str,
    pub group: &'static str,
}

impl Config {
    fn validate(self) -> Result<(), Error> {
        let root = Path::new(self.backup_subvolume);
        if !root.is_absolute()
            || root
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err(Error::Invalid);
        }
        for (child, parent) in [
            (self.files_root, self.backup_subvolume),
            (self.backup_files, self.files_root),
        ] {
            let relative = Path::new(child)
                .strip_prefix(parent)
                .map_err(|_| Error::Invalid)?;
            if relative.as_os_str().is_empty()
                || relative
                    .components()
                    .any(|part| !matches!(part, std::path::Component::Normal(_)))
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Vendor(#[from] skillet_core::vendor_units::Error),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    System(#[from] SystemError),
    #[error(transparent)]
    Podman(#[from] PodmanError),
    #[error(transparent)]
    Activation(#[from] skillet_core::activation::ActivationError),
    #[error("Home Assistant runtime I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid Home Assistant backup configuration or response")]
    Invalid,
    #[error("Home Assistant API request failed (credentials and response omitted)")]
    Api,
    #[error(transparent)]
    Datadog(#[from] skillet_datadog::DatadogError),
    #[error("invalid Home Assistant Zigbee coordinator or MQTT credentials")]
    InvalidZigbee,
    #[error("home automation backup: {0}")]
    CompanionBackup(&'static str),
}

fn prepare_config_directory(
    files: &(impl FileMutationResource + ?Sized),
    config_path: &Path,
) -> Result<(), FileError> {
    let operator_group = Ownership::named(Some("root"), Some("wheel"));
    files.ensure_directory(config_path, Some(0o710), &operator_group)?;
    files.ensure_directory(
        &config_path.join("dashboards"),
        Some(0o2770),
        &operator_group,
    )?;
    Ok(())
}

pub fn apply<S, F>(system: &S, files: &F, config: Config) -> Result<(), Error>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + StorageResource + ?Sized,
{
    files.require_btrfs_subvolume_mount(Path::new("/var/lib/data"), Path::new("/var"), "/data")?;
    config.validate()?;
    files.require_btrfs_subvolume(Path::new(config.backup_subvolume))?;
    files.ensure_btrfs_subvolume(Path::new(DATA))?;
    let root = Ownership::named(Some("root"), Some("root"));
    let config_path = Path::new(DATA).join("config");
    prepare_config_directory(files, &config_path)?;
    let initializer = include_bytes!("initialize.py");
    let init_directory = Path::new("/etc/skillet/homeassistant-initialize");
    files.ensure_directory(init_directory, Some(0o755), &root)?;
    files.ensure_file(
        &init_directory.join("initialize.py"),
        initializer,
        Some(0o644),
        &root,
    )?;
    let shared_auth = include_bytes!("shared_auth.py");
    files.ensure_file(
        &init_directory.join("shared_auth.py"),
        shared_auth,
        Some(0o644),
        &root,
    )?;
    listener::apply(system, files)?;
    let mut extra_config = BTreeMap::from([
        (
            "Container".into(),
            vec![
                "ContainerName=homeassistant".into(),
                "AutoUpdate=registry".into(),
                "StopTimeout=60".into(),
                "Environment=TZ=UTC".into(),
                skillet_datadog::process("homeassistant", "homeassistant"),
            ],
        ),
        (
            "Service".into(),
            vec![
                "Restart=on-failure".into(),
                "TimeoutStartSec=900".into(),
                format!("ExecStartPre=/usr/bin/podman run --rm --network=none --entrypoint=python3 --volume={DATA}/config:/config:Z --volume=/etc/skillet/homeassistant-initialize:/skillet:ro,Z {IMAGE} /skillet/initialize.py"),
                "TimeoutStopSec=90".into(),
            ],
        ),
        (
            "Unit".into(),
            vec![
                "Description=Home Assistant Container".into(),
                "After=network-online.target skillet-homeassistant-listener.service".into(),
                "Requires=skillet-homeassistant-listener.service".into(),
                "Wants=network-online.target".into(),
            ],
        ),
        ("Install".into(), vec!["WantedBy=multi-user.target".into()]),
    ]);
    let mut volumes = vec![Volume {
        host_path: config_path.display().to_string(),
        container_path: "/config".into(),
        options: Some("Z".into()),
        host_mode: None,
        host_ownership: None,
    }];
    if config.bluetooth {
        bluetooth::apply(system, files)?;
        extra_config
            .entry("Container".into())
            .or_default()
            .push("AddCapability=NET_ADMIN NET_RAW".into());
        extra_config.entry("Unit".into()).or_default().extend([
            format!("After={}", bluetooth::UNIT),
            format!("Requires={}", bluetooth::UNIT),
        ]);
        volumes.push(Volume {
            host_path: "/run/skillet-ha-bluetooth".into(),
            container_path: "/run/dbus".into(),
            options: Some("ro".into()),
            host_mode: None,
            host_ownership: None,
        });
    }
    skillet_podman::container(
        system,
        files,
        PodmanConfig {
            name: "homeassistant".into(),
            image: IMAGE.into(),
            network_attachments: vec![NetworkAttachment::Host],
            port_publications: vec![],
            storage_dependency: Some(MountDependency::shared_service_data()),
            process_identity: ProcessIdentity::ImageDefault,
            namespace_mapping: None,
            volumes,
            secrets: vec![],
            config_revisions: vec![initializer.to_vec(), shared_auth.to_vec()],
            extra_config,
        },
    )?;
    backup::install(system, files, config)?;
    zigbee::install(system, files)?;
    Ok(())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

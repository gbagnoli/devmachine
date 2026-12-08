//! Private Ignition preparation for the image-owned Raspberry Pi deployments.
mod roberto;
pub use roberto::install as install_roberto;

use super::{configure_access, reject_symlinks, resolve_output, run, write_private, Error, Result};
use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::Command,
};
use yaml_serde::Value;

#[derive(Clone, Copy)]
pub enum Profile {
    Joey,
    Roberto,
}

pub struct Request<'a> {
    pub profile: Profile,
    pub disk: &'a str,
    pub output: &'a Path,
    pub public_key: Option<&'a Path>,
    pub password_hash: &'a Path,
    pub butane: &'a Path,
}

/// Compile and publish private Ignition to a new file without opening the target disk.
pub fn prepare(request: &Request<'_>) -> Result<()> {
    let output = resolve_output(request.output)?;
    let butane = fs::canonicalize(request.butane)?;
    let repository = butane
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| Error::Invalid("Butane sources must belong to a repository".into()))?;
    if output.starts_with(repository) {
        return Err(Error::Invalid(
            "choose an output outside the repository".into(),
        ));
    }
    let is_ignition = output.extension().is_some_and(|ext| ext == "ign");
    if matches!(request.profile, Profile::Joey) != is_ignition {
        return Err(Error::Invalid(
            "choose a new .ign file for Joey or a new bundle directory for Roberto".into(),
        ));
    }
    let config = configure(request, &butane)?;
    let parent = output
        .parent()
        .ok_or_else(|| Error::Invalid("output needs a parent directory".into()))?;
    let staging = tempfile::Builder::new()
        .prefix(".skillet-pi-")
        .tempdir_in(parent)?;
    fs::set_permissions(staging.path(), fs::Permissions::from_mode(0o700))?;
    let source = stage_config(staging.path(), &butane, &config)?;
    let mut compiler = Command::new(butane.join("bin/butane"));
    compiler.args(["-s", "-o"]).arg(staging.path()).arg(source);
    run(compiler, "Pi Butane compilation")?;
    let ignition = staging.path().join("pi.ign");
    fs::set_permissions(&ignition, fs::Permissions::from_mode(0o600))?;
    match request.profile {
        Profile::Joey => fs::hard_link(ignition, output)?,
        Profile::Roberto => roberto::publish(staging.path(), &ignition, &output, request.disk)?,
    }
    Ok(())
}

fn configure(request: &Request<'_>, butane: &Path) -> Result<Value> {
    skillet_vm::install::validate_physical_disk(request.disk)?;
    if matches!(request.profile, Profile::Joey)
        && !request.disk.starts_with("/dev/disk/by-id/nvme-")
    {
        return Err(Error::Invalid(
            "Joey requires a whole NVMe by-id path".into(),
        ));
    }
    let mut config: Value = yaml_serde::from_str(&fs::read_to_string(butane.join("joey-pi5.bu"))?)?;
    config["storage"]["disks"][0]["device"] = Value::String(request.disk.into());
    if matches!(request.profile, Profile::Roberto) {
        let files = config["storage"]["files"]
            .as_sequence_mut()
            .ok_or_else(|| Error::Invalid("missing Pi configuration files".into()))?;
        for (path, contents) in [
            ("/etc/hostname", "roberto"),
            ("/etc/skillet/host", "roberto"),
            (
                "/etc/ucore-bootstrap-image",
                "ghcr.io/gbagnoli/ucore-roberto\n",
            ),
        ] {
            let file = files
                .iter_mut()
                .find(|file| file["path"].as_str() == Some(path))
                .ok_or_else(|| Error::Invalid(format!("missing Pi configuration for {path}")))?;
            file["contents"]["inline"] = Value::String(contents.into());
        }
        let timezone = config["storage"]["links"]
            .as_sequence_mut()
            .and_then(|links| {
                links
                    .iter_mut()
                    .find(|link| link["path"].as_str() == Some("/etc/localtime"))
            })
            .ok_or_else(|| Error::Invalid("missing Pi timezone".into()))?;
        timezone["target"] = Value::String("../usr/share/zoneinfo/Europe/Rome".into());
    }
    let mut passwd: Value =
        yaml_serde::from_str(&fs::read_to_string(butane.join("includes/passwd.bu"))?)?;
    let key = request.public_key.map(fs::read_to_string).transpose()?;
    let hash = zeroize::Zeroizing::new(fs::read_to_string(request.password_hash)?);
    configure_access(&mut passwd, key.as_deref(), &hash)?;
    config["passwd"] = passwd["passwd"].clone();
    skillet_vm::install::normalize_butane_modes(&mut config)?;
    Ok(config)
}

fn stage_config(staging: &Path, butane: &Path, config: &Value) -> Result<PathBuf> {
    let includes = staging.join("includes");
    fs::create_dir(&includes)?;
    for entry in fs::read_dir(butane.join("includes"))? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|ext| ext == "bu") {
            reject_symlinks(&entry.path())?;
            fs::copy(entry.path(), includes.join(entry.file_name()))?;
        }
    }
    let mut units: Value = yaml_serde::from_str(&fs::read_to_string(includes.join("skillet.bu"))?)?;
    units
        .as_mapping_mut()
        .ok_or_else(|| Error::Invalid("missing Skillet unit configuration".into()))?
        .remove(Value::String("storage".into()));
    write_private(
        &includes.join("skillet-image-units.bu"),
        yaml_serde::to_string(&units)?.as_bytes(),
    )?;
    let source = staging.join("pi.bu");
    write_private(&source, yaml_serde::to_string(config)?.as_bytes())?;
    Ok(source)
}

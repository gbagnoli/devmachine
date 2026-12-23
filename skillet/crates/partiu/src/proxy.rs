//! Resolve only the declared isolated bridge's trusted proxy ranges at startup.
use crate::Error;
use serde_json::Value;
use std::{
    fs,
    io::Write,
    net::IpAddr,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::Command,
};

pub const UNIT: &str = "skillet-partiu-proxy.service";
fn ranges(network: &str, data: &[u8]) -> Result<Vec<String>, Error> {
    let values: Vec<Value> = serde_json::from_slice(data)?;
    let [value] = values.as_slice() else {
        return Err(Error::Invalid("proxy bridge"));
    };
    if value["name"] != network
        || value["driver"] != "bridge"
        || value["internal"] != false
        || value["options"]["isolate"] != "strict"
    {
        return Err(Error::Invalid("proxy bridge"));
    }
    let ranges = value["subnets"]
        .as_array()
        .ok_or(Error::Invalid("proxy subnets"))?
        .iter()
        .map(|subnet| {
            let subnet = subnet["subnet"]
                .as_str()
                .ok_or(Error::Invalid("proxy subnet"))?;
            let (address, prefix) = subnet
                .split_once('/')
                .ok_or(Error::Invalid("proxy subnet"))?;
            let address = address
                .parse::<IpAddr>()
                .map_err(|_| Error::Invalid("proxy address"))?;
            let prefix = prefix
                .parse::<u8>()
                .map_err(|_| Error::Invalid("proxy prefix"))?;
            let valid = match address {
                IpAddr::V4(ip) => ip.is_private() && (8..=32).contains(&prefix),
                IpAddr::V6(ip) => ip.is_unique_local() && (7..=128).contains(&prefix),
            };
            if !valid {
                return Err(Error::Invalid("proxy range"));
            }
            Ok(subnet.to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if ranges.is_empty() {
        return Err(Error::Invalid("proxy subnets"));
    }
    Ok(ranges)
}
pub fn prepare(network: &str) -> Result<(), Error> {
    if network.is_empty()
        || !network
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(Error::Invalid("proxy network name"));
    }
    let output = Command::new("podman")
        .args(["network", "inspect", network])
        .output()?;
    if !output.status.success() {
        return Err(Error::Invalid("proxy network inspection"));
    }
    let networks = ranges(network, &output.stdout)?;
    let root = Path::new("/run/skillet/partiu");
    fs::create_dir_all(root)?;
    fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    let pending = root.join("proxy.pending");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&pending)?;
    writeln!(file, "FORWARDED_ALLOW_IPS={}", networks.join(","))?;
    file.sync_all()?;
    fs::rename(pending, root.join("proxy.env"))?;
    Ok(())
}

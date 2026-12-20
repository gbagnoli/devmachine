//! Durable refusal of unrelated configuration writers during release activation.
use std::{fs, io, os::unix::fs::MetadataExt as _, path::Path};
pub const DIRECTORY: &str = "/var/lib/skillet/release-update";
pub const JOURNAL: &str = "/var/lib/skillet/release-update/transaction.json";
pub const PROTOCOL: &str = "/usr/share/skillet/release-update-v1";

pub fn check() -> io::Result<()> {
    let path = Path::new(JOURNAL);
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() || metadata.uid() != 0 || metadata.mode() & 0o022 != 0 {
        return Err(io::Error::other("unsafe release update journal"));
    }
    let journal: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    let candidate = journal
        .get("executable")
        .and_then(serde_json::Value::as_str);
    let coordinator: Coordinator = serde_json::from_value(
        journal
            .get("coordinator")
            .cloned()
            .ok_or_else(|| io::Error::other("missing update coordinator"))?,
    )?;
    if coordinator.live()?
        && journal.get("phase").and_then(serde_json::Value::as_str) == Some("applying")
        && candidate.is_some_and(|candidate| {
            fs::read_link("/proc/self/exe").is_ok_and(|exe| exe == Path::new(candidate))
        })
    {
        return Ok(());
    }
    Err(io::Error::other(
        "release activation is pending or failed; run skillet update recover",
    ))
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coordinator {
    boot_id: String,
    pid: u32,
    start_time: u64,
}
fn start_time(text: &str) -> io::Result<u64> {
    text.rsplit_once(')')
        .and_then(|(_, fields)| fields.split_whitespace().nth(19))
        .and_then(|field| field.parse().ok())
        .filter(|value| *value != 0)
        .ok_or_else(|| io::Error::other("invalid coordinator process identity"))
}
impl Coordinator {
    pub fn current() -> io::Result<Self> {
        Ok(Self {
            boot_id: fs::read_to_string("/proc/sys/kernel/random/boot_id")?
                .trim()
                .into(),
            pid: std::process::id(),
            start_time: start_time(&fs::read_to_string("/proc/self/stat")?)?,
        })
    }
    pub fn live(&self) -> io::Result<bool> {
        if self.pid == 0 || self.start_time == 0 {
            return Err(io::Error::other("invalid updater coordinator"));
        }
        if fs::read_to_string("/proc/sys/kernel/random/boot_id")?.trim() != self.boot_id {
            return Ok(false);
        }
        match fs::read_to_string(format!("/proc/{}/stat", self.pid)) {
            Ok(text) => Ok(start_time(&text)? == self.start_time),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
}

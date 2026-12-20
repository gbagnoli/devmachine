//! Persistent updater outcomes and a bounded, credential-free `DogStatsD` inventory.
use crate::update_guard::Coordinator;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write as _},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Outcomes {
    schema: u32,
    successes: u64,
    failures: u64,
    rollbacks: u64,
    last_rollback: u64,
    last_rollback_token: String,
    last_success: u64,
    last_failure: u64,
    last_success_token: String,
    last_failure_token: String,
}
impl Default for Outcomes {
    fn default() -> Self {
        Self {
            schema: 1,
            successes: 0,
            failures: 0,
            rollbacks: 0,
            last_rollback: 0,
            last_rollback_token: String::new(),
            last_success: 0,
            last_failure: 0,
            last_success_token: String::new(),
            last_failure_token: String::new(),
        }
    }
}
fn read_outcomes(directory: &Path) -> io::Result<Outcomes> {
    match fs::read(directory.join("outcomes.json")) {
        Ok(bytes) => {
            let outcomes: Outcomes = serde_json::from_slice(&bytes)?;
            if outcomes.schema != 1 {
                return Err(io::Error::other("unknown update outcomes schema"));
            }
            Ok(outcomes)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Outcomes::default()),
        Err(error) => Err(error),
    }
}
pub fn record(directory: &Path, token: &str, success: bool) -> io::Result<()> {
    if !crate::promotion::valid_hex(token, 32) {
        return Err(io::Error::other("invalid update outcome identity"));
    }
    let mut outcomes = read_outcomes(directory)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    if success && outcomes.last_success_token != token {
        outcomes.successes = outcomes
            .successes
            .checked_add(1)
            .ok_or_else(|| io::Error::other("success count overflow"))?;
        outcomes.last_success = timestamp;
        outcomes.last_success_token = token.into();
    } else if !success && outcomes.last_failure_token != token {
        outcomes.failures = outcomes
            .failures
            .checked_add(1)
            .ok_or_else(|| io::Error::other("failure count overflow"))?;
        outcomes.last_failure = timestamp;
        outcomes.last_failure_token = token.into();
    }
    persist(directory, &outcomes)
}
fn persist(directory: &Path, outcomes: &Outcomes) -> io::Result<()> {
    let mut pending = tempfile::NamedTempFile::new_in(directory)?;
    pending.write_all(&serde_json::to_vec(outcomes)?)?;
    pending.as_file().sync_all()?;
    pending
        .persist(directory.join("outcomes.json"))
        .map_err(|error| error.error)?;
    fs::File::open(directory)?.sync_all()
}
pub fn record_rollback(directory: &Path, token: &str) -> io::Result<()> {
    if !crate::promotion::valid_hex(token, 32) {
        return Err(io::Error::other("invalid rollback identity"));
    }
    let mut outcomes = read_outcomes(directory)?;
    if outcomes.last_rollback_token != token {
        outcomes.rollbacks = outcomes
            .rollbacks
            .checked_add(1)
            .ok_or_else(|| io::Error::other("rollback count overflow"))?;
        outcomes.last_rollback = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();
        outcomes.last_rollback_token = token.into();
    }
    persist(directory, &outcomes)
}

#[derive(Deserialize)]
struct Pending {
    schema: u32,
    phase: String,
    coordinator: Coordinator,
}
pub fn collect(directory: &Path) -> io::Result<Vec<String>> {
    let outcome = read_outcomes(directory)?;
    let recovery = match fs::read(directory.join("transaction.json")) {
        Ok(bytes) => {
            let pending: Pending = serde_json::from_slice(&bytes)?;
            if pending.schema != 1
                || !["staging", "prepared", "applying", "failed", "selected"]
                    .contains(&pending.phase.as_str())
            {
                return Err(io::Error::other("unknown update phase"));
            }
            pending.phase == "failed" || !pending.coordinator.live()?
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    Ok([
        ("success_total", outcome.successes),
        ("failure_total", outcome.failures),
        ("rollback_total", outcome.rollbacks),
        ("last_rollback_timestamp", outcome.last_rollback),
        ("last_success_timestamp", outcome.last_success),
        ("last_failure_timestamp", outcome.last_failure),
        ("recovery_required", u64::from(recovery)),
    ]
    .into_iter()
    .map(|(name, value)| format!("skillet.release_update.{name}:{value}|g"))
    .collect())
}
#[cfg(test)]
#[path = "update_metrics/tests.rs"]
mod tests;

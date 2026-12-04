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
    let account = Ownership::named(Some(ACCOUNT), Some(ACCOUNT));
    let root = Ownership::named(Some("root"), Some("root"));
    let uid = system
        .user_by_name(ACCOUNT)?
        .filter(|identity| identity.uid != 0)
        .ok_or_else(|| SystemError::Command("missing unprivileged recovery account".into()))?
        .uid;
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

//! Tailnet-only DNS ingress. Filter before Podman's destination NAT.
use crate::{
    FileMutationResource, FileReadResource, Ownership, Path, PiholeError, ServiceResource,
};

pub(crate) const UNIT: &str = "skillet-pihole-dns-ingress.service";
const RULES: &str = "/etc/skillet/pihole-dns-ingress.nft";
const TABLE: &[u8] = include_bytes!("dns-ingress.nft");
const SERVICE: &[u8] = include_bytes!("dns-ingress.service");

pub(crate) fn install(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileMutationResource + FileReadResource + ?Sized),
) -> Result<(), PiholeError> {
    let ownership = Ownership::named(Some("root"), Some("root"));
    files.ensure_directory(Path::new("/etc/skillet"), Some(0o755), &ownership)?;
    files.ensure_file(
        &Path::new("/etc/systemd/system").join(UNIT),
        SERVICE,
        Some(0o644),
        &ownership,
    )?;
    files.ensure_file(Path::new(RULES), TABLE, Some(0o644), &ownership)?;
    system.daemon_reload()?;
    if system.service_is_active(UNIT)? {
        system.service_reload(UNIT)?;
    } else {
        system.service_start(UNIT)?;
    }
    Ok(())
}

pub(crate) fn retire(
    system: &(impl ServiceResource + ?Sized),
    files: &(impl FileReadResource + ?Sized),
) -> Result<(), PiholeError> {
    let path = Path::new("/etc/systemd/system").join(UNIT);
    if files.read_file(&path)?.as_deref() == Some(SERVICE) && system.service_is_active(UNIT)? {
        system.service_stop(UNIT)?;
    }
    Ok(())
}

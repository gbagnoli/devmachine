//! Shared apply units are Ignition-seeded and then converged by the guest.
use crate::ApplyError;
use skillet_core::{
    files::{FileResource, Ownership},
    system::SystemResource,
};
use std::path::Path;

const BASE_UNIT: &str = "skillet-apply.service";
const UCORE_BASE: &str = "[Unit]\nDescription=Apply Skillet base configuration\nRequires=ucore-bootstrap.service firewalld.service\nAfter=ucore-bootstrap.service firewalld.service\nConditionPathExists=/run/ucore-bootstrap-ready\n\n[Service]\nType=oneshot\nExecStartPre=/usr/bin/timeout 60 /bin/sh -ec 'until /usr/bin/busctl --system --timeout=2 status org.fedoraproject.FirewallD1 >/dev/null 2>&1; do sleep 1; done'\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase base\n\n[Install]\nWantedBy=multi-user.target\n";
const MICROOS_BASE: &str = include_str!("../../../../microos/skillet-apply.service");

const UNITS: [(&str, &str); 4] = [
    (
        "skillet-caddy-apply.service",
        "[Unit]\nDescription=Apply Skillet Caddy private UI configuration\nRequires=skillet-apply.service\nAfter=skillet-apply.service\nAssertPathIsMountPoint=/var/lib/data\nConditionPathExists=/etc/credstore.encrypted/skillet/caddy_sites.cred\nConditionPathExists=/etc/credstore.encrypted/skillet/cloudflare_acme_token.cred\n\n[Service]\nType=oneshot\nLoadCredentialEncrypted=caddy_sites:/etc/credstore.encrypted/skillet/caddy_sites.cred\nLoadCredentialEncrypted=cloudflare_acme_token:/etc/credstore.encrypted/skillet/cloudflare_acme_token.cred\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase caddy\n\n[Install]\nWantedBy=multi-user.target\n",
    ),
    (
        "skillet-ddns-apply.service",
        "[Unit]\nDescription=Apply Skillet optional Cloudflare DDNS configuration\nRequires=skillet-apply.service skillet-data-prepare.service\nAfter=skillet-apply.service skillet-data-prepare.service\nAssertPathIsMountPoint=/var/lib/data\nConditionPathExists=/etc/credstore.encrypted/skillet/cloudflare_ddns_config.cred\n\n[Service]\nType=oneshot\nLoadCredentialEncrypted=cloudflare_ddns_config:/etc/credstore.encrypted/skillet/cloudflare_ddns_config.cred\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase ddns\n\n[Install]\nWantedBy=multi-user.target\n",
    ),
    (
        "skillet-datadog-apply.service",
        "[Unit]\nDescription=Apply Skillet optional Datadog monitoring configuration\nRequires=skillet-apply.service skillet-data-prepare.service\nAfter=skillet-apply.service skillet-data-prepare.service\nAssertPathIsMountPoint=/var/lib/data\nConditionPathExists=/etc/credstore.encrypted/skillet/datadog_config.cred\n\n[Service]\nType=oneshot\nLoadCredentialEncrypted=datadog_config:/etc/credstore.encrypted/skillet/datadog_config.cred\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase datadog\n\n[Install]\nWantedBy=multi-user.target\n",
    ),
    (
        "skillet-smtp-apply.service",
        "[Unit]\nDescription=Apply shared fleet SMTP configuration\nRequires=skillet-apply.service\nAfter=skillet-apply.service\nConditionPathExists=/etc/credstore.encrypted/skillet/smtp_config.cred\n\n[Service]\nType=oneshot\nLoadCredentialEncrypted=smtp_config:/etc/credstore.encrypted/skillet/smtp_config.cred\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase smtp\n\n[Install]\nWantedBy=multi-user.target\n",
    ),
];

const FULL_APPLY_UNIT: &str = "[Unit]\nDescription=Apply declared Skillet application configuration\nRequires=skillet-apply.service skillet-data-prepare.service\nAfter=skillet-apply.service skillet-data-prepare.service\nAssertPathIsMountPoint=/var/lib/data\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase full\n";

pub(super) fn retire_full_boot(system: &dyn SystemResource) -> Result<(), ApplyError> {
    system.service_disable("skillet-full-apply.service")?;
    Ok(())
}

pub(super) fn install(
    system: &dyn SystemResource,
    files: &dyn FileResource,
) -> Result<(), ApplyError> {
    let root = Ownership::named(Some("root"), Some("root"));
    let microos = files
        .read_file(Path::new("/etc/skillet/platform"))?
        .is_some_and(|platform| platform == b"microos\n");
    let base = if microos { MICROOS_BASE } else { UCORE_BASE };
    let mut units = UNITS.to_vec();
    units.insert(0, (BASE_UNIT, base));
    ensure_units(system, files, &units, &root)?;
    Ok(())
}

pub(super) fn install_full(
    system: &dyn SystemResource,
    files: &dyn FileResource,
) -> Result<(), ApplyError> {
    let root = Ownership::named(Some("root"), Some("root"));
    let full = [("skillet-full-apply.service", FULL_APPLY_UNIT)];
    ensure_units(system, files, &full, &root)?;
    Ok(())
}

pub(super) fn ensure_units(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    units: &[(&str, &str)],
    root: &Ownership,
) -> Result<(), ApplyError> {
    let mut changed = false;
    for (name, contents) in units {
        changed |= files.ensure_file(
            &Path::new("/etc/systemd/system").join(name),
            contents.as_bytes(),
            Some(0o644),
            root,
        )?;
    }
    if changed {
        system.daemon_reload()?;
    }
    Ok(())
}

pub(super) fn ensure_dotfiles_linger(
    system: &dyn SystemResource,
    files: &dyn FileResource,
) -> Result<(), ApplyError> {
    let root = Ownership::named(Some("root"), Some("root"));
    let unit = "skillet-dotfiles-linger.service";
    ensure_units(
        system,
        files,
        &[(unit, include_str!("dotfiles-linger.service"))],
        &root,
    )?;
    if !system.service_is_active(unit)? {
        system.service_start(unit)?;
    }
    Ok(())
}

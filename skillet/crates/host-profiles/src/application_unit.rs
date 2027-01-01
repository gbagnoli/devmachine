//! Keep bootstrap and retained host units aligned with selected full credentials.
use crate::{ApplyError, HostApplyPhase, HostProfile};
use skillet_core::{
    files::{FileResource, Ownership},
    system::SystemResource,
};
use std::{fmt::Write as _, path::Path};

pub(super) fn render(profile: &HostProfile) -> String {
    let credentials = crate::credential_names_for_phase(profile, HostApplyPhase::Full);
    let mut unit = String::from("[Unit]\nConditionPathExists=\n");
    for name in &credentials {
        let _ = writeln!(
            unit,
            "ConditionPathExists=/etc/credstore.encrypted/skillet/{name}.cred"
        );
    }
    unit.push_str("\n[Service]\nLoadCredentialEncrypted=\n");
    for name in &credentials {
        let _ = writeln!(
            unit,
            "LoadCredentialEncrypted={name}:/etc/credstore.encrypted/skillet/{name}.cred"
        );
    }
    unit
}

pub(super) fn install(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    profile: &HostProfile,
) -> Result<(), ApplyError> {
    if !profile.requires_full_apply_credentials() {
        return Ok(());
    }
    crate::apply_units::install(system, files)?;
    crate::apply_units::install_full(system, files)?;
    let directory = Path::new("/etc/systemd/system/skillet-full-apply.service.d");
    let root = Ownership::named(Some("root"), Some("root"));
    files.ensure_directory(directory, Some(0o755), &root)?;
    let unit = render(profile);
    let changed = files.ensure_file(
        &directory.join("credentials.conf"),
        unit.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let state = directory.join("credentials.applied");
    if changed || files.read_file(&state)?.as_deref() != Some(unit.as_bytes()) {
        system.daemon_reload()?;
        files.ensure_file(&state, unit.as_bytes(), Some(0o644), &root)?;
    }
    let mut previous = Vec::new();
    for application in applications(profile) {
        if !profile.supports_service(application.name) {
            continue;
        }
        install_application(system, files, &application, &previous)?;
        previous.push(application.name);
    }
    Ok(())
}

struct Application {
    name: &'static str,
    title: &'static str,
    credentials: Vec<&'static str>,
}

fn applications(profile: &HostProfile) -> Vec<Application> {
    vec![
        Application {
            name: "joplin",
            title: "Joplin",
            credentials: vec![skillet_joplin::DATABASE_PASSWORD_CREDENTIAL],
        },
        Application {
            name: "airtrail",
            title: "AirTrail",
            credentials: vec![
                skillet_airtrail::DATABASE_PASSWORD_CREDENTIAL,
                skillet_airtrail::INTEGRATIONS_CREDENTIAL,
            ],
        },
        Application {
            name: "media",
            title: "Linked Arr media stack",
            credentials: if profile.supports_service("sabnzbd") {
                vec![skillet_media::CREDENTIAL, skillet_media::SABNZBD_CREDENTIAL]
            } else {
                vec![skillet_media::CREDENTIAL]
            },
        },
        Application {
            name: "plex",
            title: "Plex",
            credentials: vec![],
        },
        Application {
            name: "partiu",
            title: "Partiu",
            credentials: vec![skillet_partiu::CREDENTIAL],
        },
        Application {
            name: "gokapi",
            title: "Gokapi",
            credentials: vec![skillet_gokapi::ADMIN_CREDENTIAL],
        },
        Application {
            name: "dreeve",
            title: "Dreeve",
            credentials: vec![skillet_dreeve::CREDENTIAL],
        },
    ]
}

fn install_application(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    application: &Application,
    preceding: &[&str],
) -> Result<(), ApplyError> {
    let name = application.name;
    let title = application.title;
    let application_credentials = &application.credentials;
    let unit_name = format!("skillet-{name}-apply.service");
    let path = Path::new("/etc/systemd/system").join(&unit_name);
    let root = Ownership::named(Some("root"), Some("root"));
    let mut unit = format!(
        "[Unit]\nDescription=Apply the declared {title} service\nAfter=skillet-apply.service\nRequires=skillet-apply.service\nRequiresMountsFor=/var/lib/data\n"
    );
    for previous in preceding {
        let _ = writeln!(unit, "After=skillet-{previous}-apply.service");
    }
    for credential in std::iter::once(crate::CADDY_SITES_CREDENTIAL)
        .chain(application_credentials.iter().copied())
    {
        let _ = writeln!(
            unit,
            "ConditionPathExists=/etc/credstore.encrypted/skillet/{credential}.cred"
        );
    }
    unit.push_str("[Service]\nType=oneshot\n");
    for credential in std::iter::once(crate::CADDY_SITES_CREDENTIAL)
        .chain(application_credentials.iter().copied())
    {
        let _ = writeln!(
            unit,
            "LoadCredentialEncrypted={credential}:/etc/credstore.encrypted/skillet/{credential}.cred"
        );
    }
    let _ = writeln!(
        unit,
        "ExecStart=/usr/bin/skillet apply --host-file /etc/skillet/host --phase {name}\n[Install]\nWantedBy=multi-user.target\n"
    );
    let changed = files.ensure_file(&path, unit.as_bytes(), Some(0o644), &root)?;
    if changed {
        system.daemon_reload()?;
    }
    system.service_enable(&unit_name)?;
    Ok(())
}

#[cfg(test)]
#[path = "application_unit/tests.rs"]
mod tests;

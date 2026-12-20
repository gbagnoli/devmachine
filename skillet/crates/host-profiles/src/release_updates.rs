//! Explicit caller selection owns the update timer. Older images remain inert.
use crate::ApplyError;
use skillet_core::{files::FileResource, system::SystemResource};
use std::path::Path;
pub(super) const MONITORED_UNITS: &[&str] = &[
    "skillet-release-update.timer",
    "skillet-release-update-metrics.timer",
];
const SERVICE: &str = "[Unit]\nDescription=Verify and apply compatible Skillet releases\nWants=network-online.target\nAfter=network-online.target\nConditionPathExists=/usr/share/skillet/release-update-v1\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/skillet update run\nTimeoutStartSec=45min\nUMask=0077\n";
const TIMER: &str = "[Unit]\nDescription=Check for compatible Skillet releases\n\n[Timer]\nOnBootSec=15min\nOnCalendar=hourly\nPersistent=true\nRandomizedDelaySec=15min\nUnit=skillet-release-update.service\n\n[Install]\nWantedBy=timers.target\n";
pub fn image_units() -> Vec<skillet_core::vendor_units::Unit> {
    let metrics_service = format!("[Unit]\nDescription=Report Skillet release update outcomes\nConditionPathExists={}\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/skillet metrics release-update\nNoNewPrivileges=yes\nProtectSystem=strict\nProtectHome=yes\nPrivateTmp=yes\nUMask=0077\n", skillet_datadog::DOGSTATSD_SOCKET);
    let metrics_timer = "[Timer]\nOnBootSec=2min\nOnCalendar=*-*-* *:*:00\nPersistent=true\nUnit=skillet-release-update-metrics.service\n\n[Install]\nWantedBy=timers.target\n";
    [
        ("skillet-release-update.service", SERVICE.to_owned()),
        ("skillet-release-update.timer", TIMER.to_owned()),
        ("skillet-release-update-metrics.service", metrics_service),
        (
            "skillet-release-update-metrics.timer",
            metrics_timer.to_owned(),
        ),
    ]
    .into_iter()
    .map(|(name, content)| skillet_core::vendor_units::Unit { name, content })
    .collect()
}

pub(super) fn install(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    selected: bool,
) -> Result<(), ApplyError> {
    if files
        .read_file(Path::new("/usr/share/skillet/release-update-v1"))?
        .as_deref()
        != Some(b"1\n")
    {
        return Ok(());
    }
    let units = image_units();
    if !skillet_core::vendor_units::reconcile(
        system,
        files,
        "release-update",
        &units,
        &units,
        None,
    )? {
        return Err(ApplyError::ReleaseUpdate(
            "boot an image containing the complete update unit group",
        ));
    }
    for timer in MONITORED_UNITS {
        if selected {
            system.service_enable(timer)?;
            if !system.service_is_active(timer)? {
                system.service_start(timer)?;
            }
        } else {
            system.service_stop(timer)?;
            system.service_disable(timer)?;
        }
    }
    Ok(())
}

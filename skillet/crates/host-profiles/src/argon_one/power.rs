//! Handle the Pi 4 case's button pulses and late poweroff notification.
use super::{open_controller, Config, HARDENING};
use crate::{apply_units::ensure_units, ApplyError};
use gpiocdev::{
    line::{Bias, EdgeDetection, EdgeEvent, EdgeKind},
    Request,
};
use i2cdev::core::I2CDevice as _;
use skillet_core::{
    files::{FileResource, Ownership},
    system::SystemResource,
};
use std::{ffi::OsStr, fs, io, path::Path, process::Command};

pub const SHUTDOWN_HOOK: &str = "/usr/lib/systemd/system-shutdown/skillet-argon-one";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Button {
    pub chip: u8,
    pub controller: &'static str,
    pub line: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Reboot,
    Poweroff,
}

impl Action {
    fn command(self) -> &'static str {
        match self {
            Self::Reboot => "reboot",
            Self::Poweroff => "poweroff",
        }
    }
}

fn pulse(start: &mut Option<EdgeEvent>, edge: EdgeEvent) -> Option<Action> {
    if edge.kind == EdgeKind::Rising {
        *start = Some(edge);
        return None;
    }
    let previous = start.take()?;
    if previous.line_seqno.wrapping_add(1) != edge.line_seqno {
        return None;
    }
    match edge.timestamp_ns.checked_sub(previous.timestamp_ns)? {
        20_000_000..=30_000_000 => Some(Action::Reboot),
        40_000_000..=50_000_000 => Some(Action::Poweroff),
        _ => None,
    }
}

pub fn watch(button: Button, observe_only: bool) -> io::Result<()> {
    let chip = format!("gpiochip{}", button.chip);
    let path = fs::canonicalize(Path::new("/sys/bus/gpio/devices").join(&chip))?;
    if path.parent().and_then(Path::file_name) != Some(OsStr::new(button.controller)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "selected Argon One GPIO controller identity did not match",
        ));
    }
    let request = Request::builder()
        .on_chip(Path::new("/dev").join(chip))
        .with_consumer("skillet-argon-button")
        .with_line(u32::from(button.line))
        .as_input()
        .with_bias(Bias::PullDown)
        .with_edge_detection(EdgeDetection::BothEdges)
        .request()
        .map_err(io::Error::other)?;
    tracing::info!(
        line = button.line,
        observe_only,
        "Watching the Argon One power button"
    );
    let mut rising = None;
    for edge in request.edge_events() {
        let edge = edge.map_err(io::Error::other)?;
        if let Some(action) = pulse(&mut rising, edge) {
            tracing::info!(
                action = action.command(),
                observe_only,
                "Received an Argon One power button request"
            );
            if !observe_only {
                let status = Command::new("/usr/bin/systemctl")
                    .args(["--no-block", action.command()])
                    .env("SYSTEMCTL_SKIP_AUTO_KEXEC", "1")
                    .env("SYSTEMCTL_SKIP_AUTO_SOFT_REBOOT", "1")
                    .status()?;
                if !status.success() {
                    return Err(io::Error::other(
                        "systemd rejected the Argon One power request",
                    ));
                }
                // Release the GPIO request and avoid submitting a second shutdown job.
                return Ok(());
            }
        }
    }
    Ok(())
}

pub fn shutdown(config: Config, action: &str) -> io::Result<()> {
    let notify = shutdown_notification(action)?;
    if !notify {
        return Ok(());
    }
    let init = fs::read_link("/proc/1/exe")?;
    if init.file_name() != Some(OsStr::new("systemd-shutdown")) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Argon One power cutoff is only available to systemd-shutdown",
        ));
    }
    let mut device = match open_controller(config) {
        Ok(device) => device,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    device.write(&[0]).map_err(io::Error::other)?;
    device.write(&[0xff]).map_err(io::Error::other)
}

fn shutdown_notification(action: &str) -> io::Result<bool> {
    match action {
        "poweroff" | "halt" => Ok(true),
        "reboot" | "kexec" => Ok(false),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unknown systemd shutdown action",
        )),
    }
}

fn unit(host: &str, button: Button) -> String {
    let device = format!("/dev/gpiochip{}", button.chip);
    format!("[Unit]\nDescription=Watch the Argon One power button\nAfter=systemd-udev-trigger.service\nConditionPathExists={device}\nConditionPathExists={SHUTDOWN_HOOK}\n[Service]\nType=exec\nExecStart=/usr/bin/skillet argon-power watch --host {host}\nRestart=on-failure\nRestartSec=10s\nDevicePolicy=closed\nDeviceAllow={device} rw\nRestrictAddressFamilies=AF_UNIX\n{HARDENING}\n[Install]\nWantedBy=multi-user.target\n")
}

pub(crate) fn install(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    host: &str,
    button: Button,
) -> Result<(), ApplyError> {
    let name = "skillet-argon-button.service";
    ensure_units(
        system,
        files,
        &[(name, &unit(host, button))],
        &Ownership::named(Some("root"), Some("root")),
    )?;
    system.service_enable(name)?;
    if !system.service_is_active(name)? {
        system.service_start(name)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "power/tests.rs"]
mod tests;

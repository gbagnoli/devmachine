//! Argon One cooling, power control, and independent CPU temperature observation.
pub mod power;
use crate::{apply_units::ensure_units, ApplyError};
use i2cdev::{core::I2CDevice as _, linux::LinuxI2CDevice};
use skillet_core::{
    files::{FileResource, Ownership},
    system::SystemResource,
};
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    pub bus: u8,
    pub adapter: &'static str,
    pub button: power::Button,
}

pub fn cpu_temperature(thermal: &Path) -> io::Result<i32> {
    for entry in fs::read_dir(thermal)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("thermal_zone"))
            && fs::read_to_string(path.join("type"))?.trim() == "cpu-thermal"
        {
            return fs::read_to_string(path.join("temp"))?
                .trim()
                .parse::<i32>()
                .ok()
                .filter(|value| (-40_000..=150_000).contains(value))
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid CPU thermal reading")
                });
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "CPU thermal zone is missing",
    ))
}

fn duty(millidegrees: i32) -> u8 {
    match millidegrees {
        65_000.. => 100,
        60_000.. => 55,
        55_000.. => 10,
        _ => 0,
    }
}

fn control(
    temperature: io::Result<i32>,
    write: impl FnOnce(u8) -> io::Result<()>,
) -> io::Result<()> {
    write(temperature.as_ref().map_or(100, |value| duty(*value)))?;
    temperature.map(|_| ())
}

fn open_controller(config: Config) -> io::Result<LinuxI2CDevice> {
    let adapter = fs::read_to_string(format!("/sys/bus/i2c/devices/i2c-{}/name", config.bus))?;
    if adapter.trim() != config.adapter {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "selected Argon One adapter identity did not match",
        ));
    }
    LinuxI2CDevice::new(format!("/dev/i2c-{}", config.bus), 0x1a).map_err(io::Error::other)
}

pub fn update_fan(config: Config) -> io::Result<()> {
    control(
        cpu_temperature(Path::new("/sys/class/thermal")),
        |percent| {
            open_controller(config)?
                .write(&[percent])
                .map_err(io::Error::other)
        },
    )
}

pub(super) fn install_fan(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    host: &str,
    config: Config,
) -> Result<(), ApplyError> {
    let device = format!("/dev/i2c-{}", config.bus);
    let unit = format!("[Unit]\nDescription=Set Argon One fan speed\nConditionPathExists={device}\n[Service]\nType=oneshot\nExecStart=/usr/bin/skillet argon-fan --host {host}\nDevicePolicy=closed\nDeviceAllow={device} rw\n{HARDENING}");
    install_timer(system, files, "skillet-argon-fan", &unit, 15)
}

pub(super) fn install_temperature_metrics(
    system: &dyn SystemResource,
    files: &dyn FileResource,
) -> Result<(), ApplyError> {
    let unit = format!("[Unit]\nDescription=Report CPU temperature to Datadog\nAfter=datadog-agent.service\nConditionPathExists={}\n[Service]\nType=oneshot\nExecStart=/usr/bin/skillet metrics cpu-temperature\nPrivateDevices=yes\nRestrictAddressFamilies=AF_UNIX\n{HARDENING}", skillet_datadog::DOGSTATSD_SOCKET);
    install_timer(system, files, "skillet-cpu-temperature", &unit, 30)
}

const HARDENING: &str = "TimeoutStartSec=10s\nNoNewPrivileges=yes\nProtectSystem=strict\nProtectHome=yes\nPrivateTmp=yes\nProtectKernelTunables=yes\nProtectControlGroups=yes\nCapabilityBoundingSet=\n";

fn install_timer(
    system: &dyn SystemResource,
    files: &dyn FileResource,
    name: &str,
    service: &str,
    interval: u8,
) -> Result<(), ApplyError> {
    let timer_name = format!("{name}.timer");
    let timer = format!("[Timer]\nOnBootSec=15s\nOnUnitActiveSec={interval}s\nAccuracySec=1s\n[Install]\nWantedBy=timers.target\n");
    ensure_units(
        system,
        files,
        &[(&format!("{name}.service"), service), (&timer_name, &timer)],
        &Ownership::named(Some("root"), Some("root")),
    )?;
    system.service_enable(&timer_name)?;
    if !system.service_is_active(&timer_name)? {
        system.service_start(&timer_name)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "argon_one/tests.rs"]
mod tests;

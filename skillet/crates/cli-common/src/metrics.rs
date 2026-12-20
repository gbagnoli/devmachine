//! Guest metric collector dispatch.
use crate::CliCommonError;
use std::path::PathBuf;

#[derive(clap::Subcommand, Debug)]
pub enum MetricsCommands {
    /// Report persisted release update outcomes and outstanding recovery
    ReleaseUpdate {
        #[arg(long, default_value = skillet_datadog::DOGSTATSD_SOCKET)]
        dogstatsd_socket: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Report negotiated physical Ethernet link speeds to local `DogStatsD`
    Nic {
        #[arg(long, default_value = skillet_datadog::DOGSTATSD_SOCKET)]
        dogstatsd_socket: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Read CPU temperature and report it to local `DogStatsD`
    CpuTemperature {
        #[arg(long, default_value = skillet_datadog::DOGSTATSD_SOCKET)]
        dogstatsd_socket: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Report native Home Assistant backup/export freshness to the local Agent
    Homeassistant {
        #[arg(long, default_value = skillet_datadog::DOGSTATSD_SOCKET)]
        dogstatsd_socket: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Poll a NUT UPS read-only and submit metrics to local `DogStatsD`
    Nut {
        #[arg(long)]
        ups: String,
        #[arg(long, default_value = "127.0.0.1:3493")]
        server: std::net::SocketAddr,
        #[arg(long, default_value = skillet_datadog::DOGSTATSD_SOCKET)]
        dogstatsd_socket: PathBuf,
        /// Print datagrams without sending telemetry
        #[arg(long)]
        dry_run: bool,
    },
}

pub fn run_metrics(command: MetricsCommands) -> Result<(), CliCommonError> {
    match command {
        MetricsCommands::ReleaseUpdate {
            dogstatsd_socket,
            dry_run,
        } => run_release_update(&dogstatsd_socket, dry_run),
        MetricsCommands::Nic {
            dogstatsd_socket,
            dry_run,
        } => {
            let samples = skillet_datadog::nic::collect(std::path::Path::new("/sys/class/net"))?;
            tracing::debug!(
                interfaces = samples.len(),
                dry_run,
                "Collected physical Ethernet observations"
            );
            let packets = skillet_datadog::nic::render(&samples);
            if dry_run {
                println!("{}", packets.join("\n"));
            } else {
                send_packets(&dogstatsd_socket, &packets)?;
            }
            if samples
                .iter()
                .any(|sample| sample.link_up.is_none() || sample.speed_mbps.is_none())
            {
                return Err(CliCommonError::Config(
                    "some physical NIC link readings are unavailable".into(),
                ));
            }
            Ok(())
        }
        MetricsCommands::CpuTemperature {
            dogstatsd_socket,
            dry_run,
        } => {
            let millidegrees = skillet_hosts::argon_one::cpu_temperature(std::path::Path::new(
                "/sys/class/thermal",
            ))?;
            tracing::debug!(dry_run, "Read the CPU thermal sensor");
            let packet = format!(
                "skillet.cpu.temperature_celsius:{}|g",
                f64::from(millidegrees) / 1000.0
            );
            if dry_run {
                println!("{packet}");
            } else {
                skillet_nut::metrics::submit(&dogstatsd_socket, &[packet])
                    .map_err(|error| CliCommonError::Config(error.to_string()))?;
            }
            Ok(())
        }
        MetricsCommands::Homeassistant {
            dogstatsd_socket,
            dry_run,
        } => {
            let configured =
                std::path::Path::new("/etc/credstore.encrypted/skillet/homeassistant_backup.cred")
                    .try_exists()?;
            let state = std::fs::read(skillet_homeassistant::metrics::STATE)
                .ok()
                .and_then(|bytes| {
                    serde_json::from_slice::<skillet_homeassistant::metrics::State>(&bytes).ok()
                });
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| CliCommonError::Config("clock precedes epoch".into()))?
                .as_secs();
            let packets = skillet_homeassistant::metrics::render(now, configured, state.as_ref());
            if dry_run {
                println!("{}", packets.join("\n"));
            } else {
                send_packets(&dogstatsd_socket, &packets)?;
            }
            Ok(())
        }
        MetricsCommands::Nut {
            ups,
            server,
            dogstatsd_socket,
            dry_run,
        } => {
            skillet_nut::metrics::validate_name(&ups)
                .map_err(|error| CliCommonError::Config(error.to_string()))?;
            let sample = skillet_nut::metrics::collect(server, &ups);
            let packets = skillet_nut::metrics::render(&ups, sample.as_ref().ok())
                .map_err(|error| CliCommonError::Config(error.to_string()))?;
            if dry_run {
                println!("{}", packets.join("\n"));
            } else {
                skillet_nut::metrics::submit(&dogstatsd_socket, &packets)
                    .map_err(|error| CliCommonError::Config(error.to_string()))?;
            }
            sample
                .map(|_| ())
                .map_err(|error| CliCommonError::Config(error.to_string()))
        }
    }
}

fn run_release_update(socket: &std::path::Path, dry_run: bool) -> Result<(), CliCommonError> {
    let packets =
        crate::update_metrics::collect(std::path::Path::new(crate::update_guard::DIRECTORY))?;
    if dry_run {
        println!("{}", packets.join("\n"));
    } else {
        send_packets(socket, &packets)?;
    }
    Ok(())
}

fn send_packets(path: &std::path::Path, packets: &[String]) -> std::io::Result<()> {
    let socket = std::os::unix::net::UnixDatagram::unbound()?;
    socket.set_write_timeout(Some(std::time::Duration::from_secs(2)))?;
    socket.connect(path)?;
    for packet in packets {
        socket.send(packet.as_bytes())?;
    }
    Ok(())
}

pub fn run_argon_fan(host: &str) -> Result<(), CliCommonError> {
    let config = skillet_hosts::profile_for_name(host)
        .and_then(|profile| profile.argon_one)
        .ok_or_else(|| {
            CliCommonError::Config("host does not select Argon One fan control".into())
        })?;
    skillet_hosts::argon_one::update_fan(config)?;
    Ok(())
}

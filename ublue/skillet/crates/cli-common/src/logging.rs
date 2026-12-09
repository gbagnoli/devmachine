//! Shared logging for workstation and host entry points.
use clap::ArgMatches;
use std::{fmt, io::IsTerminal as _, time::Instant};
use tracing::{subscriber::SetGlobalDefaultError, Level};
use tracing_subscriber::{
    filter::Targets,
    fmt::{format::Writer, time::FormatTime},
    layer::SubscriberExt as _,
    Layer as _,
};

struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, writer: &mut Writer<'_>) -> fmt::Result {
        write!(
            writer,
            "{}",
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z")
        )
    }
}

pub fn init(verbose: bool, quiet: bool) -> Result<(), SetGlobalDefaultError> {
    let level = match (verbose, quiet) {
        (true, _) => Level::DEBUG,
        (_, true) => Level::WARN,
        _ => Level::INFO,
    };
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(
            tracing_subscriber::fmt::layer()
                .with_timer(LocalTime)
                .with_writer(std::io::stderr)
                .with_ansi(std::io::stderr().is_terminal())
                .with_filter(
                    Targets::new()
                        .with_default(Level::WARN)
                        .with_target("skillet", level),
                ),
        ),
    )
}

/// Walk only the validated command names. Argument values can be sensitive.
pub fn command_path(mut matches: &ArgMatches) -> String {
    let mut command = String::new();
    while let Some((name, child)) = matches.subcommand() {
        if !command.is_empty() {
            command.push(' ');
        }
        command.push_str(name);
        matches = child;
    }
    command
}

pub fn run<T, E>(command: &str, action: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let start = Instant::now();
    tracing::info!(command, "Starting Skillet command");
    let result = action();
    tracing::debug!(
        command,
        success = result.is_ok(),
        elapsed_ms = start.elapsed().as_millis(),
        "Skillet command finished"
    );
    result
}

//! Same-host execution for the existing credential and apply protocols.
use skillet_vm::{
    transport::{GuestCommand, GuestTransport},
    Error, Result,
};
use std::{
    io::Write as _,
    path::Path,
    process::{Command, Output, Stdio},
};

pub(super) struct LocalTransport;

impl GuestTransport for LocalTransport {
    fn execute(&self, command: &GuestCommand<'_>, input: Option<&[u8]>) -> Result<Output> {
        tracing::debug!(
            privileged = matches!(command.program, "sudo" | "/usr/bin/sudo"),
            input_present = input.is_some(),
            "Executing an apply operation locally"
        );
        if matches!(command.program, "/usr/bin/sudo" | "sudo")
            && command.arguments.first() == Some(&"-n")
            && !Command::new("/usr/bin/sudo")
                .arg("-v")
                .stdin(Stdio::null())
                .status()?
                .success()
        {
            return Err(Error::Authentication(
                "local sudo authentication failed; run in an interactive terminal".into(),
            ));
        }
        let mut process = Command::new(command.program);
        process.args(command.arguments);
        let Some(input) = input else {
            return Ok(process.stdin(Stdio::null()).output()?);
        };
        let mut child = process
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::Invalid("local command stdin unavailable".into()))?;
        std::thread::scope(|scope| {
            let writer = scope.spawn(move || stdin.write_all(input));
            let output = child.wait_with_output()?;
            let written = writer
                .join()
                .map_err(|_| Error::Invalid("local command stdin writer failed".into()))?;
            if output.status.success() {
                written?;
            }
            Ok(output)
        })
    }

    fn upload(&self, source: &Path, destination: &str) -> Result<()> {
        if !nix::unistd::geteuid().is_root() {
            return Err(Error::Invalid(
                "local executable upload requires root".into(),
            ));
        }
        let mut output = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(destination)?;
        let mut input = std::fs::File::open(source)?;
        std::io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "local_transport/tests.rs"]
mod tests;

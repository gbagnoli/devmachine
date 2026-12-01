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

pub(super) struct LocalTransport<'a> {
    pub host: &'a str,
}

impl GuestTransport for LocalTransport<'_> {
    fn execute(&self, command: &GuestCommand<'_>, input: Option<&[u8]>) -> Result<Output> {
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
        let image_binary = format!("/usr/bin/skillet-{}", self.host);
        let legacy_binary = format!("/var/usrlocal/bin/skillet-{}", self.host);
        match (command.program, command.arguments) {
            ("/usr/bin/sudo" | "sudo", ["-n", binary, "credential", arguments @ ..])
                if *binary == legacy_binary =>
            {
                process
                    .args(["-n", &image_binary, "credential"])
                    .args(arguments);
            }
            _ => {
                process.args(command.arguments);
            }
        }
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

    fn upload(&self, _: &Path, _: &str) -> Result<()> {
        Err(Error::Invalid(
            "local image apply does not upload executables".into(),
        ))
    }
}

#[cfg(test)]
#[path = "local_transport/tests.rs"]
mod tests;

use super::*;
#[test]
fn channel_rejects_prereleases_downgrades_and_minor_changes() {
    let installed = Version::parse("0.6.1").unwrap();
    assert!(installed.permits(Version::parse("0.6.2").unwrap()));
    for version in ["0.6.1", "0.6.0", "0.7.0", "1.6.2"] {
        assert!(!installed.permits(Version::parse(version).unwrap()));
    }
    for invalid in [
        "0.6.2-rc.1",
        "0.6.2+git.abc",
        "00.6.2",
        "0.6",
        "../0.6.2",
        "0.6.18446744073709551616",
    ] {
        assert!(Version::parse(invalid).is_err());
    }
}

struct CredentialTransport<'a> {
    unit: &'a str,
    file_status: i32,
    observed: std::cell::RefCell<Vec<String>>,
}

impl skillet_vm::transport::GuestTransport for CredentialTransport<'_> {
    fn execute(
        &self,
        command: &skillet_vm::transport::GuestCommand<'_>,
        input: Option<&[u8]>,
    ) -> skillet_vm::Result<std::process::Output> {
        use std::os::unix::process::ExitStatusExt as _;
        assert!(input.is_none());
        let (code, stdout) = match (command.program, command.arguments) {
            ("systemctl", ["cat", "skillet-application.service"]) => {
                (0, self.unit.as_bytes().to_vec())
            }
            ("test", ["-f", path]) => {
                self.observed.borrow_mut().push((*path).to_owned());
                (self.file_status, Vec::new())
            }
            _ => panic!("unexpected credential observation"),
        };
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout,
            stderr: Vec::new(),
        })
    }

    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        panic!("credential preflight must not upload files")
    }
}

#[test]
fn credential_preflight_observes_only_effective_declarations() {
    let path = "/etc/credstore.encrypted/skillet/current.cred";
    for (unit, expected) in [
        ("[Service]\n", vec![]),
        ("[Service]\nLoadCredentialEncrypted=\n", vec![]),
        (
            "[Service]\nLoadCredentialEncrypted=old:/outside/old.cred\n\
             # application drop-in\n[Service]\nLoadCredentialEncrypted=\n\
             LoadCredentialEncrypted=current:/etc/credstore.encrypted/skillet/current.cred\n",
            vec![path],
        ),
        (
            "[Service]\nLoadCredentialEncrypted=malformed\n\
             LoadCredentialEncrypted=   \n",
            vec![],
        ),
        (
            "[Service]\nLoadCredentialEncrypted=current:/etc/credstore.encrypted/skillet/current.cred\n\
             LoadCredentialEncrypted=\nLoadCredentialEncrypted=\n",
            vec![],
        ),
        (
            "[Service]\nLoadCredentialEncrypted=current:/etc/credstore.encrypted/skillet/current.cred\n\
             LoadCredentialEncrypted=other:/etc/credstore.encrypted/skillet/other.cred\n",
            vec![path, "/etc/credstore.encrypted/skillet/other.cred"],
        ),
    ] {
        let transport = CredentialTransport {
            unit,
            file_status: 0,
            observed: std::cell::RefCell::default(),
        };
        assert!(runtime::credential_ready(&transport, "skillet-application.service").unwrap());
        assert_eq!(*transport.observed.borrow(), expected);
    }
}

#[test]
fn credential_preflight_preserves_missing_and_failed_observations() {
    for (status, expected) in [(0, Some(true)), (1, Some(false)), (2, None)] {
        let transport = CredentialTransport {
            unit: "[Service]\nLoadCredentialEncrypted=\n\
                   LoadCredentialEncrypted=current:/etc/credstore.encrypted/skillet/current.cred\n",
            file_status: status,
            observed: std::cell::RefCell::default(),
        };
        assert_eq!(
            runtime::credential_ready(&transport, "skillet-application.service").ok(),
            expected
        );
    }
}

#[test]
fn credential_preflight_rejects_invalid_effective_declarations_before_file_checks() {
    for value in ["malformed", "outside:/outside/current.cred"] {
        let unit = format!(
            "[Service]\nLoadCredentialEncrypted=\n\
             LoadCredentialEncrypted=current:/etc/credstore.encrypted/skillet/current.cred\n\
             LoadCredentialEncrypted={value}\n"
        );
        let transport = CredentialTransport {
            unit: &unit,
            file_status: 0,
            observed: std::cell::RefCell::default(),
        };
        assert!(runtime::credential_ready(&transport, "skillet-application.service").is_err());
        assert!(transport.observed.borrow().is_empty());
    }
}

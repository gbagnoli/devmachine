use super::{install, install_set, ActivationPolicy, Deferred};
use crate::{
    transport::{GuestCommand, GuestTransport},
    Error, Result,
};
use std::{
    path::Path,
    process::{Command, Output},
};

type CapturedCall = (String, Vec<String>, Option<Vec<u8>>);

#[derive(Default)]
struct FakeTransport {
    calls: std::sync::Mutex<Vec<CapturedCall>>,
    fail: bool,
    missing_image: bool,
}

impl GuestTransport for FakeTransport {
    fn execute(&self, command: &GuestCommand<'_>, input: Option<&[u8]>) -> Result<Output> {
        self.calls.lock().unwrap().push((
            command.program.to_string(),
            command
                .arguments
                .iter()
                .map(|arg| (*arg).to_string())
                .collect(),
            input.map(<[u8]>::to_vec),
        ));
        let missing_image =
            self.missing_image && command.arguments.get(1) == Some(&"/usr/bin/skillet-clamps");
        Ok(Output {
            status: Command::new(if self.fail || missing_image {
                "false"
            } else {
                "true"
            })
            .status()
            .map_err(Error::Io)?,
            stdout: Vec::new(),
            stderr: if missing_image {
                b"sudo: /usr/bin/skillet-clamps: command not found\n".to_vec()
            } else {
                Vec::new()
            },
        })
    }

    fn upload(&self, _source: &Path, _destination: &str) -> Result<()> {
        Ok(())
    }
}

#[test]
fn sends_payload_only_as_stdin_and_defers_activation_when_requested() {
    let transport = FakeTransport::default();
    install(
        &transport,
        "clamps",
        "cloudflare_acme_token",
        "skillet-caddy-apply.service",
        ActivationPolicy::DeferConsumer,
        b"secret bytes",
    )
    .unwrap();
    let calls = transport.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "/usr/bin/sudo");
    assert_eq!(calls[0].1[1], "/usr/bin/skillet-clamps");
    assert_eq!(calls[0].1.last().map(String::as_str), Some("--no-start"));
    assert_eq!(calls[0].2.as_deref(), Some(b"secret bytes".as_slice()));
    assert!(!calls[0].1.iter().any(|argument| argument == "secret bytes"));
}

#[test]
fn rejects_invalid_names_and_empty_payload_before_transport() {
    let transport = FakeTransport::default();
    for (host, credential, unit, payload) in [
        ("clamps;id", "token", "unit.service", b"secret".as_slice()),
        ("clamps", "token;id", "unit.service", b"secret".as_slice()),
        ("clamps", "token", "unit", b"secret".as_slice()),
        ("clamps", "token", "unit.service", b"".as_slice()),
    ] {
        assert!(install(
            &transport,
            host,
            credential,
            unit,
            ActivationPolicy::StartConsumer,
            payload,
        )
        .is_err());
    }
    assert!(transport.calls.lock().unwrap().is_empty());
}

#[test]
fn credential_set_validates_all_entries_then_sends_one_deferred_batch() {
    let transport = FakeTransport::default();
    install_set(
        &transport,
        "clamps",
        "skillet-caddy-apply.service",
        ActivationPolicy::DeferConsumer,
        &[
            ("caddy_sites", b"sites payload"),
            ("cloudflare_acme_token", b"token payload"),
        ],
    )
    .unwrap();
    let calls = transport.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1.last().map(String::as_str), Some("--no-start"));
    assert!(calls[0].1.iter().any(|arg| arg == "install-batch"));
    assert_eq!(calls[0].1[1], "/usr/bin/skillet-clamps");
    let values: Vec<(String, Vec<u8>)> =
        serde_json::from_slice(calls[0].2.as_deref().unwrap()).unwrap();
    assert_eq!(values[0], ("caddy_sites".into(), b"sites payload".to_vec()));
    assert_eq!(
        values[1],
        ("cloudflare_acme_token".into(), b"token payload".to_vec())
    );
}

#[test]
fn credential_set_rejects_invalid_or_duplicate_entries_before_any_mutation() {
    let transport = FakeTransport::default();
    for credentials in [
        vec![("caddy_sites", b"sites".as_slice()), ("bad;name", b"token")],
        vec![
            ("caddy_sites", b"sites".as_slice()),
            ("caddy_sites", b"again"),
        ],
    ] {
        assert!(install_set(
            &transport,
            "clamps",
            "skillet-caddy-apply.service",
            ActivationPolicy::DeferConsumer,
            &credentials,
        )
        .is_err());
    }
    assert!(transport.calls.lock().unwrap().is_empty());
}

#[test]
fn reports_guest_failure_without_exposing_payload() {
    let transport = FakeTransport {
        fail: true,
        ..FakeTransport::default()
    };
    let error = install(
        &transport,
        "clamps",
        "pihole_web_password",
        "skillet-full-apply.service",
        ActivationPolicy::StartConsumer,
        b"private value",
    )
    .unwrap_err();
    assert!(error.to_string().contains("credential installation"));
    assert!(!error.to_string().contains("private value"));
    assert_eq!(transport.calls.lock().unwrap().len(), 1);
}

#[test]
fn falls_back_to_bootstrap_installer_only_when_the_image_binary_is_missing() {
    let transport = FakeTransport {
        missing_image: true,
        ..FakeTransport::default()
    };
    install(
        &transport,
        "clamps",
        "pihole_web_password",
        "skillet-full-apply.service",
        ActivationPolicy::DeferConsumer,
        b"private value",
    )
    .unwrap();
    let calls = transport.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].1[1], "/usr/bin/skillet-clamps");
    assert_eq!(calls[1].1[1], "/var/usrlocal/bin/skillet-clamps");
    assert_eq!(calls[0].2, calls[1].2);
}

#[test]
fn wave_sends_deferred_credentials_for_multiple_consumers_in_one_call() {
    let transport = FakeTransport::default();
    let wave = Deferred::new(&transport, "clamps");
    for (name, unit) in [
        ("smtp_config", "smtp.service"),
        ("zigbee", "zigbee.service"),
    ] {
        install(
            &wave,
            "clamps",
            name,
            unit,
            ActivationPolicy::DeferConsumer,
            b"test",
        )
        .unwrap();
    }
    assert!(transport.calls.lock().unwrap().is_empty());
    wave.flush().unwrap();
    let calls = transport.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1.last().map(String::as_str), Some("--no-start"));
    let values: Vec<(String, Vec<u8>)> =
        serde_json::from_slice(calls[0].2.as_deref().unwrap()).unwrap();
    assert_eq!(
        values
            .iter()
            .map(|value| value.0.as_str())
            .collect::<Vec<_>>(),
        ["smtp_config", "zigbee"]
    );
}

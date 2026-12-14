use super::{
    create_auth_key, device_record, find_device_by_hostname, form_encode,
    remove_device_for_hostname, status_addresses, wait_for_addresses, OAuthCredentials, SMOKE_TAG,
};

#[test]
fn guest_status_addresses_require_running_backend_and_filter_invalid_values() {
    assert_eq!(
        status_addresses(br#"{"BackendState":"NeedsLogin"}"#).expect("waiting state"),
        std::collections::BTreeSet::<String>::new()
    );
    assert_eq!(
        status_addresses(
            br#"{"BackendState":"Running","Self":{"TailscaleIPs":["100.64.0.10","fd7a:115c:a1e0::10","bad"]}}"#
        )
        .expect("running status"),
        std::collections::BTreeSet::from([
            "100.64.0.10".to_string(),
            "fd7a:115c:a1e0::10".to_string()
        ])
    );
}

#[test]
fn guest_status_addresses_reject_malformed_or_incomplete_running_responses() {
    assert!(status_addresses(b"not json").is_err());
    assert!(status_addresses(br#"{"BackendState":"Running"}"#).is_err());
}

#[test]
fn guest_enrollment_wait_retries_transient_probe_errors_and_empty_status() {
    let mut probes = 0;
    let addresses = wait_for_addresses(
        || {
            probes += 1;
            match probes {
                1 => Err("SSH is not ready"),
                2 => Ok(std::collections::BTreeSet::new()),
                _ => Ok(std::collections::BTreeSet::from(
                    ["100.64.0.10".to_string()],
                )),
            }
        },
        std::time::Duration::from_secs(1),
        std::time::Duration::ZERO,
    )
    .expect("eventually connected");
    assert_eq!(probes, 3);
    assert_eq!(addresses, ["100.64.0.10".to_string()].into());
}

#[test]
fn guest_enrollment_wait_reports_timeout_after_a_final_probe() {
    let probes = std::cell::Cell::new(0);
    let error = wait_for_addresses(
        || {
            probes.set(probes.get() + 1);
            Ok::<_, &str>(std::collections::BTreeSet::new())
        },
        std::time::Duration::ZERO,
        std::time::Duration::ZERO,
    )
    .unwrap_err();
    assert_eq!(probes.get(), 1);
    assert!(error.to_string().contains("enrollment timeout"));
}
use serde_json::json;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

#[test]
fn form_encoding_escapes_oauth_credentials() {
    assert_eq!(form_encode("a b+c/%"), "a%20b%2Bc%2F%25");
}

#[test]
fn device_record_requires_expected_tag_and_identity_fields() {
    let value = json!({
        "id": "node-id",
        "hostname": "clamps-test-smoke",
        "addresses": ["100.64.0.5", "fd7a:115c:a1e0::5"],
        "tags": [SMOKE_TAG]
    });
    let record = device_record(&value, SMOKE_TAG).expect("valid tagged device");
    assert_eq!(record.id, "node-id");
    assert_eq!(record.hostname, "clamps-test-smoke");
    assert_eq!(record.addresses.len(), 2);
    assert!(device_record(&value, "tag:skillet-server").is_none());
}

fn fixture(responses: Vec<(u16, &'static str)>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind HTTP fixture");
    let address = listener.local_addr().expect("fixture address");
    let handle = thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, body) in responses {
            let (mut stream, _) = listener.accept().expect("accept HTTP request");
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .expect("set read timeout");
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            loop {
                let read = stream.read(&mut buffer).expect("read request");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request);
                let Some((headers, payload)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let content_length = headers
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length: ")
                            .and_then(|value| value.parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if payload.len() >= content_length {
                    break;
                }
            }
            requests.push(String::from_utf8_lossy(&request).into_owned());
            let reason = if status == 200 { "OK" } else { "Forbidden" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(response.as_bytes())
                .expect("write response");
        }
        requests
    });
    (format!("http://{address}/api/v2"), handle)
}

#[test]
fn auth_key_requests_use_the_injected_http_endpoint() {
    let (base, server) = fixture(vec![
        (200, r#"{"access_token":"oauth-access"}"#),
        (200, r#"{"key":"tskey-test"}"#),
    ]);
    let credentials =
        OAuthCredentials::with_api_base("client-id".into(), "client-secret".into(), &base)
            .expect("test credentials");
    let issued = create_auth_key(&credentials, SMOKE_TAG, "local fixture").expect("auth key");
    assert_eq!(issued.key, "tskey-test");
    let requests = server.join().expect("fixture thread");
    assert!(requests[0].starts_with("POST /api/v2/oauth/token "));
    assert!(requests[0].contains("client_secret=client-secret"));
    assert!(requests[1].starts_with("POST /api/v2/tailnet/-/keys "));
    assert!(requests[1]
        .to_ascii_lowercase()
        .contains("authorization: bearer oauth-access"));
}

#[test]
fn device_lookup_and_removal_use_the_same_http_client() {
    let (base, server) = fixture(vec![
        (200, r#"{"access_token":"oauth-access"}"#),
        (
            200,
            r#"{"devices":[{"id":"device-1","hostname":"clamps-test-smoke","addresses":["100.64.0.5"],"tags":["tag:skillet-smoke"]}]}"#,
        ),
        (200, r#"{"access_token":"oauth-access"}"#),
        (
            200,
            r#"{"devices":[{"id":"device-1","hostname":"clamps-test-smoke","addresses":["100.64.0.5"],"tags":["tag:skillet-smoke"]}]}"#,
        ),
        (200, "{}"),
    ]);
    let credentials =
        OAuthCredentials::with_api_base("client-id".into(), "client-secret".into(), &base)
            .expect("test credentials");
    let found = find_device_by_hostname(&credentials, "clamps-test-smoke", SMOKE_TAG)
        .expect("device lookup");
    assert_eq!(found.id, "device-1");
    let removed = remove_device_for_hostname(&credentials, "clamps-test-smoke", SMOKE_TAG, None)
        .expect("device removal");
    assert_eq!(removed.expect("removed record").id, "device-1");
    let requests = server.join().expect("fixture thread");
    assert!(requests[1].starts_with("GET /api/v2/tailnet/-/devices "));
    assert!(requests[4].starts_with("DELETE /api/v2/device/device-1 "));
}

#[test]
fn api_errors_keep_status_context() {
    let (base, server) = fixture(vec![(403, r#"{"message":"denied"}"#)]);
    let credentials =
        OAuthCredentials::with_api_base("client-id".into(), "client-secret".into(), &base)
            .expect("test credentials");
    let error = credentials.access_token("auth_keys").unwrap_err();
    assert!(error.to_string().contains("HTTP 403"));
    assert!(error.to_string().contains("denied"));
    server.join().expect("fixture thread");
}

#[test]
fn dashboard_service_creates_once_and_approves_only_the_selected_device() {
    const TOKEN: &str = r#"{"access_token":"sample"}"#;
    const DEVICES: &str = r#"{"devices":[{"id":"dev1","hostname":"donbot","addresses":["100.70.0.2"],"tags":["tag:skillet-server","tag:pihole-home"]}]}"#;
    const DEVICE: &str = r#"{"id":"dev1","hostname":"donbot","addresses":["100.70.0.2"],"tags":["tag:skillet-server","tag:pihole-home"]}"#;
    const SERVICE: &str = r#"{"name":"svc:pihole-home","comment":"skillet:prod:double-pihole:home","tags":["tag:pihole-home"],"ports":["tcp:443"],"addrs":["100.75.0.2","fd7a:115c:a1e0::2"]}"#;
    let mut replies = Vec::new();
    for step in 0..3 {
        replies.extend([(200, TOKEN), (200, TOKEN), (200, DEVICES), (200, DEVICE)]);
        if step == 0 {
            replies.push((404, "{}"));
        }
        replies.push((200, SERVICE));
    }
    replies.extend([
        (200, r#"{"approved":false}"#),
        (200, r#"{"approved":true}"#),
        (200, r#"{"approved":true}"#),
    ]);
    let (base, server) = fixture(replies);
    let oauth = OAuthCredentials::with_api_base("id".into(), "secret".into(), &base).unwrap();
    let addresses = oauth.ensure_dashboard_service("donbot").unwrap();
    assert_eq!(addresses.ipv4.to_string(), "100.75.0.2");
    assert_eq!(oauth.ensure_dashboard_service("donbot").unwrap(), addresses);
    oauth.approve_dashboard_host("donbot").unwrap();
    let calls = server.join().unwrap();
    assert_eq!(
        calls
            .iter()
            .filter(|request| request.starts_with("PUT "))
            .count(),
        1
    );
    assert!(calls.iter().any(|request| request
        .starts_with("POST /api/v2/tailnet/-/services/svc:pihole-home/device/dev1/approved ")));
}

use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

#[test]
fn desired_dns_contains_dual_stack_machine_ui_and_alias_records() {
    let services = vec![skillet_caddy::UiService {
        origin_policy: skillet_caddy::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: "syncthing".to_string(),
        upstream: "syncthing".to_string(),
        transport: skillet_caddy::UpstreamTransport::Bridge,
        port: 8384,
        tailnet_identity: false,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: None,
        aliases: vec!["sync.{host}".to_string()],
    }];
    let sites = skillet_caddy::CaddySites::from_host(
        "clamps",
        &skillet_caddy::UiEnvironment {
            ui_domain: "example.test".to_string(),
            acme_staging: true,
        },
        &services,
    )
    .expect("valid sites");
    let addresses = BTreeSet::from(["100.64.0.2".to_string(), "fd7a:115c:a1e0::2".to_string()]);
    let records = desired_records(&sites.machine_hostname, &addresses, &sites)
        .expect("valid dual-stack records");
    assert!(records.contains(&DesiredRecord {
        name: "clamps.example.test".to_string(),
        record_type: "A".to_string(),
        content: "100.64.0.2".to_string(),
    }));
    assert!(records.contains(&DesiredRecord {
        name: "clamps.example.test".to_string(),
        record_type: "AAAA".to_string(),
        content: "fd7a:115c:a1e0::2".to_string(),
    }));
    assert!(records.contains(&DesiredRecord {
        name: "syncthing.clamps.example.test".to_string(),
        record_type: "CNAME".to_string(),
        content: "clamps.example.test".to_string(),
    }));
    assert!(records.contains(&DesiredRecord {
        name: "sync.clamps.example.test".to_string(),
        record_type: "CNAME".to_string(),
        content: "syncthing.clamps.example.test".to_string(),
    }));
}

#[test]
fn desired_dns_rejects_missing_address_family() {
    let sites = skillet_caddy::CaddySites::from_host(
        "clamps",
        &skillet_caddy::UiEnvironment {
            ui_domain: "example.test".to_string(),
            acme_staging: true,
        },
        &[skillet_caddy::UiService {
            origin_policy: skillet_caddy::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "syncthing".to_string(),
            upstream: "syncthing".to_string(),
            transport: skillet_caddy::UpstreamTransport::Bridge,
            port: 8384,
            tailnet_identity: false,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
            aliases: Vec::new(),
        }],
    )
    .expect("valid sites");
    let addresses = BTreeSet::from(["100.64.0.2".to_string()]);
    assert!(desired_records(&sites.machine_hostname, &addresses, &sites).is_err());
}

#[test]
fn sdk_transport_calls_cloudflare_with_bearer_token() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("client");
        let mut request = [0_u8; 4096];
        let count = stream.read(&mut request).expect("request");
        let request = String::from_utf8_lossy(&request[..count]).to_ascii_lowercase();
        assert!(request.contains("authorization: bearer test-token"));
        assert!(request.contains("/client/v4/zones/0123456789abcdef0123456789abcdef"));
        let body = r#"{"success":true,"errors":[],"messages":[],"result":{"id":"0123456789abcdef0123456789abcdef","name":"example.test","account":{"id":"abcdef0123456789abcdef0123456789"}}}"#;
        write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("response");
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let zone = api
        .zone("test-token", "0123456789abcdef0123456789abcdef")
        .expect("zone request");
    assert_eq!(zone.name, "example.test");
    server.join().expect("server thread");
}

#[test]
fn forbidden_zone_lookup_reports_permission_context_without_zone_id() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("client");
        let _request = read_request(&mut stream);
        let body = r#"{"success":false,"errors":[{"code":9109,"message":"Unauthorized to access requested resource"}],"messages":[],"result":null}"#;
        write!(stream, "HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("response");
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let error = api
        .zone("issuer-token", "0123456789abcdef0123456789abcdef")
        .expect_err("forbidden lookup");
    let diagnostic = format!("{error:#}");
    assert!(diagnostic.contains("reading configured Cloudflare zone"));
    assert!(diagnostic.contains("Zone > Zone > Read"));
    assert!(diagnostic.contains("403"));
    assert!(!diagnostic.contains("issuer-token"));
    assert!(!diagnostic.contains("0123456789abcdef0123456789abcdef"));
    server.join().expect("server thread");
}

#[test]
fn discovers_permission_group_ids_and_creates_scoped_token_through_sdk() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        for (expected_path, body) in [
            (
                "/client/v4/accounts/abcdef0123456789abcdef0123456789/tokens/permission_groups",
                r#"{"success":true,"errors":[],"messages":[],"result":[{"id":"zone-read-id","name":"Zone Read","scopes":["com.cloudflare.api.account.zone"],"is_selectable":true},{"id":"dns-write-id","name":"DNS Write","scopes":["com.cloudflare.api.account.zone"],"is_selectable":true}]}"#,
            ),
            (
                "/client/v4/accounts/abcdef0123456789abcdef0123456789/tokens",
                r#"{"success":true,"errors":[],"messages":[],"result":{"id":"0123456789abcdef0123456789abcdef","value":"child-secret","expires_on":"2026-10-02T00:00:00Z"}}"#,
            ),
        ] {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            assert!(request
                .to_ascii_lowercase()
                .contains("authorization: bearer issuer-token"));
            assert!(request.contains(expected_path));
            if expected_path.ends_with("/tokens") {
                let (_, request_body) = request.split_once("\r\n\r\n").expect("POST body");
                let payload: Value = serde_json::from_str(request_body).expect("JSON payload");
                assert_eq!(
                    payload["policies"][0]["permission_groups"][0]["id"],
                    "zone-read-id"
                );
                assert_eq!(
                    payload["policies"][0]["permission_groups"][1]["id"],
                    "dns-write-id"
                );
                assert_eq!(
                    payload["policies"][0]["resources"]
                        ["com.cloudflare.api.account.zone.0123456789abcdef0123456789abcdef"],
                    "*"
                );
                assert_eq!(payload["name"], "skillet:test:clamps-smoke");
                assert!(payload.get("expires_on").is_some());
            }
            write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("response");
        }
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let token = api
        .create_zone_token(
            "issuer-token",
            "0123456789abcdef0123456789abcdef",
            "abcdef0123456789abcdef0123456789",
            "skillet:test:clamps-smoke",
            Some(Duration::from_mins(30)),
        )
        .expect("scoped token");
    assert_eq!(token.value, "child-secret");
    assert_eq!(token.id, "0123456789abcdef0123456789abcdef");
    server.join().expect("server thread");
}

#[test]
fn lists_and_revokes_tokens_through_account_endpoints() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        for (expected, body) in [
            (
                "GET /client/v4/accounts/abcdef0123456789abcdef0123456789/tokens?",
                r#"{"success":true,"errors":[],"messages":[],"result":[{"id":"0123456789abcdef0123456789abcdef","name":"skillet:test:clamps-smoke"}],"result_info":{"total_pages":1}}"#,
            ),
            (
                "DELETE /client/v4/accounts/abcdef0123456789abcdef0123456789/tokens/0123456789abcdef0123456789abcdef",
                r#"{"success":true,"errors":[],"messages":[],"result":{}}"#,
            ),
        ] {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            assert!(request.starts_with(expected));
            assert!(request
                .to_ascii_lowercase()
                .contains("authorization: bearer issuer-token"));
            write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("response");
        }
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let ids = api
        .token_ids_by_name(
            "issuer-token",
            "abcdef0123456789abcdef0123456789",
            "skillet:test:clamps-smoke",
        )
        .expect("list account tokens");
    assert_eq!(ids, ["0123456789abcdef0123456789abcdef"]);
    api.revoke_token("issuer-token", "abcdef0123456789abcdef0123456789", &ids[0])
        .expect("revoke account token");
    server.join().expect("server thread");
}

#[test]
fn named_token_retry_recovers_and_replaces_a_token_after_ambiguous_creation() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let mut tokens: Vec<Value> = Vec::new();
        let mut post_count = 0;
        for _ in 0..7 {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            let line = request.lines().next().expect("request line");
            let (headers, body) = request.split_once("\r\n\r\n").expect("headers");
            assert!(headers
                .to_ascii_lowercase()
                .contains("authorization: bearer issuer-token"));
            if line.starts_with("GET /client/v4/accounts/") && line.contains("/tokens?") {
                send_json(&mut stream, 200, &json!({"result": tokens}));
            } else if line.starts_with("GET /client/v4/accounts/")
                && line.contains("/tokens/permission_groups?")
            {
                send_json(
                    &mut stream,
                    200,
                    &json!({"result": [
                        {"id":"zone-read-id", "name":"Zone Read", "scopes":["com.cloudflare.api.account.zone"], "is_selectable":true},
                        {"id":"dns-write-id", "name":"DNS Write", "scopes":["com.cloudflare.api.account.zone"], "is_selectable":true}
                    ]}),
                );
            } else if line.starts_with("DELETE /client/v4/accounts/") {
                let id = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|path| path.split('/').next_back())
                    .expect("token ID");
                tokens.retain(|token| token["id"] != id);
                send_json(&mut stream, 200, &json!({"result": {}}));
            } else if line.starts_with("POST /client/v4/accounts/") && line.contains("/tokens ") {
                let payload: Value = serde_json::from_str(body).expect("token payload");
                post_count += 1;
                let id = if post_count == 1 {
                    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                } else {
                    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                };
                tokens.push(json!({"id":id, "name":payload["name"]}));
                if post_count == 1 {
                    // The API committed the token, but the caller saw a failed
                    // response. This models the retry ambiguity.
                    send_json(&mut stream, 500, &json!({"errors":[{"code":1}]}));
                } else {
                    send_json(
                        &mut stream,
                        200,
                        &json!({"result":{"id":id, "value":"replacement-secret"}}),
                    );
                }
            } else {
                panic!("unexpected mock Cloudflare request: {line}");
            }
        }
        assert_eq!(post_count, 2);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0]["id"], "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let account = "abcdef0123456789abcdef0123456789";
    let zone = "0123456789abcdef0123456789abcdef";
    let name = "skillet:production:clamps";

    assert!(api
        .replace_named_zone_token("issuer-token", zone, account, name, None)
        .is_err());
    let retry = api
        .replace_named_zone_token("issuer-token", zone, account, name, None)
        .expect("retry replaces ambiguous first issuance");
    assert_eq!(retry.id, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    assert_eq!(retry.value, "replacement-secret");
    server.join().expect("server thread");
}

#[test]
fn dns_reconcile_retry_does_not_duplicate_a_record_after_lost_create_response() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let mut records = Vec::<Value>::new();
        let mut posts = 0;
        for _ in 0..4 {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            let line = request.lines().next().expect("request line");
            if line.starts_with("GET /client/v4/zones/") {
                send_json(&mut stream, 200, &json!({"result": records}));
            } else if line.starts_with("POST /client/v4/zones/") {
                let (_, body) = request.split_once("\r\n\r\n").expect("POST body");
                let payload: Value = serde_json::from_str(body).expect("record payload");
                posts += 1;
                let id = format!("{posts:032x}");
                let record = json!({
                    "id": id,
                    "name": payload["name"],
                    "type": payload["type"],
                    "content": payload["content"],
                    "comment": payload["comment"]
                });
                records.push(record.clone());
                if posts == 2 {
                    send_json(&mut stream, 500, &json!({"errors":[{"code":1}]}));
                } else {
                    send_json(&mut stream, 200, &json!({"result": record}));
                }
            } else {
                panic!("unexpected mock Cloudflare request: {line}");
            }
        }
        assert_eq!(posts, 2);
        assert_eq!(records.len(), 2);
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let desired = [
        DesiredRecord {
            name: "clamps.example.test".to_string(),
            record_type: "A".to_string(),
            content: "100.64.0.2".to_string(),
        },
        DesiredRecord {
            name: "syncthing.clamps.example.test".to_string(),
            record_type: "CNAME".to_string(),
            content: "clamps.example.test".to_string(),
        },
    ];
    assert!(api
        .reconcile_dns(
            "child-token",
            "0123456789abcdef0123456789abcdef",
            "skillet:test:clamps:smoke",
            "example.test",
            &desired,
        )
        .is_err());
    let reconciled = api
        .reconcile_dns(
            "child-token",
            "0123456789abcdef0123456789abcdef",
            "skillet:test:clamps:smoke",
            "example.test",
            &desired,
        )
        .expect("retry adopts both previously created records");
    assert_eq!(reconciled.records.len(), 2);
    server.join().expect("server thread");
}

#[test]
fn dns_cleanup_retry_finishes_after_a_partial_delete_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let mut records = vec![
            json!({"id":"11111111111111111111111111111111", "name":"clamps.example.test", "type":"A", "content":"100.64.0.2", "comment":"skillet:test:clamps:smoke"}),
            json!({"id":"22222222222222222222222222222222", "name":"syncthing.clamps.example.test", "type":"CNAME", "content":"clamps.example.test", "comment":"skillet:test:clamps:smoke"}),
            json!({"id":"33333333333333333333333333333333", "name":"other.example.test", "type":"A", "content":"192.0.2.4", "comment":"other-owner"}),
        ];
        let mut fail_once = true;
        for _ in 0..5 {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            let line = request.lines().next().expect("request line");
            if line.starts_with("GET /client/v4/zones/") {
                send_json(&mut stream, 200, &json!({"result": records}));
            } else if line.starts_with("DELETE /client/v4/zones/") {
                let id = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|path| path.split('/').next_back())
                    .expect("record ID");
                if id.starts_with('2') && fail_once {
                    fail_once = false;
                    send_json(&mut stream, 500, &json!({"errors":[{"code":1}]}));
                } else {
                    records.retain(|record| record["id"] != id);
                    send_json(&mut stream, 200, &json!({"result": {}}));
                }
            } else {
                panic!("unexpected mock Cloudflare request: {line}");
            }
        }
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["comment"], "other-owner");
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    assert!(api
        .remove_dns_marker(
            "child-token",
            "0123456789abcdef0123456789abcdef",
            "skillet:test:clamps:smoke",
            "example.test",
        )
        .is_err());
    api.remove_dns_marker(
        "child-token",
        "0123456789abcdef0123456789abcdef",
        "skillet:test:clamps:smoke",
        "example.test",
    )
    .expect("retry removes remaining owned record");
    server.join().expect("server thread");
}

#[test]
fn ddns_cleanup_refuses_an_unjournaled_owned_record_before_deleting() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = thread::spawn(move || {
        let records = json!([
            {"id":"11111111111111111111111111111111", "name":"host.example.test", "type":"A", "content":"203.0.113.10", "comment":"skillet-ddns:test:clamps-ddns"},
            {"id":"22222222222222222222222222222222", "name":"host.example.test", "type":"A", "content":"203.0.113.11", "comment":"skillet-ddns:test:clamps-ddns"}
        ]);
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("client");
            let request = read_request(&mut stream);
            assert!(request.starts_with("GET /client/v4/zones/"));
            send_json(&mut stream, 200, &json!({"result": records}));
        }
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let error = api
        .remove_owned_ddns_records(
            "child-token",
            "0123456789abcdef0123456789abcdef",
            "skillet-ddns:test:clamps-ddns",
            &["host.example.test".into()],
            &["11111111111111111111111111111111".into()],
        )
        .expect_err("unrecorded duplicate must prevent cleanup");
    assert!(error.to_string().contains("identity changed"));
    server.join().expect("server thread");
}

fn send_json(stream: &mut std::net::TcpStream, status: u16, value: &Value) {
    let success = (200..300).contains(&status);
    let body = json!({
        "success": success,
        "errors": value.get("errors").cloned().unwrap_or_else(|| json!([])),
        "messages": [],
        "result": value.get("result").cloned().unwrap_or(Value::Null),
        "result_info": value.get("result_info").cloned().unwrap_or(Value::Null)
    })
    .to_string();
    let phrase = if success {
        "OK"
    } else {
        "Internal Server Error"
    };
    write!(stream, "HTTP/1.1 {status} {phrase}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("mock response");
}

fn read_request(stream: &mut std::net::TcpStream) -> String {
    let mut request = Vec::new();
    let mut chunk = [0_u8; 2048];
    loop {
        let count = stream.read(&mut chunk).expect("request bytes");
        request.extend_from_slice(&chunk[..count]);
        let text = String::from_utf8_lossy(&request);
        let Some((headers, body)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let body_length = headers
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|value| value.trim().parse::<usize>().ok())
            })
            .unwrap_or_default();
        if body.len() >= body_length {
            return text.into_owned();
        }
    }
}

#[test]
fn zone_and_token_identifiers_are_validated() {
    assert!(validate_zone_id("0123456789abcdef0123456789abcdef").is_ok());
    assert!(validate_zone_id("example.test").is_err());
    assert!(validate_token_id("0123456789abcdef0123456789abcdef").is_ok());
    assert!(validate_token_id("../token").is_err());
}

#[test]
fn public_records_have_explicit_destinations_and_private_records_keep_tailnet_targets() {
    let profile = skillet_hosts::profile_for_name("donbot").unwrap();
    let sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "custom.ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let tailnet = BTreeSet::from(["100.64.0.1".into(), "fd7a:115c:a1e0::1".into()]);
    assert!(desired_records(&sites.machine_hostname, &tailnet, &sites).is_err());
    for (targets, wanted) in [
        (
            vec!["gateway.example.invalid".into()],
            vec![("CNAME", "gateway.example.invalid")],
        ),
        (
            vec!["8.8.8.8".into(), "2001:4860:4860::8888".into()],
            vec![("CNAME", "public.donbot.example.invalid")],
        ),
    ] {
        let records =
            desired_records_with_public(&sites.machine_hostname, &tailnet, &sites, &targets)
                .unwrap();
        let public = records
            .iter()
            .filter(|record| record.name == "notes.example.invalid")
            .map(|record| (record.record_type.as_str(), record.content.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(public, wanted);
        if targets.iter().any(|target| target == "8.8.8.8") {
            assert!(records
                .iter()
                .any(|record| record.name == "public.donbot.example.invalid"
                    && record.record_type == "A"
                    && record.content == "8.8.8.8"));
            assert!(records
                .iter()
                .any(|record| record.name == "public.donbot.example.invalid"
                    && record.record_type == "AAAA"
                    && record.content == "2001:4860:4860::8888"));
        }
        assert!(records.iter().any(|record| record.name
            == "airtrail.donbot.custom.ui.example.invalid"
            && record.content == sites.machine_hostname));
        assert!(!records
            .iter()
            .any(|record| record.name == "joplin.donbot.custom.ui.example.invalid"));
    }
    for targets in [
        vec![],
        vec!["127.0.0.1".into()],
        vec!["172.25.1.1".into()],
        vec!["100.64.0.1".into()],
        vec!["fd7a:115c:a1e0::1".into()],
        vec!["fe80::1".into()],
        vec!["::ffff:8.8.8.8".into()],
        vec!["notes.example.invalid".into()],
        vec!["public.donbot.example.invalid".into()],
        vec![sites.machine_hostname.clone()],
        vec!["gateway.example.invalid".into(), "8.8.8.8".into()],
    ] {
        assert!(
            desired_records_with_public(&sites.machine_hostname, &tailnet, &sites, &targets)
                .is_err()
        );
    }
}
#[test]
fn donbot_jellyfin_dns_aliases_use_the_public_target_and_private_uis_do_not() {
    let profile = skillet_hosts::profile_for_name("donbot").unwrap();
    let sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let addresses = ["100.64.0.1".to_string(), "fd7a:115c:a1e0::1".to_string()]
        .into_iter()
        .collect();
    let records = super::desired_records_with_public(
        &sites.machine_hostname,
        &addresses,
        &sites,
        &["ingress.example.invalid".into()],
    )
    .unwrap();
    for name in ["notes.example.invalid", "video.example.invalid"] {
        let record = records.iter().find(|record| record.name == name).unwrap();
        assert_eq!(record.record_type, "CNAME");
        assert_eq!(record.content, "ingress.example.invalid");
    }
    assert_eq!(
        records
            .iter()
            .find(|record| record.name == "media.example.invalid")
            .unwrap()
            .content,
        "video.example.invalid"
    );
    assert_eq!(
        records
            .iter()
            .find(|record| record.name == "syncthing.donbot.ui.example.invalid")
            .unwrap()
            .content,
        sites.machine_hostname
    );
}
#[test]
fn lan_destinations_are_explicitly_test_only_and_never_include_tailnet_or_loopback() {
    use crate::provisioning_policy::Environment;
    for address in ["192.168.50.12", "10.20.30.40", "fd42::12"] {
        assert!(public_dns_targets(&[address.into()], Environment::Test).is_ok());
        assert!(public_dns_targets(&[address.into()], Environment::Production).is_err());
    }
    for address in [
        "127.0.0.1",
        "::1",
        "0.0.0.0",
        "169.254.1.2",
        "100.64.0.1",
        "fd7a:115c:a1e0::1",
    ] {
        assert!(
            public_dns_targets(&[address.into()], Environment::Test).is_err(),
            "{address}"
        );
    }
}

#[test]
fn preparation_only_publishes_temporary_names_for_every_public_service() {
    let profile = skillet_hosts::profile_for_name("donbot").unwrap();
    let legacy = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let tailnet = BTreeSet::from(["100.64.0.1".into(), "fd7a:115c:a1e0::1".into()]);
    for mode in [
        skillet_caddy::PublicDnsMode::Prepare,
        skillet_caddy::PublicDnsMode::Active,
        skillet_caddy::PublicDnsMode::Selected(BTreeSet::from([
            "joplin".into(),
            "gokapi-sharing".into(),
        ])),
    ] {
        let sites = legacy.clone().with_public_dns_mode(mode.clone()).unwrap();
        let records = desired_records_for_environment(
            &sites.machine_hostname,
            &tailnet,
            &sites,
            &["172.16.40.25".into()],
            crate::provisioning_policy::Environment::Test,
        )
        .unwrap();
        for label in ["notes", "video", "media", "plex", "send"] {
            assert!(records
                .iter()
                .any(|r| r.name == format!("{label}.donbot.example.invalid")));
            assert_eq!(
                records
                    .iter()
                    .any(|r| r.name == format!("{label}.example.invalid")),
                mode == skillet_caddy::PublicDnsMode::Active
                    || matches!(mode, skillet_caddy::PublicDnsMode::Selected(_))
                        && matches!(label, "notes" | "send")
            );
        }
        assert!(records
            .iter()
            .any(|r| r.name == "syncthing.donbot.ui.example.invalid"));
        let joplin = sites
            .services
            .iter()
            .find(|site| site.name == "joplin")
            .unwrap();
        assert_eq!(
            joplin.hostname,
            if mode == skillet_caddy::PublicDnsMode::Prepare {
                "notes.donbot.example.invalid"
            } else {
                "notes.example.invalid"
            }
        );
        let sharing = sites
            .services
            .iter()
            .find(|site| site.name == "gokapi-sharing")
            .unwrap();
        assert!(sharing.public_routes.is_some());
        assert_eq!(
            skillet_caddy::CaddySites::parse(
                &serde_json::to_string(&sites).unwrap(),
                "donbot",
                &profile.ui_services()
            )
            .unwrap(),
            sites
        );
    }
}

#[test]
fn preparation_refuses_to_delete_already_active_final_dns_before_mutation() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        assert!(read_request(&mut stream).starts_with("GET "));
        send_json(
            &mut stream,
            200,
            &json!({"result":[{
                "id":"11111111111111111111111111111111","type":"CNAME", "name":"video.example.invalid",
                "content":"public.donbot.example.invalid", "comment":"skillet:production:donbot"
            }]}),
        );
    });
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let error = api
        .reconcile_prepared_dns(
            "dummy",
            "0123456789abcdef0123456789abcdef",
            "skillet:production:donbot",
            "example.invalid",
            &[],
            &BTreeSet::from(["video.example.invalid".into()]),
        )
        .unwrap_err();
    assert!(error.to_string().contains("--publish-public-aliases"));
    server.join().unwrap();
}

#[test]
fn dual_access_cutover_rehomes_private_names_before_switching_the_apex() {
    use skillet_caddy::{CaddySites, UiEnvironment};
    let host = skillet_hosts::profile_for_name("donbot").unwrap();
    let sites = CaddySites::from_host_with_zone(
        "donbot",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &host.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let pilot = skillet_caddy::dual_access::DnsInventory::from_sites(
        &sites,
        &["homer", "files", "homeassistant@clamps", "double-pihole"],
    )
    .unwrap();
    let addresses = ["100.64.0.1".into(), "fd7a:115c:a1e0::1".into()].into();
    let records = super::desired_records_with_public(
        &sites.machine_hostname,
        &addresses,
        &sites,
        &["edge.example.invalid".into()],
    )
    .unwrap();
    let (stage, published) =
        super::dual_access_records(&records, &sites, &pilot, &["1.2.3.4".into()]).unwrap();
    let has = |records: &[super::DesiredRecord], name: &str, ty: &str, content: &str| {
        records.iter().any(|record| {
            record.name == name && record.record_type == ty && record.content == content
        })
    };
    let apex = "donbot.ui.example.invalid";
    let tailnet = "tailnet.donbot.ui.example.invalid";
    assert!(has(&published, "pihole.example.invalid", "CNAME", apex));
    assert!(has(
        &published,
        "double-pihole.donbot.ui.example.invalid",
        "CNAME",
        apex
    ));
    assert!(has(&stage, apex, "A", "100.64.0.1"));
    assert!(!stage
        .iter()
        .any(|record| record.name == "home.example.invalid"));
    assert!(has(&stage, tailnet, "AAAA", "fd7a:115c:a1e0::1"));
    assert!(has(&published, apex, "A", "1.2.3.4"));
    assert!(!published
        .iter()
        .any(|record| record.name == apex && record.record_type == "AAAA"));
    for label in [
        "pihole",
        "gokapi",
        "syncthing",
        "syncthing-personal",
        "airtrail",
        "sonarr",
        "radarr",
        "lidarr",
        "prowlarr",
        "sabnzbd",
    ] {
        let name = format!("{label}.{apex}");
        assert!(has(&stage, &name, "CNAME", tailnet));
        assert!(has(&published, &name, "CNAME", tailnet));
    }
    assert!(has(
        &published,
        "ui.donbot.example.invalid",
        "CNAME",
        tailnet
    ));
    for name in [
        "files.example.invalid",
        "files.donbot.ui.example.invalid",
        "homer.donbot.ui.example.invalid",
        "auth.donbot.ui.example.invalid",
        "home.example.invalid",
        "home-bypass.example.invalid",
        "homeassistant.donbot.ui.example.invalid",
    ] {
        assert!(has(&published, name, "CNAME", apex));
    }
    assert!(has(
        &published,
        "notes.example.invalid",
        "CNAME",
        "edge.example.invalid"
    ));
}

#[test]
fn jellyfin_video_alias_can_cut_over_without_publishing_media() {
    let profile = skillet_hosts::profile_for_name("donbot").unwrap();
    let sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap()
    .with_public_dns_mode(skillet_caddy::PublicDnsMode::Selected(
        ["video".into()].into(),
    ))
    .unwrap();
    let addresses = ["100.64.0.1".into(), "fd7a:115c:a1e0::1".into()].into();
    let records = super::desired_records_with_public(
        &sites.machine_hostname,
        &addresses,
        &sites,
        &["edge.example.invalid".into()],
    )
    .unwrap();
    assert!(records
        .iter()
        .any(|row| row.name == "video.example.invalid"));
    assert!(records
        .iter()
        .any(|row| row.name == "media.donbot.example.invalid"));
    assert!(!records
        .iter()
        .any(|row| row.name == "media.example.invalid" || row.name == "www.example.invalid"));
    skillet_caddy::CaddySites::parse(
        &serde_json::to_string(&sites).unwrap(),
        "donbot",
        &profile.ui_services(),
    )
    .unwrap();
}

#[test]
fn recovery_configures_both_origins_with_the_same_access_application() {
    use recovery_tunnel::RecoveryRoute;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        assert!(request.starts_with("GET /client/v4/accounts/account/access/apps?aud=fixture-aud"));
        send_json(
            &mut stream,
            200,
            &json!({"result":[{
                "type":"self_hosted", "aud":"fixture-aud",
                "self_hosted_domains":["control.example.test","kvm.example.test"],
            }]}),
        );
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        assert!(request.starts_with("PUT /client/v4/accounts/account/cfd_tunnel/"));
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        let ingress = body["config"]["ingress"].as_array().unwrap();
        assert_eq!(ingress.len(), 3);
        for (rule, port) in ingress.iter().zip([18080, 15800]) {
            assert_eq!(rule["service"], format!("http://127.0.0.1:{port}"));
            assert_eq!(
                rule["originRequest"]["access"],
                json!({
                    "required": true, "teamName": "fixture-team", "audTag":["fixture-aud"],
                })
            );
        }
        assert_eq!(ingress[2], json!({"service":"http_status:404"}));
        send_json(&mut stream, 200, &json!({"result":{}}));
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        assert!(request.lines().next().unwrap().contains("/token HTTP/"));
        send_json(
            &mut stream,
            200,
            &json!({"result":"fixture-connector-token"}),
        );
    });
    let routes = [
        RecoveryRoute {
            hostname: "control.example.test",
            port: 18080,
        },
        RecoveryRoute {
            hostname: "kvm.example.test",
            port: 15800,
        },
    ];
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    api.verify_recovery_access("management", "account", "fixture-aud", &routes)
        .unwrap();
    let token = api
        .configure_recovery_tunnel(
            "management",
            "account",
            uuid::Uuid::nil(),
            "fixture-team",
            "fixture-aud",
            &routes,
        )
        .unwrap();
    assert_eq!(token, "fixture-connector-token");
    server.join().unwrap();
}

#[test]
fn recovery_dns_refuses_unowned_records_before_publishing_either_hostname() {
    use recovery_tunnel::RecoveryRoute;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        assert!(read_request(&mut stream).starts_with("GET /client/v4/zones/"));
        send_json(
            &mut stream,
            200,
            &json!({"result":[{
                "name":"kvm.example.test", "id":"11111111111111111111111111111111",
                "type":"A", "content":"192.0.2.10"
            }]}),
        );
    });
    let routes = [
        RecoveryRoute {
            hostname: "control.example.test",
            port: 18080,
        },
        RecoveryRoute {
            hostname: "kvm.example.test",
            port: 15800,
        },
    ];
    let api = Cloudflare::with_base(&format!("http://{address}/client/v4/"));
    let error = api
        .publish_recovery_dns(
            "management",
            "0123456789abcdef0123456789abcdef",
            uuid::Uuid::nil(),
            "owned-by-fixture",
            &routes,
        )
        .unwrap_err();
    assert!(error.to_string().contains("refusing to overwrite"));
    server.join().unwrap();
}

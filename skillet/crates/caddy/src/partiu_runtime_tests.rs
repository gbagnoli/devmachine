//! Real Caddy integration for Partiu's shared-account identity and public feed.
use super::*;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

struct Stub {
    server: Arc<tiny_http::Server>,
    address: std::net::SocketAddr,
    tailnet_allowed: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Stub {
    fn new() -> Self {
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let address = server.server_addr().to_ip().unwrap();
        let tailnet_allowed = Arc::new(AtomicBool::new(true));
        let stopped = Arc::new(AtomicBool::new(false));
        let (worker_server, allowed, worker_stopped) =
            (server.clone(), tailnet_allowed.clone(), stopped.clone());
        let worker = std::thread::spawn(move || {
            while !worker_stopped.load(Ordering::SeqCst) {
                let Some(request) = worker_server
                    .recv_timeout(Duration::from_millis(100))
                    .unwrap()
                else {
                    continue;
                };
                let path = request.url();
                let response = if path.starts_with("/oauth2/auth") {
                    let cookie = request
                        .headers()
                        .iter()
                        .find(|header| header.field.equiv("Cookie"))
                        .map_or("", |header| header.value.as_str());
                    match cookie {
                        "session=one" => tiny_http::Response::from_string("")
                            .with_status_code(202)
                            .with_header(
                                tiny_http::Header::from_bytes(
                                    "X-Auth-Request-Email",
                                    "one@example.invalid",
                                )
                                .unwrap(),
                            ),
                        "session=missing" => {
                            tiny_http::Response::from_string("").with_status_code(202)
                        }
                        _ => tiny_http::Response::from_string("").with_status_code(401),
                    }
                } else if path.starts_with("/auth") {
                    if allowed.load(Ordering::SeqCst) {
                        tiny_http::Response::from_string("")
                            .with_status_code(202)
                            .with_header(
                                tiny_http::Header::from_bytes(
                                    "X-Skillet-User",
                                    "two@example.invalid",
                                )
                                .unwrap(),
                            )
                    } else {
                        tiny_http::Response::from_string("").with_status_code(403)
                    }
                } else {
                    let mut headers = BTreeMap::<String, Vec<String>>::new();
                    for header in request.headers() {
                        headers
                            .entry(header.field.as_str().to_string().to_ascii_lowercase())
                            .or_default()
                            .push(header.value.as_str().to_owned());
                    }
                    let body = serde_json::json!({"path": path, "headers": headers}).to_string();
                    tiny_http::Response::from_string(body)
                        .with_status_code(200)
                        .with_header(
                            tiny_http::Header::from_bytes("Content-Type", "application/json")
                                .unwrap(),
                        )
                };
                let _ = request.respond(response);
            }
        });
        Self {
            server,
            address,
            tailnet_allowed,
            stopped,
            worker: Some(worker),
        }
    }
}
impl Drop for Stub {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.server.unblock();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Container(String);
impl Drop for Container {
    fn drop(&mut self) {
        let _ = std::process::Command::new("podman")
            .args(["rm", "--force", &self.0])
            .output();
    }
}

fn start_partiu_caddy(root: &std::path::Path, stub: &Stub) -> (Container, std::net::SocketAddr) {
    let service = UiService {
        origin_policy: OriginPolicy::Equivalent,
        name: "partiu".into(),
        upstream: "partiu".into(),
        transport: UpstreamTransport::Bridge,
        port: 8000,
        aliases: Vec::new(),
        public_names: Vec::new(),
        cache: None,
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: Some(sharing::Declaration {
            names: Vec::new(),
            policy: sharing::Policy::PartiuCalendarV1,
        }),
    };
    let sites = CaddySites::from_host_with_zone(
        "fixture",
        &UiEnvironment {
            ui_domain: "custom.ui.example.invalid".into(),
            acme_staging: true,
        },
        &[service],
        Some("example.invalid"),
    )
    .unwrap();
    let hostname = &sites.services[0].hostname;
    let rendered = sites.render_dual_access(&["partiu"]).unwrap();
    let start = rendered.find(&format!("\n{hostname} {{")).unwrap() + hostname.len() + 3;
    let rest = &rendered[start..];
    let login_hostname = format!("auth.{}", sites.machine_hostname);
    let content = &rest[..rest.find(&format!("\n{login_hostname} {{")).unwrap()];
    let reservation = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reservation.local_addr().unwrap();
    let configuration =
        format!("{{\n admin off\n auto_https off\n}}\nhttp://{address} {{{content}")
            .replace("    tls {\n        resolvers 1.1.1.1 1.0.0.1\n    }\n", "")
            .replace(
                "@dual_tailnet remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48",
                "@dual_tailnet header X-Test-Auth-Provider tailscale",
            )
            .replace(
                "@dual_public not remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48",
                "@dual_public not header X-Test-Auth-Provider tailscale",
            )
            .replace(
                "unix//run/skillet-tailnet-ui/auth.sock",
                &format!("http://{}", stub.address),
            )
            .replace(
                "skillet-oauth2-proxy:4180",
                &format!("http://{}", stub.address),
            )
            .replace("partiu:8000", &stub.address.to_string());
    std::fs::write(root.join("Caddyfile"), configuration).unwrap();
    drop(reservation);
    let container = Container(format!(
        "skillet-partiu-identity-{}-{}",
        std::process::id(),
        root.file_name().unwrap().to_string_lossy()
    ));
    let output = std::process::Command::new("podman")
        .args([
            "run",
            "--detach",
            "--name",
            &container.0,
            "--network=host",
            "--volume",
            &format!("{}:/fixture:z", root.display()),
            "ghcr.io/caddybuilds/caddy-cloudflare:2",
            "caddy",
            "run",
            "--config",
            "/fixture/Caddyfile",
            "--adapter",
            "caddyfile",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (container, address)
}

fn forged_headers(provider: &str, cookie: &str) -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("X-Test-Auth-Provider", provider.parse().unwrap());
    for value in ["attacker-a@example.invalid", "attacker-b@example.invalid"] {
        for name in [
            "X-Skillet-User",
            "X-Partiu-Verified-User",
            "X-Auth-Request-User",
            "X-Auth-Request-Email",
            "X-Forwarded-User",
            "X-Forwarded-Email",
        ] {
            headers.append(name, value.parse().unwrap());
        }
    }
    headers.insert("Cookie", cookie.parse().unwrap());
    headers
}

fn verify_allowed_identities(client: &reqwest::blocking::Client, base: &str) {
    for (provider, cookie, identity) in [
        ("google", "session=one", "one@example.invalid"),
        ("tailscale", "session=unused", "two@example.invalid"),
    ] {
        let response = client
            .get(format!("{base}/dashboard"))
            .headers(forged_headers(provider, cookie))
            .send()
            .unwrap();
        assert_eq!(response.status().as_u16(), 200, "{provider}");
        let body: serde_json::Value = response.json().unwrap();
        for header in ["x-partiu-verified-user", "x-skillet-user"] {
            assert_eq!(body["headers"][header], serde_json::json!([identity]));
        }
    }
}

fn verify_denials(client: &reqwest::blocking::Client, base: &str, stub: &Stub) {
    for (cookie, status) in [("", 401), ("session=missing", 403)] {
        assert_eq!(
            client
                .get(format!("{base}/dashboard"))
                .header("X-Skillet-User", "attacker@example.invalid")
                .header("Cookie", cookie)
                .send()
                .unwrap()
                .status()
                .as_u16(),
            status
        );
    }
    assert_eq!(
        client
            .get(format!("{base}/dashboard"))
            .headers(forged_headers("google", "session=one"))
            .header("Origin", "https://alien.example.invalid")
            .send()
            .unwrap()
            .status()
            .as_u16(),
        403
    );
    stub.tailnet_allowed.store(false, Ordering::SeqCst);
    assert_eq!(
        client
            .get(format!("{base}/dashboard"))
            .header("X-Test-Auth-Provider", "tailscale")
            .send()
            .unwrap()
            .status()
            .as_u16(),
        403
    );
}

fn verify_public_calendar(client: &reqwest::blocking::Client, base: &str) {
    let feed = format!(
        "/api/calendar-feeds/partiu_cal_{}/travel.ics",
        "A".repeat(43)
    );
    let response = client
        .get(format!("{base}{feed}"))
        .header("Cookie", "session=browser-secret")
        .header("Authorization", "Bearer browser-secret")
        .header("X-Skillet-User", "attacker@example.invalid")
        .header("X-Partiu-Verified-User", "attacker@example.invalid")
        .header("X-Auth-Request-User", "attacker@example.invalid")
        .header("X-Auth-Request-Email", "attacker@example.invalid")
        .header("X-Forwarded-User", "attacker@example.invalid")
        .header("X-Forwarded-Email", "attacker@example.invalid")
        .send()
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    let body: serde_json::Value = response.json().unwrap();
    for header in [
        "cookie",
        "authorization",
        "x-auth-request-user",
        "x-auth-request-email",
        "x-forwarded-user",
        "x-forwarded-email",
        "x-skillet-user",
        "x-skillet-peer",
        "x-skillet-tag-scope",
        "x-webauth-user",
        "remote-user",
        "tailscale-user",
        "x-partiu-verified-user",
    ] {
        assert!(body["headers"][header].is_null(), "feed leaked {header}");
    }
    for invalid in [
        format!("{feed}?extra=1"),
        format!(
            "/api/calendar-feeds/partiu_cal_{}/travel.ics",
            "A".repeat(42)
        ),
    ] {
        assert_eq!(
            client
                .get(format!("{base}{invalid}"))
                .send()
                .unwrap()
                .status()
                .as_u16(),
            401,
            "invalid calendar path {invalid}"
        );
    }
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_partiu_identity_replacement_denial_and_calendar_boundary() {
    let root = tempfile::tempdir().unwrap();
    let stub = Stub::new();
    let (container, address) = start_partiu_caddy(root.path(), &stub);
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let base = format!("http://{address}");
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut probe = client.get(format!("{base}/")).send();
    loop {
        let last_result = match probe {
            Ok(response) => {
                let status = response.status().as_u16();
                if status == 401 {
                    break;
                }
                format!("HTTP {status}")
            }
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            let state = std::process::Command::new("podman")
                .args([
                    "inspect",
                    "--format",
                    "{{.State.Status}} exit={{.State.ExitCode}}",
                    &container.0,
                ])
                .output()
                .map_or_else(
                    |error| error.to_string(),
                    |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
                );
            let logs = std::process::Command::new("podman")
                .args(["logs", "--tail", "40", &container.0])
                .output()
                .map_or_else(
                    |error| error.to_string(),
                    |output| String::from_utf8_lossy(&output.stdout).into_owned(),
                );
            panic!("Caddy did not become ready; last request result: {last_result}; container state: {state}; logs: {logs}");
        }
        std::thread::sleep(Duration::from_millis(100));
        probe = client.get(format!("{base}/")).send();
    }
    verify_allowed_identities(&client, &base);
    verify_denials(&client, &base, &stub);
    verify_public_calendar(&client, &base);
}

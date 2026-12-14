//! Exercise the browser bootstrap response through real Caddy, without provider credentials.
use crate::{CaddySites, UiEnvironment, UiService};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

struct HttpStub {
    server: Arc<tiny_http::Server>,
    address: std::net::SocketAddr,
    allowed: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl HttpStub {
    fn new(authorization: bool) -> Self {
        Self::with_scope(authorization, None)
    }

    fn with_scope(authorization: bool, expected_scope: Option<&'static str>) -> Self {
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let address = server.server_addr().to_ip().unwrap();
        let allowed = Arc::new(AtomicBool::new(true));
        let stopped = Arc::new(AtomicBool::new(false));
        let (thread_server, thread_allowed, thread_stopped) =
            (server.clone(), allowed.clone(), stopped.clone());
        let worker = std::thread::spawn(move || {
            while !thread_stopped.load(Ordering::SeqCst) {
                if let Some(request) = thread_server
                    .recv_timeout(Duration::from_millis(100))
                    .unwrap()
                {
                    if !authorization
                        && request.url() == "/api"
                        && request.headers().iter().any(|h| {
                            h.field.equiv("Upgrade")
                                && h.value.as_str().eq_ignore_ascii_case("websocket")
                        })
                    {
                        let response = tiny_http::Response::empty(101).with_header(
                            tiny_http::Header::from_bytes(
                                "Sec-WebSocket-Accept",
                                "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
                            )
                            .unwrap(),
                        );
                        drop(request.upgrade("websocket", response));
                        continue;
                    }
                    let response = if authorization {
                        assert_eq!(request.method(), &tiny_http::Method::Get);
                        assert!(matches!(request.url(), "/auth" | "/auth?"));
                        let scope = request
                            .headers()
                            .iter()
                            .filter(|header| header.field.equiv("X-Skillet-Tag-Scope"))
                            .map(|header| header.value.as_str())
                            .collect::<Vec<_>>();
                        assert!(scope.into_iter().eq(expected_scope));
                        let status = if thread_allowed.load(Ordering::SeqCst) {
                            204
                        } else {
                            403
                        };
                        tiny_http::Response::from_string("").with_status_code(status)
                    } else {
                        tiny_http::Response::from_string(format!(
                            "{} {}",
                            request.method(),
                            request.url()
                        ))
                    };
                    let _ = request.respond(response);
                }
            }
        });
        Self {
            server,
            address,
            allowed,
            stopped,
            worker: Some(worker),
        }
    }
}
impl Drop for HttpStub {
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

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_no_auth_refresh_stays_behind_identity_gate() {
    let temp = tempfile::tempdir().unwrap();
    let stub = HttpStub::new(true);
    let (_container, address) =
        start_caddy(temp.path(), "files", false, "127.0.0.1:9", stub.address);
    let base = format!("http://{address}");
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let response = loop {
        match client
            .get(format!("{base}/api/refresh?initial=1"))
            .header("Authorization", "Bearer expired")
            .send()
        {
            Ok(response) => break response,
            Err(error) => {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Caddy not ready: {error}"
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    };
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(response.headers()["Content-Type"], "application/json");
    assert_eq!(response.headers()["Cache-Control"], "no-store");
    let body: serde_json::Value = response.json().unwrap();
    assert_eq!(body["token"], "skillet-tailnet-authenticated");
    stub.allowed.store(false, Ordering::SeqCst);
    let denied = client
        .get(format!("{base}/api/refresh"))
        .header("X-Skillet-User", "forged@example.invalid")
        .send()
        .unwrap();
    assert_eq!(denied.status().as_u16(), 403);
    assert!(!denied
        .text()
        .unwrap()
        .contains("skillet-tailnet-authenticated"));
    stub.allowed.store(true, Ordering::SeqCst);
    let cross_origin = client
        .get(format!("{base}/api/refresh"))
        .header("Origin", "https://evil.example.invalid")
        .send()
        .unwrap();
    assert_eq!(cross_origin.status().as_u16(), 403);
    for response in [
        client.post(format!("{base}/api/refresh")).send().unwrap(),
        client.get(format!("{base}/api/browse/")).send().unwrap(),
    ] {
        assert_eq!(
            response.status().as_u16(),
            502,
            "non-bootstrap requests must reach the deliberately absent backend"
        );
    }
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_authorizes_empty_queries_and_preserves_backend_uri() {
    let temp = tempfile::tempdir().unwrap();
    let auth = HttpStub::new(true);
    let backend = HttpStub::new(false);
    let (_container, address) = start_caddy(
        temp.path(),
        "files",
        false,
        &backend.address.to_string(),
        auth.address,
    );
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    for path in [
        "/api/browse/",
        "/api/browse/?",
        "/api/browse/?search=",
        "/api/browse/?search=ebooks",
    ] {
        let response = loop {
            match client.get(format!("http://{address}{path}")).send() {
                Ok(response) => break response,
                Err(error) => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Caddy not ready: {error}"
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        };
        assert_eq!(response.status().as_u16(), 200, "{path}");
        assert_eq!(response.text().unwrap(), format!("GET {path}"));
    }
    auth.allowed.store(false, Ordering::SeqCst);
    let denied = client
        .get(format!("http://{address}/api/browse/?"))
        .send()
        .unwrap();
    assert_eq!(denied.status().as_u16(), 403);
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_homeassistant_navigation_retains_identity_and_origin_guards() {
    for with_homer in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let auth = HttpStub::new(true);
        let backend = HttpStub::new(false);
        let (_container, address) = start_caddy(
            temp.path(),
            "homeassistant",
            with_homer,
            &backend.address.to_string(),
            auth.address,
        );
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap();
        let base = format!("http://{address}");
        let path = "/_my_redirect/config_flow_start?domain=hue";
        let navigation = |method, path: &str, mode, destination| {
            client
                .request(method, format!("{base}{path}"))
                .header("Sec-Fetch-Site", "cross-site")
                .header("Sec-Fetch-Mode", mode)
                .header("Sec-Fetch-Dest", destination)
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let response = loop {
            match navigation(reqwest::Method::GET, path, "navigate", "document").send() {
                Ok(response) => break response,
                Err(error) => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Caddy not ready: {error}"
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        };
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(response.text().unwrap(), format!("GET {path}"));
        for (method, path, mode, destination) in [
            (reqwest::Method::POST, path, "navigate", "document"),
            (reqwest::Method::GET, path, "cors", "empty"),
            (reqwest::Method::GET, path, "navigate", "iframe"),
            (reqwest::Method::GET, path, "", ""),
            (reqwest::Method::GET, "/api/config", "navigate", "document"),
            (
                reqwest::Method::GET,
                "/_my_redirect/config_flow_start/extra",
                "navigate",
                "document",
            ),
        ] {
            assert_eq!(
                navigation(method, path, mode, destination)
                    .send()
                    .unwrap()
                    .status()
                    .as_u16(),
                403
            );
        }
        assert_eq!(
            navigation(reqwest::Method::GET, path, "navigate", "document")
                .header("Origin", "https://evil.example.invalid")
                .send()
                .unwrap()
                .status()
                .as_u16(),
            403
        );
        auth.allowed.store(false, Ordering::SeqCst);
        assert_eq!(
            navigation(reqwest::Method::GET, path, "navigate", "document")
                .header("X-Skillet-User", "forged@example.invalid")
                .send()
                .unwrap()
                .status()
                .as_u16(),
            403
        );
    }
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_zigbee_websocket_requires_identity_and_matching_origin() {
    let temp = tempfile::tempdir().unwrap();
    let auth = HttpStub::new(true);
    let backend = HttpStub::new(false);
    let (_container, address) = start_caddy(
        temp.path(),
        "zigbee2mqtt",
        false,
        &backend.address.to_string(),
        auth.address,
    );
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let upgrade = |origin: &str| {
        client
            .get(format!("http://{address}/api"))
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
            .header("Sec-WebSocket-Version", "13")
            .header("Origin", origin)
            .send()
    };
    let origin = "https://zigbee2mqtt.fixture.ui.example.invalid";
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        match upgrade(origin) {
            Ok(response) => {
                assert_eq!(response.status().as_u16(), 101);
                break;
            }
            Err(error) => {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Caddy not ready: {error}"
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    assert_eq!(
        upgrade("https://other.example.invalid")
            .unwrap()
            .status()
            .as_u16(),
        403
    );
    auth.allowed.store(false, Ordering::SeqCst);
    assert_eq!(upgrade(origin).unwrap().status().as_u16(), 403);
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_sets_arr_manager_scope_only_on_declared_routes() {
    let backend = HttpStub::new(false);
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    for (service, scope) in [("sonarr", Some("arr-manager")), ("files", None)] {
        let temp = tempfile::tempdir().unwrap();
        let auth = HttpStub::with_scope(true, scope);
        let (_container, address) = start_caddy(
            temp.path(),
            service,
            false,
            &backend.address.to_string(),
            auth.address,
        );
        let url = format!("http://{address}/api/v3/command?term=test");
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let response = loop {
            match client
                .post(&url)
                .header("X-Skillet-Tag-Scope", "forged")
                .send()
            {
                Ok(response) => break response,
                Err(error) => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Caddy not ready: {error}"
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        };
        assert_eq!(response.status(), 200);
        assert_eq!(response.text().unwrap(), "POST /api/v3/command?term=test");
        assert_eq!(
            client
                .post(&url)
                .header("Origin", "https://foreign.example.invalid")
                .send()
                .unwrap()
                .status(),
            403
        );
        auth.allowed.store(false, Ordering::SeqCst);
        assert_eq!(client.post(&url).send().unwrap().status(), 403);
    }
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
fn real_caddy_double_pihole_enforces_pilot_api_methods_and_paths() {
    let temp = tempfile::tempdir().unwrap();
    let backend = HttpStub::new(false);
    let auth = HttpStub::new(true);
    let (_container, address) = start_caddy(
        temp.path(),
        crate::pihole_dashboard::SERVICE,
        false,
        &backend.address.to_string(),
        auth.address,
    );
    let base = format!("http://{address}");
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let response = loop {
        match client.get(format!("{base}/api1/queries?length=100")).send() {
            Ok(response) => break response,
            Err(error) => {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Caddy not ready: {error}"
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    };
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().unwrap(), "GET /api/queries?length=100");
    for (method, path, status) in [
        (reqwest::Method::POST, "/api1/dns/blocking", 200),
        (reqwest::Method::POST, "/api1/dns/blocking/extra", 403),
        (reqwest::Method::DELETE, "/api1/dns/blocking", 403),
        (reqwest::Method::DELETE, "/api1/network/devices/29", 200),
        (reqwest::Method::DELETE, "/api1/network/devices", 403),
        (reqwest::Method::DELETE, "/api1/network/devices/29/all", 403),
        (reqwest::Method::DELETE, "/api1/clients/29", 403),
        (reqwest::Method::POST, "/api1/domains/allow/exact", 200),
        (
            reqwest::Method::DELETE,
            "/api1/domains/deny/exact/example.invalid",
            200,
        ),
        (reqwest::Method::PATCH, "/api1/config", 403),
        (reqwest::Method::POST, "/api1/action/gravity", 403),
        (
            reqwest::Method::DELETE,
            "/api1/domains/deny/exact/example%2Finvalid",
            403,
        ),
        (reqwest::Method::GET, "/api1/stats/summary-more", 403),
    ] {
        let response = client
            .request(method.clone(), format!("{base}{path}"))
            .send()
            .unwrap();
        assert_eq!(response.status(), status, "{method} {path}");
        if status == 200 {
            assert_eq!(
                response.text().unwrap(),
                format!("{method} /api{}", &path[5..])
            );
        }
    }
    auth.allowed.store(false, Ordering::SeqCst);
    assert_eq!(
        client
            .get(format!("{base}/api1/dns/blocking"))
            .send()
            .unwrap()
            .status(),
        403
    );
}

fn start_caddy(
    root: &Path,
    service: &str,
    with_homer: bool,
    upstream: &str,
    authorization: std::net::SocketAddr,
) -> (Container, std::net::SocketAddr) {
    let (host, rendered) = fixture_sites(service, with_homer);
    // Loopback-only TCP fixtures avoid granting container processes access to
    // host-domain Unix sockets on enforcing hosts. This exercises HTTP guards;
    // production Unix transport and real WhoIs policy have separate acceptance.
    let reservation = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reservation.local_addr().unwrap();
    let site = rendered
        .split(&format!("\n{service}.{host}.ui.example.invalid {{"))
        .nth(1)
        .unwrap()
        .split("\nhomer.fixture.ui.example.invalid {")
        .next()
        .unwrap();
    let configuration = format!("{{\n admin off\n auto_https off\n}}\nhttp://{address} {{{site}")
        .replace("    tls {\n        resolvers 1.1.1.1 1.0.0.1\n    }\n", "")
        .replace(
            "not remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48",
            "not remote_ip 0.0.0.0/0 ::/0",
        )
        .replace(
            "unix//run/skillet-tailnet-ui/auth.sock",
            &format!("http://{authorization}"),
        )
        .replace(
            "reverse_proxy backend:8080",
            &format!("reverse_proxy {upstream}"),
        );
    let configuration = configuration.replace(
        "reverse_proxy pihole:8088",
        &format!("reverse_proxy {upstream}"),
    );
    std::fs::write(root.join("Caddyfile"), configuration).unwrap();
    drop(reservation);
    let container = Container(format!(
        "skillet-refresh-{}-{}",
        std::process::id(),
        root.file_name().unwrap().to_string_lossy()
    ));
    let volume = format!("{}:/fixture:z", root.display());
    let output = std::process::Command::new("podman")
        .args([
            "run",
            "--detach",
            "--name",
            &container.0,
            "--network=host",
            "--volume",
            &volume,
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
    assert!(address.ip().is_loopback());
    (container, address)
}

fn fixture_sites(service: &str, with_homer: bool) -> (&'static str, String) {
    let is_pihole = service == crate::pihole_dashboard::SERVICE;
    let host = if is_pihole { "donbot" } else { "fixture" };
    let mut services = vec![UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: service.into(),
        upstream: "backend".into(),
        transport: crate::UpstreamTransport::Bridge,
        port: 8080,
        aliases: Vec::new(),
        tailnet_identity: true,
        anonymous_token_refresh: service == "files",
        cross_site_get_paths: Vec::new(),
        sharing: None,
    }];
    if is_pihole {
        let mut pihole = services[0].clone();
        pihole.name = "pihole".into();
        pihole.upstream = "pihole".into();
        pihole.port = 8088;
        services.insert(0, pihole);
    }
    if with_homer {
        let mut homer = services[0].clone();
        homer.name = "homer".into();
        homer.anonymous_token_refresh = false;
        services.push(homer);
    }
    let mut sites = CaddySites::from_host(
        host,
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    if service == "sonarr" {
        sites.enable_arr_manager(&[service]).unwrap();
    }
    if is_pihole {
        sites
            .select_pihole_dashboard(crate::pihole_dashboard::Role::Dashboard)
            .unwrap();
    }
    (host, sites.render())
}

use super::{CaddySites, SiteAccess, UiEnvironment, UiService};
use skillet_core::{
    system::PodmanSecretResource,
    test_utils::{MockFiles, MockSystem},
};
use std::sync::atomic::Ordering;

fn syncthing_only() -> Vec<UiService> {
    vec![UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: "syncthing".to_string(),
        upstream: "syncthing".to_string(),
        transport: crate::UpstreamTransport::Bridge,
        port: 8384,
        tailnet_identity: false,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: None,
        aliases: Vec::new(),
    }]
}

fn identity_service(
    name: &str,
    upstream: &str,
    transport: crate::UpstreamTransport,
    port: u16,
) -> UiService {
    UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: name.into(),
        upstream: upstream.into(),
        transport,
        port,
        aliases: Vec::new(),
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: None,
    }
}

#[test]
fn applying_unchanged_caddy_sites_preserves_the_container() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    system
        .ensure_podman_secret("cloudflare_acme_token", "dummy-token")
        .unwrap();
    let mut sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "test.example.invalid".to_string(),
            acme_staging: true,
        },
        &syncthing_only(),
    )
    .unwrap();
    sites.services[0].access = SiteAccess::Public;
    super::apply(&system, &files, &sites, "joey").unwrap();
    let initial_restart_count = system.restart_count.load(Ordering::SeqCst);
    let initial_config = files
        .files
        .lock()
        .unwrap()
        .get("/etc/containers/systemd/caddy.container")
        .cloned()
        .unwrap();
    let initial_config_text = String::from_utf8_lossy(&initial_config);
    assert!(initial_config_text.contains("Volume=/etc/skillet/caddy:/etc/caddy:ro,Z"));
    assert!(files
        .files
        .lock()
        .unwrap()
        .contains_key("/etc/skillet/caddy/Caddyfile"));
    assert!(!files
        .files
        .lock()
        .unwrap()
        .contains_key("/etc/skillet/tailnet-ui.nft"));

    super::apply(&system, &files, &sites, "joey").unwrap();

    assert_eq!(
        system.restart_count.load(Ordering::SeqCst),
        initial_restart_count
    );
    assert_eq!(
        files
            .files
            .lock()
            .unwrap()
            .get("/etc/containers/systemd/caddy.container"),
        Some(&initial_config)
    );
}

#[test]
fn derives_a_single_non_clamps_service_hostname_for_either_environment() {
    let services = syncthing_only();
    for (domain, staging) in [
        ("test.example.invalid", true),
        ("prod.example.invalid", false),
    ] {
        let sites = CaddySites::from_host(
            "joey",
            &UiEnvironment {
                ui_domain: domain.to_string(),
                acme_staging: staging,
            },
            &services,
        )
        .unwrap();
        assert_eq!(sites.services.len(), 1);
        assert_eq!(
            sites.services[0].hostname,
            format!("syncthing.joey.{domain}")
        );
        assert_eq!(sites.acme_staging, staging);
    }
}

#[test]
fn renders_each_declared_service_with_tailnet_filter_and_container_dns() {
    let services = vec![
        UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "pihole".to_string(),
            upstream: "pihole".to_string(),
            transport: crate::UpstreamTransport::Bridge,
            port: 8088,
            tailnet_identity: false,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
            aliases: Vec::new(),
        },
        syncthing_only().remove(0),
    ];
    let sites = CaddySites::from_host(
        "clamps",
        &UiEnvironment {
            ui_domain: "private.example.invalid".to_string(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    let rendered = sites.render();
    assert!(rendered.contains("pihole.clamps.private.example.invalid"));
    assert!(rendered.contains("syncthing.clamps.private.example.invalid"));
    assert!(rendered.contains("reverse_proxy pihole:8088"));
    assert!(rendered.contains("reverse_proxy syncthing:8384"));
    assert!(rendered
        .contains("respond @outside_tailnet \"Access denied by Skillet tailnet policy\" 403"));
    assert!(
        rendered.find("respond @outside_tailnet").unwrap()
            < rendered.find("reverse_proxy pihole:8088").unwrap()
    );
    assert_eq!(
        rendered
            .matches("respond @outside_tailnet \"Access denied by Skillet tailnet policy\" 403")
            .count(),
        2
    );
    assert!(rendered.contains("https://acme-staging-v02.api.letsencrypt.org/directory"));
}

#[test]
fn homer_origins_can_read_pihole_and_homeassistant_apis_and_shared_assets() {
    let services = vec![
        UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "pihole".into(),
            upstream: "pihole".into(),
            transport: crate::UpstreamTransport::Bridge,
            port: 8088,
            aliases: Vec::new(),
            tailnet_identity: true,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
        },
        UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "homeassistant".into(),
            upstream: "homeassistant".into(),
            transport: crate::UpstreamTransport::Bridge,
            port: 8123,
            aliases: Vec::new(),
            tailnet_identity: true,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
        },
        UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "homer".into(),
            upstream: "homer".into(),
            transport: crate::UpstreamTransport::Bridge,
            port: 8080,
            aliases: vec!["dashboard.{host}".into()],
            tailnet_identity: true,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
        },
    ];
    let sites = CaddySites::from_host(
        "clamps",
        &UiEnvironment {
            ui_domain: "private.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    let rendered = sites.render();

    for origin in [
        "https://homer.clamps.private.example.invalid",
        "https://dashboard.clamps.private.example.invalid",
    ] {
        assert!(rendered.contains(&format!("Origin \"{origin}\"")));
        assert!(rendered.contains(&format!("Access-Control-Allow-Origin \"{origin}\"")));
    }
    assert!(rendered.contains("header_up Host pi.hole"));
    assert!(rendered.contains("header_up Origin http://pi.hole"));
    assert!(rendered.contains("@homer_pihole_api {\n            method GET\n            path /pihole-api/api/stats/summary /pihole-api/api/dns/blocking\n        }"));
    assert!(rendered.contains("uri strip_prefix /pihole-api"));
    assert!(rendered.contains("reverse_proxy pihole:8088"));
    assert!(rendered.contains("Access-Control-Allow-Methods \"GET, POST, OPTIONS\""));
    assert!(rendered.contains("Access-Control-Allow-Methods \"GET, OPTIONS\""));
    assert!(
        rendered.contains("header_up Origin https://homeassistant.clamps.private.example.invalid")
    );
    assert!(rendered
        .contains("@homer_preflight method OPTIONS\n        respond @homer_preflight \"\" 204"));
    let source_gate = rendered.find("@outside_tailnet").unwrap();
    let origin_gate = rendered.find("respond @cross_origin 403").unwrap();
    let preflight = rendered.find("respond @homer_preflight").unwrap();
    let auth_gate = rendered
        .find("forward_auth unix//run/skillet-tailnet-ui/auth.sock")
        .unwrap();
    assert!(
        source_gate < origin_gate && origin_gate < preflight && preflight < auth_gate,
        "empty preflight must pass source/origin checks before auth, and real requests must still be authorized"
    );
    assert!(rendered.contains("respond @cross_origin 403"));
    assert!(rendered.contains("respond @cross_site 403"));
}

#[test]
fn guest_payload_must_match_the_callers_declared_services() {
    let services = syncthing_only();
    let expected = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "test.example.invalid".to_string(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    let payload = serde_json::to_string(&expected).unwrap();
    assert_eq!(
        CaddySites::parse(&payload, "joey", &services).unwrap(),
        expected
    );
    assert!(CaddySites::parse(&payload, "clamps", &services).is_err());
    assert!(CaddySites::parse(&payload, "joey", &[]).is_err());
}

#[test]
fn rejects_domain_injection_duplicates_and_empty_service_sets() {
    for domain in [
        "https://example.invalid",
        "example.invalid/path",
        "example.invalid:443",
        "bad..invalid",
        "bad\n.invalid",
    ] {
        assert!(super::validate_domain(domain).is_err());
    }
    let duplicate = vec![syncthing_only()[0].clone(), syncthing_only()[0].clone()];
    assert!(CaddySites::from_host(
        "host",
        &UiEnvironment {
            ui_domain: "example.invalid".to_string(),
            acme_staging: false
        },
        &duplicate
    )
    .is_err());
    assert!(CaddySites::from_host(
        "host",
        &UiEnvironment {
            ui_domain: "example.invalid".to_string(),
            acme_staging: false
        },
        &[]
    )
    .is_err());
    assert!(super::validate_domain_in_zone("ui.other.invalid", "example.invalid").is_err());
    assert!(super::validate_domain_in_zone("ui.example.invalid", "example.invalid").is_ok());
}

#[test]
fn renders_declared_aliases_and_rejects_conflicting_names() {
    let services = vec![UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: "syncthing".to_string(),
        upstream: "syncthing".to_string(),
        transport: crate::UpstreamTransport::Bridge,
        port: 8384,
        tailnet_identity: false,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: None,
        aliases: vec!["sync".to_string(), "sync.{host}".to_string()],
    }];
    let sites = CaddySites::from_host(
        "clamps",
        &UiEnvironment {
            ui_domain: "test.example.invalid".to_string(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    assert_eq!(sites.machine_hostname, "clamps.test.example.invalid");
    assert_eq!(
        sites.services[0].aliases,
        vec![
            "sync.test.example.invalid",
            "sync.clamps.test.example.invalid",
        ]
    );
    let rendered = sites.render();
    assert!(rendered.contains("sync.test.example.invalid {"));
    assert!(rendered.contains("sync.clamps.test.example.invalid {"));
    assert_eq!(rendered.matches("reverse_proxy syncthing:8384").count(), 3);
    assert_eq!(rendered.matches("resolvers 1.1.1.1 1.0.0.1").count(), 3);

    for alias in ["", ".sync", "sync.", "*.sync", "bad{host}", "clamps"] {
        let invalid = vec![UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            tailnet_identity: false,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
            aliases: vec![alias.to_string()],
            ..services[0].clone()
        }];
        assert!(CaddySites::from_host(
            "clamps",
            &UiEnvironment {
                ui_domain: "test.example.invalid".to_string(),
                acme_staging: true,
            },
            &invalid,
        )
        .is_err());
    }
}
#[test]
fn relative_ui_domain_defaults_and_always_appends_zone() {
    assert_eq!(
        super::resolve_ui_domain("example.com", None).expect("default"),
        "ui.example.com"
    );
    assert_eq!(
        super::resolve_ui_domain("example.com", Some("ui.whatever")).expect("relative prefix"),
        "ui.whatever.example.com"
    );
    assert_eq!(
        super::resolve_ui_domain("example.com", Some(" ui ")).expect("trimmed prefix"),
        "ui.example.com"
    );
    assert_eq!(
        super::resolve_ui_domain("example.com", Some("other.example.com"))
            .expect("all values are relative"),
        "other.example.com.example.com"
    );
    assert_eq!(
        super::resolve_ui_domain("example.test", None).expect("other environment"),
        "ui.example.test"
    );
}

#[test]
fn relative_ui_domain_rejects_invalid_prefixes_and_total_length() {
    for prefix in [
        "",
        " ",
        ".ui",
        "ui.",
        "ui..private",
        "https://ui",
        "ui:443",
        "ui/path",
        "ui space",
        "*",
        "{host}",
        "-ui",
        "ui-",
    ] {
        assert!(super::resolve_ui_domain("example.com", Some(prefix)).is_err());
    }
    assert!(super::resolve_ui_domain("invalid", None).is_err());
    let label = "a".repeat(63);
    let too_long = format!("{label}.{label}.{label}.{label}");
    assert!(super::resolve_ui_domain("example.com", Some(&too_long)).is_err());
}

#[test]
fn file_ui_is_gated_before_proxy_and_cannot_disable_declared_identity() {
    let services = vec![UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        public_names: Vec::new(),
        cache: None,
        name: "files".into(),
        upstream: "mikochi".into(),
        transport: crate::UpstreamTransport::Bridge,
        port: 8080,
        aliases: vec!["browse.{host}".into()],
        tailnet_identity: true,
        anonymous_token_refresh: true,
        cross_site_get_paths: Vec::new(),
        sharing: None,
    }];
    let mut sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    sites.tailnet_users = vec!["alice@example.invalid".into()];
    let config = sites.render();
    assert!(config.contains("files.joey.ui.example.invalid"));
    assert_eq!(
        config
            .matches("forward_auth unix//run/skillet-tailnet-ui/auth.sock")
            .count(),
        2
    );
    assert!(config.find("forward_auth").unwrap() < config.find("reverse_proxy mikochi").unwrap());
    assert!(config.contains("header_up X-Skillet-Peer {http.request.remote}"));
    assert_eq!(config.matches("uri /auth?\n").count(), 2);
    assert!(!config.contains("uri /auth\n"));
    assert!(config.contains("request_header -X-Skillet-User"));
    assert!(config.contains("respond @cross_origin 403"));
    assert!(
        config.find("forward_auth").unwrap() < config.find("respond @anonymous_refresh").unwrap()
    );
    assert!(config.contains("method GET\n            path /api/refresh"));
    assert!(config.contains("Cache-Control no-store"));
    let mut unsafe_services = services.clone();
    unsafe_services[0].tailnet_identity = false;
    assert!(CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true
        },
        &unsafe_services
    )
    .is_err());
    let encoded = serde_json::to_string(&sites).unwrap();
    assert_eq!(
        CaddySites::parse(&encoded, "joey", &services).unwrap(),
        sites
    );
    sites.services[0].tailnet_identity = false;
    assert!(CaddySites::parse(&serde_json::to_string(&sites).unwrap(), "joey", &services).is_err());
}

#[test]
fn declared_pdf_view_path_only_relaxes_cross_site_get_guard() {
    let mut service = identity_service(
        "files",
        "filebrowser",
        crate::UpstreamTransport::Bridge,
        8080,
    );
    service.cross_site_get_paths = vec!["/api/resources/view".into()];
    let services = vec![service.clone()];
    let sites = CaddySites::from_host(
        "clamps",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    assert_eq!(sites.version, 9);
    let rendered = sites.render();
    let own_origin = "https://files.clamps.ui.example.invalid";
    assert!(rendered.contains(&format!(
        "{{http.request.method}} == \"GET\" && {{http.request.uri.path}} == \"/api/resources/view\" && ({{http.request.header.Origin}} == \"\" || {{http.request.header.Origin}} == \"{own_origin}\")"
    )));
    assert!(rendered.contains(
        "@cross_origin expression `{http.request.header.Origin} != \"\" && {http.request.header.Origin} != \"https://files.clamps.ui.example.invalid\"`"
    ));
    assert!(rendered.contains("respond @cross_site 403"));
    assert!(rendered.contains("forward_auth unix//run/skillet-tailnet-ui/auth.sock"));
    assert!(
        rendered.find("respond @cross_origin 403").unwrap()
            < rendered.find("respond @cross_site 403").unwrap()
    );
    assert!(
        rendered.find("respond @cross_site 403").unwrap()
            < rendered
                .find("forward_auth unix//run/skillet-tailnet-ui/auth.sock")
                .unwrap()
    );

    let payload = serde_json::to_string(&sites).unwrap();
    assert_eq!(
        CaddySites::parse(&payload, "clamps", &services).unwrap(),
        sites
    );

    for invalid_path in ["/", "//api/view", "/api/*", "/api/../view", "/api/view?x"] {
        let mut invalid = service.clone();
        invalid.cross_site_get_paths = vec![invalid_path.into()];
        assert!(CaddySites::from_host(
            "clamps",
            &UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: true,
            },
            &[invalid],
        )
        .is_err());
    }
    service.tailnet_identity = false;
    assert!(CaddySites::from_host(
        "clamps",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &[service],
    )
    .is_err());
}

#[test]
fn identity_caddy_has_only_the_authorization_socket_and_a_private_backend() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    system
        .ensure_podman_secret("cloudflare_acme_token", "dummy-token")
        .unwrap();
    let mut sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &[UiService {
            origin_policy: crate::OriginPolicy::Equivalent,
            public_names: Vec::new(),
            cache: None,
            name: "files".into(),
            upstream: "mikochi".into(),
            transport: crate::UpstreamTransport::Bridge,
            port: 8080,
            aliases: Vec::new(),
            tailnet_identity: true,
            anonymous_token_refresh: false,
            cross_site_get_paths: Vec::new(),
            sharing: None,
        }],
    )
    .unwrap();
    sites.tailnet_users = vec!["alice@example.invalid".into()];
    super::apply(&system, &files, &sites, "joey").unwrap();
    let records = files.files.lock().unwrap();
    let quadlet = String::from_utf8_lossy(&records["/etc/containers/systemd/caddy.container"]);
    assert!(quadlet.contains("Network=joey-files.network"));
    assert!(quadlet.contains("Volume=/run/skillet-tailnet-ui:/run/skillet-tailnet-ui:ro,z"));
    assert!(quadlet.contains("ExecStartPre=/usr/sbin/nft -f /etc/skillet/tailnet-ui.nft"));
    assert!(quadlet.contains("ExecStopPost=/usr/sbin/nft destroy table inet skillet_tailnet_ui"));
    assert!(!quadlet.contains("skillet-tailscale"));
    let filter = String::from_utf8_lossy(&records["/etc/skillet/tailnet-ui.nft"]);
    assert_eq!(filter, include_str!("auth/tailnet-ui.nft"));
    assert!(filter
        .starts_with("destroy table inet skillet_tailnet_ui\ntable inet skillet_tailnet_ui {\n"));
    assert!(filter.contains("iifname \"tailscale0\" ct direction original ct status dnat tcp dport { 80, 443 } ct original proto-dst { 80, 443 } meta mark & 0x00ff0000 == 0x00040000 jump preserve_peer"));
    assert!(filter.contains("ip saddr 100.64.0.0/10 ct original ip daddr 100.64.0.0/10 counter meta mark set meta mark & 0xfffbffff"));
    assert!(filter.contains("ip6 saddr fd7a:115c:a1e0::/48 ct original ip6 daddr fd7a:115c:a1e0::/48 counter meta mark set meta mark & 0xfffbffff"));
    let network = String::from_utf8_lossy(&records["/etc/containers/systemd/joey-files.network"]);
    assert!(network.contains("Internal=false"));
    assert!(network.contains("Options=isolate=strict"));
    let restarts = system.restart_count.load(Ordering::SeqCst);
    drop(records);
    super::apply(&system, &files, &sites, "joey").unwrap();
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
}

#[test]
fn tailnet_only_site_preserves_peer_without_starting_identity_broker() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    system
        .ensure_podman_secret("cloudflare_acme_token", "dummy-token")
        .unwrap();
    let sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &syncthing_only(),
    )
    .unwrap();
    assert!(!sites.needs_identity_gate());
    super::apply(&system, &files, &sites, "joey").unwrap();
    let records = files.files.lock().unwrap();
    let quadlet = String::from_utf8_lossy(&records["/etc/containers/systemd/caddy.container"]);
    assert!(quadlet.contains("ExecStartPre=/usr/sbin/nft -f /etc/skillet/tailnet-ui.nft"));
    assert!(quadlet.contains("ExecStopPost=/usr/sbin/nft destroy table inet skillet_tailnet_ui"));
    assert!(!quadlet.contains("Requires=skillet-tailnet-ui.service"));
    assert!(records.contains_key("/etc/skillet/tailnet-ui.nft"));
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
#[allow(clippy::too_many_lines)] // Multiple independent routes share a real consumer fixture.
fn generated_identity_caddyfile_validates_with_the_real_consumer() {
    let temp = tempfile::tempdir().unwrap();
    let sites = CaddySites::from_host_with_zone(
        "clamps",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &[
            super::public_tests::public_service(),
            sharing_fixture_service(),
            identity_service("pihole", "pihole", crate::UpstreamTransport::Bridge, 8088),
            identity_service(
                "homeassistant",
                "homeassistant",
                crate::UpstreamTransport::HostLoopback,
                8123,
            ),
            identity_service("homer", "homer", crate::UpstreamTransport::Bridge, 8080),
            UiService {
                origin_policy: crate::OriginPolicy::Equivalent,
                public_names: Vec::new(),
                cache: None,
                name: "files".into(),
                upstream: "mikochi".into(),
                transport: crate::UpstreamTransport::Bridge,
                port: 8080,
                aliases: Vec::new(),
                tailnet_identity: true,
                anonymous_token_refresh: true,
                cross_site_get_paths: vec!["/api/resources/view".into()],
                sharing: None,
            },
            UiService {
                origin_policy: crate::OriginPolicy::Equivalent,
                public_names: Vec::new(),
                cache: None,
                name: "syncthing".into(),
                upstream: "syncthing".into(),
                transport: crate::UpstreamTransport::Bridge,
                port: 8384,
                aliases: vec!["sync.{host}".into()],
                tailnet_identity: true,
                anonymous_token_refresh: false,
                cross_site_get_paths: Vec::new(),
                sharing: None,
            },
        ],
        Some("example.invalid"),
    )
    .unwrap();
    let path = temp.path().join("Caddyfile");
    std::fs::write(&path, sites.render()).unwrap();
    let volume = format!("{}:/etc/caddy/Caddyfile:ro,z", path.display());
    let output = std::process::Command::new("podman")
        .args([
            "run",
            "--rm",
            "--network",
            "none",
            "--volume",
            &volume,
            "--env",
            "CF_API_TOKEN=0000000000000000000000000000000000000000",
            "ghcr.io/caddybuilds/caddy-cloudflare:2",
            "caddy",
            "validate",
            "--config",
            "/etc/caddy/Caddyfile",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let adapted = std::process::Command::new("podman")
        .args([
            "run",
            "--rm",
            "--network",
            "none",
            "--volume",
            &volume,
            "ghcr.io/caddybuilds/caddy-cloudflare:2",
            "caddy",
            "adapt",
            "--config",
            "/etc/caddy/Caddyfile",
            "--adapter",
            "caddyfile",
        ])
        .output()
        .unwrap();
    assert!(
        adapted.status.success(),
        "{}",
        String::from_utf8_lossy(&adapted.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&adapted.stdout).unwrap();
    // Six identity-gated sites, plus public Joplin and the dashboard API proxy.
    // Gokapi adds one protected admin proxy and two public sharing branches.
    assert_identity_query_rewrites(&json, 8, 11);
}

fn assert_identity_query_rewrites(
    json: &serde_json::Value,
    identity_routes: usize,
    application_routes: usize,
) {
    let mut nodes = vec![json];
    let mut auth_count = 0;
    let mut application_count = 0;
    while let Some(node) = nodes.pop() {
        match node {
            serde_json::Value::Object(fields) => {
                if fields.get("handler").and_then(serde_json::Value::as_str)
                    == Some("reverse_proxy")
                {
                    if let Some(rewrite) = fields.get("rewrite") {
                        assert_eq!(rewrite["method"], "GET");
                        assert!(matches!(
                            rewrite["uri"].as_str(),
                            Some("/auth?" | "/auth/ha-mcp?")
                        ));
                        auth_count += 1;
                    } else {
                        application_count += 1;
                    }
                }
                nodes.extend(fields.values());
            }
            serde_json::Value::Array(items) => nodes.extend(items),
            _ => {}
        }
    }
    assert_eq!(
        auth_count, identity_routes,
        "every identity route must clear its auth query"
    );
    assert_eq!(
        application_count, application_routes,
        "application requests must retain their original URI"
    );
}

#[test]
fn host_loopback_routes_are_versioned_private_and_do_not_join_backend_bridges() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    system
        .ensure_podman_secret("cloudflare_acme_token", "dummy")
        .unwrap();
    let mut services = syncthing_only();
    services[0].name = "homeassistant".into();
    services[0].port = 8123;
    services[0].tailnet_identity = true;
    services[0].transport = crate::UpstreamTransport::HostLoopback;
    let sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    assert_eq!(sites.version, 4);
    let rendered = sites.render();
    assert!(rendered.contains("reverse_proxy unix//run/skillet-ui-host/homeassistant.sock"));
    assert!(rendered.find("forward_auth").unwrap() < rendered.find("reverse_proxy").unwrap());
    let mut old = sites.clone();
    old.version = 3;
    assert!(CaddySites::parse(&serde_json::to_string(&old).unwrap(), "joey", &services).is_err());
    super::apply(&system, &files, &sites, "joey").unwrap();
    let data = files.files.lock().unwrap();
    let quadlet = String::from_utf8_lossy(&data["/etc/containers/systemd/caddy.container"]);
    assert!(quadlet.contains("Requires=skillet-ui-host-homeassistant.service"));
    assert!(quadlet.contains("Volume=/run/skillet-ui-host:/run/skillet-ui-host:ro,z"));
    assert!(!quadlet.contains("Network=joey-homeassistant.network"));
    let policy =
        String::from_utf8_lossy(&data["/etc/systemd/system/skillet-ui-host-policy.service"]);
    assert!(policy.contains("After=skillet-tailnet-ui-policy.service\n"));
    assert!(policy.contains("Requires=skillet-tailnet-ui-policy.service\n"));
    assert!(!policy.contains("Requires=skillet-tailnet-ui.service"));
    drop(data);
    services[0].tailnet_identity = false;
    assert!(CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true
        },
        &services
    )
    .is_err());
}

#[test]
fn retained_bridge_payload_without_transport_remains_compatible() {
    let services = syncthing_only();
    let sites = CaddySites::from_host(
        "joey",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
    )
    .unwrap();
    let mut payload = serde_json::to_value(&sites).unwrap();
    payload["services"][0]
        .as_object_mut()
        .unwrap()
        .remove("transport");
    assert!(CaddySites::parse(&payload.to_string(), "joey", &services).is_ok());
}

fn sharing_fixture_service() -> UiService {
    let mut service = identity_service("gokapi", "gokapi", crate::UpstreamTransport::Bridge, 53842);
    service.sharing = Some(crate::sharing::Declaration {
        names: vec!["send".into()],
        policy: crate::sharing::Policy::Gokapi224,
    });
    service
}

#[test]
fn machine_mcp_scope_exists_only_on_homeassistant_and_preserves_native_auth() {
    for name in ["homeassistant", "syncthing", "files"] {
        let mut services = syncthing_only();
        services[0].name = name.into();
        services[0].tailnet_identity = true;
        let sites = CaddySites::from_host(
            "fixture",
            &UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: true,
            },
            &services,
        )
        .unwrap();
        let rendered = sites.render();
        assert_eq!(
            rendered.contains("uri /auth/ha-mcp?"),
            name == "homeassistant"
        );
        if name == "homeassistant" {
            assert!(rendered.contains("@ha_mcp path /api/mcp\n"));
            assert!(rendered.contains("@human_ui not path /api/mcp\n"));
            assert!(rendered.contains("forward_auth @human_ui"));
        }
        assert!(!rendered.contains("header_up Authorization"));
        assert!(!rendered.contains("request_header -Authorization"));
    }
}

#[test]
fn dual_access_apply_isolates_oauth_and_keeps_secrets_out_of_quadlets() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    system
        .ensure_podman_secret("cloudflare_acme_token", "fixture-token")
        .unwrap();
    let mut sites = CaddySites::from_host(
        "fixture",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &[identity_service(
            "syncthing",
            "syncthing",
            crate::UpstreamTransport::Bridge,
            8384,
        )],
    )
    .unwrap();
    sites.tailnet_users = vec!["test@example.invalid".into()];
    let google = super::dual_access::GoogleCredentials::parse(
        &serde_json::json!({
            "client_id": "test.apps.googleusercontent.com",
            "client_secret": "fixture-private-secret",
            "cookie_secret": "A".repeat(43)
        })
        .to_string(),
    )
    .unwrap();
    sites.google_oauth = Some(google);
    let payload = serde_json::to_string(&sites).unwrap();
    let declaration = identity_service(
        "syncthing",
        "syncthing",
        crate::UpstreamTransport::Bridge,
        8384,
    );
    let sites = CaddySites::parse(&payload, "fixture", &[declaration]).unwrap();
    assert!(!format!("{sites:?}").contains("fixture-private-secret"));
    super::apply_dual_access(
        &system,
        &files,
        &sites,
        "fixture",
        &["syncthing"],
        sites.google_oauth.as_ref().unwrap(),
    )
    .unwrap();
    let state = files.files.lock().unwrap();
    let proxy =
        String::from_utf8_lossy(&state["/etc/containers/systemd/skillet-oauth2-proxy.container"]);
    let caddy = String::from_utf8_lossy(&state["/etc/containers/systemd/caddy.container"]);
    assert!(proxy.contains("Network=fixture-oauth.network"));
    assert!(caddy.contains("Network=fixture-oauth.network"));
    assert!(caddy.contains("Wants=skillet-oauth2-proxy.service"));
    assert!(proxy
        .lines()
        .any(|line| line == "Image=quay.io/oauth2-proxy/oauth2-proxy:latest"));
    assert!(!proxy.contains("AutoUpdate=registry"));
    assert!(!proxy.contains("Pull=always"));
    assert!(
        proxy.contains("Secret=ui_google_client_secret,type=env,target=OAUTH2_PROXY_CLIENT_SECRET")
    );
    assert!(!proxy.contains("PublishPort="));
    assert!(!proxy.contains("fixture-private-secret"));
    assert!(!caddy.contains("ui_google_client_secret"));
}

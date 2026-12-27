use super::*;
#[test]
fn declaration_adds_separate_public_site_and_preserves_private_authentication() {
    let mut service = crate::UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        name: "gokapi".into(),
        upstream: "gokapi".into(),
        port: 53842,
        transport: UpstreamTransport::Bridge,
        aliases: vec![],
        public_names: vec![],
        cache: None,
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: Some(Declaration {
            names: vec!["send".into()],
            policy: Policy::Gokapi224,
        }),
    };
    let environment = crate::UiEnvironment {
        ui_domain: "ui.example.invalid".into(),
        acme_staging: true,
    };
    let sites = crate::CaddySites::from_host_with_zone(
        "fixture",
        &environment,
        &[service.clone()],
        Some("example.invalid"),
    )
    .unwrap();
    assert_eq!(sites.version, 8);
    assert_eq!(sites.services[0].access, SiteAccess::Tailnet);
    assert!(sites.services[0].tailnet_identity);
    assert_eq!(sites.services[1].hostname, "send.example.invalid");
    assert_eq!(sites.services[1].access, SiteAccess::Public);
    assert!(!sites.services[1].tailnet_identity);
    assert_eq!(sites.services[1].upstream, sites.services[0].upstream);
    let rendered = sites.render();
    assert!(rendered.contains("redir @presigned_download https://gokapi.fixture.ui.example.invalid/downloadPresigned?{http.request.uri.query} 302"));
    assert!(rendered.contains("matches('^key=[A-Za-z0-9]{60}$')"));
    let public = rendered.split("send.example.invalid {").nth(1).unwrap();
    assert!(public.contains("header @presigned_download Cache-Control no-store"));
    assert!(!public
        .lines()
        .any(|line| line.contains("/downloadPresigned") && line.contains("/downloadFile")));
    let payload = serde_json::to_string(&sites).unwrap();
    crate::CaddySites::parse(&payload, "fixture", &[service.clone()]).unwrap();
    let mut forged = sites.clone();
    forged.services[1].public_routes = None;
    assert!(crate::CaddySites::parse(
        &serde_json::to_string(&forged).unwrap(),
        "fixture",
        &[service.clone()]
    )
    .is_err());
    service.tailnet_identity = false;
    assert!(crate::CaddySites::from_host_with_zone(
        "fixture",
        &environment,
        &[service],
        Some("example.invalid")
    )
    .is_err());
}

#[test]
fn retained_private_payload_does_not_implicitly_enable_new_public_sharing() {
    let declaration = UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        name: "gokapi".into(),
        upstream: "gokapi".into(),
        port: 53842,
        transport: UpstreamTransport::Bridge,
        aliases: vec![],
        public_names: vec![],
        cache: None,
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: Vec::new(),
        sharing: Some(Declaration {
            names: vec!["send".into()],
            policy: Policy::Gokapi224,
        }),
    };
    let environment = crate::UiEnvironment {
        ui_domain: "ui.example.invalid".into(),
        acme_staging: true,
    };
    let mut retained = crate::CaddySites::from_host_with_zone(
        "fixture",
        &environment,
        std::slice::from_ref(&declaration),
        Some("example.invalid"),
    )
    .unwrap();
    retained.version = 7;
    retained.services.pop();
    let parsed = crate::CaddySites::parse(
        &serde_json::to_string(&retained).unwrap(),
        "fixture",
        &[declaration],
    )
    .unwrap();
    assert_eq!(parsed.services.len(), 1);
    assert!(parsed.services[0].tailnet_identity);
    assert_eq!(parsed.services[0].access, SiteAccess::Tailnet);
}

#[test]
fn partiu_feed_is_versioned_same_origin_and_precedes_identity_policy() {
    let service = UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        name: "partiu".into(),
        upstream: "partiu".into(),
        port: 8000,
        transport: UpstreamTransport::Bridge,
        aliases: vec![],
        public_names: vec![],
        cache: None,
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: vec![],
        sharing: Some(Declaration {
            names: vec![],
            policy: Policy::PartiuCalendarV1,
        }),
    };
    let env = crate::UiEnvironment {
        ui_domain: "ui.example.invalid".into(),
        acme_staging: true,
    };
    let sites = crate::CaddySites::from_host_with_zone(
        "fixture",
        &env,
        std::slice::from_ref(&service),
        Some("example.invalid"),
    )
    .unwrap();
    assert_eq!(sites.version, PARTIU_PAYLOAD_VERSION);
    assert_eq!(sites.services.len(), 1);
    let parsed = crate::CaddySites::parse(
        &serde_json::to_string(&sites).unwrap(),
        "fixture",
        std::slice::from_ref(&service),
    )
    .unwrap();
    assert!(parsed.services[0].tailnet_identity);
    assert_eq!(parsed.services[0].access, SiteAccess::Tailnet);
    let rendered = parsed.render();
    assert!(rendered.contains("method GET HEAD"));
    assert!(rendered.contains("partiu_cal_[A-Za-z0-9_-]{43}/travel[.]ics$"));
    assert!(rendered.contains("header_up -Cookie"));
    assert!(rendered.contains("header_up -X-Forwarded-Email"));
    for identity_header in [
        "X-Partiu-Verified-User",
        "X-Skillet-User",
        "X-Skillet-Peer",
        "X-Skillet-Tag-Scope",
        "X-Webauth-User",
        "Remote-User",
        "Tailscale-User",
        "X-Auth-Request-User",
        "X-Auth-Request-Email",
        "X-Forwarded-Email",
    ] {
        assert!(rendered.contains(&format!("header_up -{identity_header}")));
    }
    assert!(
        rendered.find("handle @partiu_calendar").unwrap() < rendered.find("forward_auth").unwrap()
    );
    assert!(rendered.contains("request_header -X-Partiu-Verified-User"));
    assert!(rendered.contains("@partiu_identity_missing"));
    assert!(rendered
        .contains("request_header X-Partiu-Verified-User {http.request.header.X-Skillet-User}"));
    assert!(rendered.contains("request delete"));
    let mut old = parsed;
    old.version = 10;
    assert!(crate::CaddySites::parse(
        &serde_json::to_string(&old).unwrap(),
        "fixture",
        std::slice::from_ref(&service)
    )
    .is_err());
    let mut existing = service.clone();
    existing.name = "files".into();
    existing.sharing = None;
    let old = crate::CaddySites::from_host_with_zone(
        "fixture",
        &env,
        std::slice::from_ref(&existing),
        Some("example.invalid"),
    )
    .unwrap();
    let retained = crate::CaddySites::parse(
        &serde_json::to_string(&old).unwrap(),
        "fixture",
        &[existing, service],
    )
    .unwrap();
    assert_eq!(retained.services.len(), 1);
}

#[test]
#[ignore = "requires Podman and the Caddy container image"]
#[allow(clippy::too_many_lines)]
fn real_partiu_feed_matcher_rejects_nearby_requests() {
    use std::{process::Command, time::Duration};
    struct Container(String);
    impl Drop for Container {
        fn drop(&mut self) {
            let _ = Command::new("podman").args(["rm", "-f", &self.0]).output();
        }
    }
    let root = tempfile::tempdir().unwrap();
    let service = UiService {
        origin_policy: crate::OriginPolicy::Equivalent,
        name: "partiu".into(),
        upstream: "partiu".into(),
        port: 8081,
        transport: UpstreamTransport::Bridge,
        aliases: vec![],
        public_names: vec![],
        cache: None,
        tailnet_identity: true,
        anonymous_token_refresh: false,
        cross_site_get_paths: vec![],
        sharing: Some(Declaration {
            names: vec![],
            policy: Policy::PartiuCalendarV1,
        }),
    };
    let env = crate::UiEnvironment {
        ui_domain: "ui.example.invalid".into(),
        acme_staging: true,
    };
    let mut sites = crate::CaddySites::from_host_with_zone(
        "fixture",
        &env,
        &[service],
        Some("example.invalid"),
    )
    .unwrap();
    sites.services[0].upstream = "127.0.0.1".into();
    let site = &sites.services[0];
    let route = render_same_origin(site, &site.hostname);
    let config = format!(
        r#"http://:8080 {{
        route {{
{route}
            respond "authentication required" 403
        }}
    }}
    http://127.0.0.1:8081 {{
        @credential expression `{{http.request.header.Cookie}} != "" || {{http.request.header.Authorization}} != "" || {{http.request.header.X-Auth-Request-User}} != ""`
        respond @credential 418
        respond "calendar" 200
    }}
"#
    );
    let path = root.path().join("Caddyfile");
    std::fs::write(&path, config).unwrap();
    let name = format!(
        "skillet-partiu-caddy-{}-{}",
        std::process::id(),
        root.path().file_name().unwrap().to_string_lossy()
    );
    let owner = Container(name);
    let run = Command::new("podman")
        .args([
            "run",
            "-d",
            "--name",
            &owner.0,
            "-p",
            "127.0.0.1::8080",
            "-v",
            &format!("{}:/etc/caddy/Caddyfile:ro,z", path.display()),
            "ghcr.io/caddybuilds/caddy-cloudflare:2",
            "caddy",
            "run",
            "--config",
            "/etc/caddy/Caddyfile",
            "--adapter",
            "caddyfile",
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let port = Command::new("podman")
        .args(["port", &owner.0, "8080/tcp"])
        .output()
        .unwrap();
    assert!(port.status.success());
    let address = String::from_utf8(port.stdout).unwrap();
    let base = format!("http://{}", address.trim());
    let token = "A".repeat(43);
    let path = format!("/api/calendar-feeds/partiu_cal_{token}/travel.ics");
    let status = |method: &str, target: &str| {
        let response = Command::new("curl")
            .args([
                "-s",
                "--max-time",
                "3",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                "--request",
                method,
                "--request-target",
                target,
                "-H",
                "Cookie: session=fixture",
                "-H",
                "Authorization: Bearer fixture",
                "-H",
                "X-Auth-Request-User: fixture",
                &base,
            ])
            .output()
            .unwrap();
        String::from_utf8(response.stdout).unwrap()
    };
    for _ in 0..30 {
        if status("GET", &path) == "200" {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(status("GET", &path), "200");
    assert_eq!(status("HEAD", &path), "200");
    for target in [
        format!("{path}?"),
        format!("{path}?x=1"),
        format!("{path}/extra"),
        path.replace("travel.ics", "travel%2eics"),
        path.replace("partiu_cal_", "partiu%5fcal_"),
        "/api/calendar-subscriptions".into(),
    ] {
        assert_eq!(status("GET", &target), "403");
    }
    assert_eq!(status("POST", &path), "403");
}

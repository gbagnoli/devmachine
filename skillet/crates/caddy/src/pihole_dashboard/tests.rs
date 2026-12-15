use super::*;
use crate::{CaddySites, UiEnvironment, UiService, UpstreamTransport};

fn ui(name: &str, port: u16) -> UiService {
    UiService {
        name: name.into(),
        upstream: name.into(),
        port,
        transport: UpstreamTransport::Bridge,
        aliases: Vec::new(),
        public_names: Vec::new(),
        tailnet_identity: true,
        anonymous_token_refresh: false,
        origin_policy: crate::OriginPolicy::Equivalent,
        cross_site_get_paths: Vec::new(),
        cache: None,
        sharing: None,
    }
}

fn sites(host: &str, role: Role) -> CaddySites {
    let mut services = vec![ui("pihole", 8088)];
    if role == Role::Dashboard {
        services.push(ui(SERVICE, PORT));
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
    let original = serde_json::to_value(&sites).unwrap();
    sites.select_pihole_dashboard(role).unwrap();
    assert_eq!(serde_json::to_value(&sites).unwrap(), original);
    sites
}

#[test]
fn selects_private_dashboard_and_peers_without_changing_the_wire_format() {
    let dashboard = sites("donbot", Role::Dashboard);
    let rendered = dashboard.render();
    let (_, route) = rendered
        .split_once("\ndouble-pihole.donbot.ui.example.invalid {")
        .unwrap();
    assert!(route.find("uri /auth?").unwrap() < route.find("handle /api1/*").unwrap());
    assert!(route.contains("reverse_proxy pihole:8088"));
    assert!(route.contains("header_up Host pi.hole"));
    assert!(route.contains("header_up Origin http://pi.hole"));
    assert!(route.contains("https://pihole.clamps.ui.example.invalid"));
    assert!(route.contains("https://pihole.joey.ui.example.invalid"));
    for role in [
        Role::Receiver {
            dashboard: "donbot",
        },
        Role::Disabled,
    ] {
        let rendered = sites("clamps", role).render();
        assert_eq!(
            rendered.contains("uri /auth/pihole-peer/donbot?"),
            role != Role::Disabled,
        );
        assert!(!rendered.contains("double-pihole.clamps"));
    }
}

fn replica(host: &str) -> CaddySites {
    let mut replica = sites(host, Role::Dashboard);
    replica.acme_staging = false;
    replica.version = 14;
    replica.dashboard_vips = Some(ServiceAddresses {
        ipv4: "100.64.0.1".parse().unwrap(),
        ipv6: "fd7a:115c:a1e0::1".parse().unwrap(),
    });
    replica
}

#[test]
fn replica_serves_shared_hostname_and_uses_its_local_slot() {
    for (host, slot) in [("clamps", "/api2"), ("joey", "/api3")] {
        let replica = replica(host);
        crate::validate_payload_version(&replica).unwrap();
        let rendered = replica.render();
        assert!(rendered.contains("uri /auth/pihole-peer/home-members?"));
        let shared = rendered
            .split_once("\ndouble-pihole.donbot.ui.example.invalid {")
            .unwrap()
            .1;
        let local = shared.split_once(&format!("handle {slot}/*")).unwrap().1;
        let local = local.split("handle /api").next().unwrap();
        assert!(local.contains("reverse_proxy pihole:8088"));
        assert!(shared.find("uri /auth?").unwrap() < shared.find("handle /api1/*").unwrap());
    }
}

fn short_name_replica(host: &str) -> CaddySites {
    let mut sites = replica(host);
    sites.zone_domain = Some("example.invalid".into());
    sites.version = 15;
    sites
}

#[test]
fn short_dashboard_name_has_tailnet_auth_on_every_replica() {
    for host in ["donbot", "clamps", "joey"] {
        let sites = short_name_replica(host);
        let rendered = sites.render();
        let short = rendered.split_once("\npihole.example.invalid {").unwrap().1;
        assert!(short.find("uri /auth?").unwrap() < short.find("handle /api1/*").unwrap());
        assert_eq!(
            short.contains(
                "redir @dashboard_public https://double-pihole.donbot.ui.example.invalid{uri} 308"
            ),
            host == "donbot",
        );
        assert_eq!(rendered.matches("\npihole.example.invalid {").count(), 1);
    }
}

fn private_name_replica(host: &str) -> CaddySites {
    let mut sites = short_name_replica(host);
    sites.version = 16;
    sites
}

#[test]
fn private_service_name_uses_tailnet_auth_on_every_replica() {
    for host in ["donbot", "clamps", "joey"] {
        let sites = private_name_replica(host);
        let rendered = sites.render();
        let private = rendered
            .split_once("\npihole-home.ui.example.invalid {")
            .unwrap()
            .1;
        assert!(private.find("uri /auth?").unwrap() < private.find("handle /api1/*").unwrap());
        assert!(!private.contains("dashboard_public"));
        assert!(!rendered.contains("\npihole.example.invalid {"));
        if host != "donbot" {
            crate::validate_payload_version(&sites).unwrap();
            assert!(!rendered.contains("\ndouble-pihole.donbot.ui.example.invalid {"));
        }
    }
}

#[test]
#[ignore = "requires Podman and the real Caddy and dashboard images"]
fn generated_pilot_configs_pass_the_real_consumers() {
    let temp = tempfile::tempdir().unwrap();
    let caddyfile = temp.path().join("Caddyfile");
    let nginx = temp.path().join("nginx");
    std::fs::create_dir(&nginx).unwrap();
    std::fs::write(nginx.join("default.conf"), nginx_config()).unwrap();
    let nginx_volume = format!("{}:/etc/nginx/conf.d:ro,z", nginx.display());
    validate(&["--volume", &nginx_volume, IMAGE, "nginx", "-t"]);
    let caddy_volume = format!("{}:/etc/caddy/Caddyfile:ro,z", caddyfile.display());
    for sites in [
        sites("donbot", Role::Dashboard),
        sites(
            "clamps",
            Role::Receiver {
                dashboard: "donbot",
            },
        ),
        replica("clamps"),
        short_name_replica("joey"),
        short_name_replica("donbot"),
        private_name_replica("clamps"),
        private_name_replica("joey"),
        private_name_replica("donbot"),
    ] {
        std::fs::write(&caddyfile, sites.render()).unwrap();
        validate(&[
            "--volume",
            &caddy_volume,
            "--env",
            "CF_API_TOKEN=0000000000000000000000000000000000000000",
            "ghcr.io/caddybuilds/caddy-cloudflare:2",
            "caddy",
            "validate",
            "--config",
            "/etc/caddy/Caddyfile",
        ]);
    }
}

fn validate(args: &[&str]) {
    let output = std::process::Command::new("podman")
        .args(["run", "--rm", "--network", "none"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn dashboard_service_requires_versioned_production_addresses_and_dual_access() {
    let services = [ui("pihole", 8088), ui(SERVICE, PORT)];
    let mut sites = CaddySites::from_host_with_zone(
        "donbot",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: false,
        },
        &services,
        Some("example.invalid"),
    )
    .unwrap();
    sites.tailnet_users = vec!["test@example.invalid".into()];
    sites.google_oauth = Some(crate::dual_access::GoogleCredentials::parse(
        &serde_json::json!({"client_id":"test.apps.googleusercontent.com","client_secret":"fixture-private-secret","cookie_secret":"A".repeat(43)}).to_string()
    ).unwrap());
    let parse = |sites: &CaddySites| {
        CaddySites::parse(&serde_json::to_string(sites).unwrap(), "donbot", &services)
    };
    assert!(parse(&sites).is_ok());
    let addresses = ServiceAddresses {
        ipv4: "100.70.0.5".parse().unwrap(),
        ipv6: "fd7a:115c:a1e0::5".parse().unwrap(),
    };
    sites.dashboard_vips = Some(addresses);
    assert!(parse(&sites).is_err());
    sites.version = 13;
    let mut deployed = parse(&sites).unwrap();
    deployed.select_pihole_dashboard(Role::Dashboard).unwrap();
    let config = deployed.render_dual_access(&[SERVICE]).unwrap();
    assert!(config.contains("pihole.example.invalid {"));
    assert!(config.contains("redir https://double-pihole.donbot.ui.example.invalid{uri} 308"));
    let dashboard = config
        .split_once("\ndouble-pihole.donbot.ui.example.invalid {")
        .unwrap()
        .1;
    assert!(
        dashboard.find("forward_auth @dual_tailnet").unwrap()
            < dashboard.find("handle /api1/").unwrap()
    );
    assert!(
        dashboard.find("reverse_proxy @dual_public").unwrap()
            < dashboard.find("handle /api1/").unwrap()
    );
    sites.version = 15;
    let mut deployed = parse(&sites).unwrap();
    deployed.select_pihole_dashboard(Role::Dashboard).unwrap();
    let config = deployed.render_dual_access(&[SERVICE]).unwrap();
    assert_eq!(config.matches("\npihole.example.invalid {").count(), 1);
    assert!(config.contains(
        "redir @dashboard_public https://double-pihole.donbot.ui.example.invalid{uri} 308"
    ));
    assert!(!config.contains("redir https://double-pihole.donbot.ui.example.invalid{uri} 308"));
    sites.version = 16;
    let mut deployed = parse(&sites).unwrap();
    deployed.select_pihole_dashboard(Role::Dashboard).unwrap();
    let config = deployed.render_dual_access(&[SERVICE]).unwrap();
    assert!(config.contains("redir https://double-pihole.donbot.ui.example.invalid{uri} 308"));
    assert!(config.contains("\npihole-home.ui.example.invalid {"));
    assert!(!config.contains("dashboard_public"));
    assert!(service_filter(addresses).contains("tcp dport 443 accept"));
    assert!(service_unit(addresses).contains("--service=svc:pihole-home --tun"));
    sites.acme_staging = true;
    assert!(parse(&sites).is_err());
    sites.acme_staging = false;
    sites.dashboard_vips.as_mut().unwrap().ipv4 = "192.0.2.1".parse().unwrap();
    assert!(parse(&sites).is_err());
    sites.dashboard_vips = None;
    assert!(parse(&sites).is_err());
}

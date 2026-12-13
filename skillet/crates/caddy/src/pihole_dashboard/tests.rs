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
    for (host, role) in [
        ("donbot", Role::Dashboard),
        (
            "clamps",
            Role::Receiver {
                dashboard: "donbot",
            },
        ),
    ] {
        std::fs::write(&caddyfile, sites(host, role).render()).unwrap();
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

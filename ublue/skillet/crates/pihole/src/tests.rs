use crate::{apply, PiholeUser};
use skillet_core::{
    system::PodmanSecretResource,
    test_utils::{MockFiles, MockSystem},
};
use skillet_podman::{QuadletSecret, SecretTarget};
use std::path::Path;

#[test]
fn pihole_uses_dual_stack_dns_network_and_registry_updates() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    files.record_btrfs_mount(std::path::Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(
        std::path::Path::new("/var/lib/data"),
        "/dev/test",
        "/data",
        "btrfs",
    );
    system
        .ensure_podman_secret("pihole_web_password", "dummy")
        .unwrap();

    apply(
        &system,
        &files,
        &PiholeUser {
            uid: None,
            gid: None,
            name: "pihole".to_string(),
            group_name: "pihole".to_string(),
        },
        crate::WebAuthentication::Password(vec![QuadletSecret {
            secret_name: "pihole_web_password".to_string(),
            target: SecretTarget::File {
                target_path: "/run/secrets/pihole_web_password".to_string(),
                mode: Some("0400".to_string()),
                uid: None,
                gid: None,
            },
        }]),
        "clamps".to_string(),
        crate::DnsExposure::AllInterfaces,
    )
    .unwrap();

    let generated = files.files.lock().unwrap();
    let quadlet = String::from_utf8_lossy(
        generated
            .get("/etc/containers/systemd/pihole.container")
            .unwrap(),
    );
    for directive in [
        "AutoUpdate=registry",
        "ContainerName=pihole",
        "Network=clamps.network",
        "Environment=FTLCONF_dns_listeningMode=ALL",
        "Environment=FTLCONF_webserver_port=8088o,[::]:8088o",
        "Environment=TZ=Europe/Madrid",
        "PublishPort=53:53/tcp",
        "PublishPort=53:53/udp",
    ] {
        assert!(
            quadlet.contains(directive),
            "missing Quadlet directive: {directive}"
        );
    }
    assert!(!quadlet.contains("Pod="));
}

#[test]
fn tailnet_only_dns_requires_filtering_before_container_start() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    apply(
        &system,
        &files,
        &PiholeUser {
            uid: None,
            gid: None,
            name: "pihole".into(),
            group_name: "pihole".into(),
        },
        crate::WebAuthentication::TailnetProxy,
        "fixture-pihole".into(),
        crate::DnsExposure::TailnetOnly,
    )
    .unwrap();
    let state = files.files.lock().unwrap();
    let unit = std::str::from_utf8(&state["/etc/containers/systemd/pihole.container"]).unwrap();
    let rules = std::str::from_utf8(&state["/etc/skillet/pihole-dns-ingress.nft"]).unwrap();
    assert!(unit.contains("Requires=skillet-pihole-dns-ingress.service"));
    assert!(unit.contains("After=skillet-pihole-dns-ingress.service"));
    assert!(rules.contains("hook prerouting priority -110"));
    assert!(rules.contains(r#"iifname "podman*" return"#));
    assert!(rules.contains(r#"iifname != { "lo", "tailscale0" } fib daddr type local meta l4proto { tcp, udp } th dport 53 drop"#));
}

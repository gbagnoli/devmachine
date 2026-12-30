use super::*;
use skillet_core::test_utils::{MockFiles, MockSystem};
use std::sync::atomic::Ordering;

#[test]
fn reboot_opt_in_controls_the_tag_and_removes_stale_or_conflicting_values() {
    let source = json!({"version":1,"api_key":"00000000000000000000000000000000","site":"datadoghq.com","tags":["env:prod","ucore-kexec","ucore-kexec:false"]}).to_string();
    for enabled in [false, true] {
        let rendered = Input::parse(&source)
            .unwrap()
            .render_with_reboot(enabled)
            .unwrap();
        let tags = Input::parse(&rendered).unwrap().tags;
        assert_eq!(
            tags.iter()
                .filter(|tag| tag.as_str() == "ucore-kexec")
                .count(),
            usize::from(enabled)
        );
        assert!(!tags.iter().any(|tag| tag.starts_with("ucore-kexec:")));
        assert!(tags.contains(&"env:prod".into()));
    }
}

fn payload(key: &str) -> String {
    json!({"version":1,"api_key":key,"site":"datadoghq.eu","tags":["env:test"]}).to_string()
}

fn mounted_files() -> MockFiles {
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    files
}

fn runtime(network_monitoring: bool) -> RuntimeConfig<'static> {
    RuntimeConfig {
        hostname: "clamps-test-monitoring",
        network_monitoring,
        dogstatsd_loopback_udp: false,
        monitored_units: &[],
    }
}

fn run(
    system: &MockSystem,
    files: &MockFiles,
    key: &str,
    network: bool,
) -> Result<(), DatadogError> {
    let units = vec!["syncthing.service".into(), "btrbk.timer".into()];
    let mut config = runtime(network);
    config.monitored_units = &units;
    apply(system, files, &payload(key), &config)
}

#[test]
fn rootful_secrets_and_host_observation_are_explicit() {
    let system = MockSystem::new();
    let files = mounted_files();
    run(&system, &files, "0123456789abcdef0123456789abcdef", true).unwrap();
    let state = files.files.lock().unwrap();
    let quadlet =
        String::from_utf8_lossy(&state["/etc/containers/systemd/datadog-agent.container"]);
    for expected in [
        "Network=host",
        "Image=registry.datadoghq.com/agent:7",
        "AutoUpdate=registry",
        "DNS=1.1.1.1",
        "DNS=1.0.0.1",
        "User=0:0",
        "--pid=host",
        "--cgroupns=host",
        "--security-opt=label=disable",
        "AddCapability=SYS_ADMIN SYS_RESOURCE SYS_PTRACE NET_ADMIN NET_BROADCAST NET_RAW IPC_LOCK CHOWN PERFMON",
        "Volume=/run/podman:/run/podman:ro",
        "Environment=DOCKER_HOST=unix:///run/podman/podman.sock",
        "Environment=DD_LOGS_ENABLED=true",
        "Environment=DD_LOGS_CONFIG_CONTAINER_COLLECT_ALL=false",
        "Volume=/var/log:/host/var/log:ro",
        "Volume=/etc/machine-id:/etc/machine-id:ro",
        "Environment=DD_USE_DOGSTATSD=true",
        "Environment=DD_DOGSTATSD_PORT=0",
        "Environment=DD_DOGSTATSD_SOCKET=/run/skillet-dogstatsd/dsd.socket",
        "Volume=/run/skillet-dogstatsd:/run/skillet-dogstatsd:rw",
        "DD_HOSTNAME=clamps-test-monitoring",
        "Secret=datadog_api_key,type=env,target=DD_API_KEY",
        "/sys/kernel/debug",
    ] {
        assert!(quadlet.contains(expected), "missing {expected}: {quadlet}");
    }
    assert!(state.contains_key("/etc/systemd/system/skillet-nic-metrics.timer"));
    let journal: serde_json::Value =
        serde_json::from_slice(&state["/etc/skillet/datadog/conf.d/journald.d/conf.yaml"]).unwrap();
    let source = &journal["logs"][0];
    assert_eq!(
        source["include_user_units"],
        serde_json::json!(["dotfiles-update.service"])
    );
    assert_eq!(source["path"], "/host/var/log/journal");
    let audit: serde_json::Value =
        serde_json::from_slice(&state["/etc/skillet/datadog/conf.d/linux_audit_logs.d/conf.yaml"])
            .unwrap();
    assert_eq!(audit["logs"][0]["path"], "/host/var/log/audit/audit.log");
    assert_eq!(audit["logs"][0]["source"], "linux-audit-logs");
    assert_eq!(audit["logs"][0]["service"], "linux-audit-logs");
    assert!(quadlet.contains("/etc/datadog-agent/conf.d/linux_audit_logs.d:ro"));
    assert_eq!(
        source["log_processing_rules"][0]["type"],
        "include_at_match"
    );

    let checks = String::from_utf8_lossy(&state["/etc/skillet/datadog/conf.d/systemd.d/conf.yaml"]);
    assert!(checks.contains("skillet-nic-metrics.timer"));
    assert!(!quadlet.contains("PublishPort="));
    assert!(!quadlet.contains("seccomp=unconfined"));
    assert!(!quadlet.contains("--privileged"));
    assert!(quadlet.contains("Volume=/sys/kernel/debug:/sys/kernel/debug:ro"));
    assert!(quadlet.contains("/etc/datadog-agent/conf.d/btrfs.d:ro"));
    assert!(!quadlet.contains("/etc/datadog-agent/conf.d:ro"));
    assert!(!quadlet.contains("Environment=DD_API_KEY="));
    assert!(quadlet.contains("Environment=DD_SITE=datadoghq.eu"));
    assert!(!quadlet.contains("Secret=datadog_site"));
    assert!(!system
        .podman_secrets
        .lock()
        .unwrap()
        .contains("datadog_site"));
    assert!(!quadlet.contains(":Z"));
    assert!(state
        .values()
        .all(|bytes| !String::from_utf8_lossy(bytes).contains("0123456789abcdef")));
    let systemd =
        String::from_utf8_lossy(&state["/etc/skillet/datadog/conf.d/systemd.d/conf.yaml"]);
    assert!(systemd.contains("btrbk.timer"));
    assert_eq!(
        files.directory_metadata.lock().unwrap()[DOGSTATSD_DIR].0,
        Some(0o700)
    );
    assert!(state.contains_key("/etc/tmpfiles.d/skillet-dogstatsd.conf"));
}

#[test]
fn instantiated_units_are_accepted_but_unsafe_names_are_rejected() {
    for (unit, valid) in [
        ("nut-driver@cyberpower.service", true),
        ("bad name.service", false),
        ("bad%H.service", false),
        ("bad\nunit.service", false),
    ] {
        let system = MockSystem::new();
        let files = mounted_files();
        let units = vec![unit.into()];
        let mut config = runtime(false);
        config.monitored_units = &units;
        assert_eq!(
            apply(
                &system,
                &files,
                &payload("0123456789abcdef0123456789abcdef"),
                &config
            )
            .is_ok(),
            valid
        );
    }
}

#[test]
fn network_capabilities_are_optional() {
    let system = MockSystem::new();
    let files = mounted_files();
    run(&system, &files, "0123456789abcdef0123456789abcdef", false).unwrap();
    let state = files.files.lock().unwrap();
    let quadlet =
        String::from_utf8_lossy(&state["/etc/containers/systemd/datadog-agent.container"]);
    assert!(!quadlet.contains("AddCapability="));
    assert!(!quadlet.contains("/sys/kernel/debug"));
    assert!(quadlet.contains("DD_SYSTEM_PROBE_ENABLED=false"));
}

#[test]
fn startup_order_follows_caller_units_without_enabling_them() {
    let system = MockSystem::new();
    let files = mounted_files();
    let units = vec![
        "example-app.service".into(),
        "example-optional.service".into(),
    ];
    let mut config = runtime(false);
    config.monitored_units = &units;
    apply(
        &system,
        &files,
        &payload("0123456789abcdef0123456789abcdef"),
        &config,
    )
    .unwrap();
    let state = files.files.lock().unwrap();
    let quadlet =
        String::from_utf8_lossy(&state["/etc/containers/systemd/datadog-agent.container"]);
    assert!(quadlet.contains(
        "After=podman.socket network-online.target example-app.service example-optional.service"
    ));
    assert!(quadlet.lines().any(|line| line == "Requires=podman.socket"));
    assert!(quadlet
        .lines()
        .any(|line| line == "RuntimeDirectory=skillet-dogstatsd"));
    assert!(quadlet
        .lines()
        .any(|line| line == "RuntimeDirectoryMode=0700"));
    assert!(!quadlet.contains("Wants="));
    assert!(!quadlet.contains("Requires=example"));
}

#[test]
fn rejects_agent_self_dependency_before_mutation() {
    let system = MockSystem::new();
    let files = mounted_files();
    let units = vec!["datadog-agent.service".into()];
    let mut config = runtime(false);
    config.monitored_units = &units;
    assert!(apply(
        &system,
        &files,
        &payload("0123456789abcdef0123456789abcdef"),
        &config,
    )
    .is_err());
    assert!(files.files.lock().unwrap().is_empty());
    assert!(system.podman_secrets.lock().unwrap().is_empty());
}

#[test]
fn repeats_are_noops_and_rotation_retries_failed_activation() {
    let system = MockSystem::new();
    let files = mounted_files();
    let first = "0123456789abcdef0123456789abcdef";
    let second = "1123456789abcdef0123456789abcdef";
    run(&system, &files, first, true).unwrap();
    let restarts = system.restart_count.load(Ordering::SeqCst);
    run(&system, &files, first, true).unwrap();
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
    system.fail_restart_once.store(true, Ordering::SeqCst);
    assert!(run(&system, &files, second, true).is_err());
    run(&system, &files, second, true).unwrap();
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts + 2);
}

#[test]
fn rejects_missing_storage_bad_credentials_and_conflicting_environment() {
    let system = MockSystem::new();
    let files = MockFiles::new();
    assert!(run(&system, &files, "0123456789abcdef0123456789abcdef", true).is_err());
    assert!(run(&system, &files, "invalid", true).is_err());
    assert!(files.files.lock().unwrap().is_empty());
    assert!(system.podman_secrets.lock().unwrap().is_empty());
    let input = Input::parse(&payload("0123456789abcdef0123456789abcdef")).unwrap();
    assert!(input
        .render_for_environment("prod", "example-region")
        .is_err());
    let input = Input::parse(&payload("0123456789abcdef0123456789abcdef")).unwrap();
    assert!(input
        .render_for_environment("test", "example-region")
        .unwrap()
        .contains("env:test"));
}

#[test]
fn environment_and_region_follow_deployment_policy() {
    for (environment, production_region, expected_region) in [
        ("prod", "example-region", "example-region"),
        ("test", "example-region", "lab"),
        ("test", "another-region", "lab"),
    ] {
        let payload = json!({"version":1,"api_key":"0123456789abcdef0123456789abcdef",
            "site":"datadoghq.com","tags":["region:old", "region:duplicate", "role:sync"]})
        .to_string();
        let rendered = Input::parse(&payload)
            .unwrap()
            .render_for_environment(environment, production_region)
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(
            value["tags"],
            json!([
                "role:sync",
                format!("env:{environment}"),
                format!("region:{expected_region}")
            ])
        );
        let again = Input::parse(&rendered)
            .unwrap()
            .render_for_environment(environment, production_region)
            .unwrap();
        assert_eq!(rendered, again);
    }
    for (environment, region) in [("unknown", "valid"), ("prod", ""), ("test", "bad region")] {
        assert!(Input::parse(&payload("0123456789abcdef0123456789abcdef"))
            .unwrap()
            .render_for_environment(environment, region)
            .is_err());
    }
}

#[test]
fn resolver_configuration_is_typed_and_legacy_payloads_keep_independent_defaults() {
    let legacy = payload("0123456789abcdef0123456789abcdef");
    assert_eq!(
        Input::parse(&legacy).unwrap().dns_servers,
        default_dns_servers()
    );
    for resolvers in [
        json!([]),
        json!(["0.0.0.0"]),
        json!(["::"]),
        json!(["224.0.0.1"]),
        json!(["255.255.255.255"]),
        json!(["1.1.1.1", "1.1.1.1"]),
        json!(["not-an-ip"]),
    ] {
        let mut value: serde_json::Value = serde_json::from_str(&legacy).unwrap();
        value["dns_servers"] = resolvers;
        assert!(Input::parse(&value.to_string()).is_err());
    }
    let mut value: serde_json::Value = serde_json::from_str(&legacy).unwrap();
    value["dns_servers"] = json!(["9.9.9.9", "2620:fe::fe"]);
    let system = MockSystem::new();
    let files = mounted_files();
    let config = RuntimeConfig {
        hostname: "fixture",
        network_monitoring: false,
        dogstatsd_loopback_udp: false,
        monitored_units: &["example.service".into()],
    };
    apply(&system, &files, &value.to_string(), &config).unwrap();
    let state = files.files.lock().unwrap();
    let unit = String::from_utf8_lossy(&state["/etc/containers/systemd/datadog-agent.container"]);
    assert!(unit.contains("DNS=9.9.9.9"));
    assert!(unit.contains("DNS=2620:fe::fe"));
    assert!(!unit.contains("DNS=1.1.1.1"));
    assert!(!unit.contains("DD_SKIP_SSL_VALIDATION"));
}

#[test]
fn empty_switch_inventory_writes_empty_scrape_configuration() {
    let system = MockSystem::new();
    let files = mounted_files();
    apply_switches(&system, &files, &[]).unwrap();
    let state = files.files.lock().unwrap();
    let config: serde_json::Value =
        serde_json::from_slice(&state["/etc/skillet/datadog/conf.d/openmetrics.d/conf.yaml"])
            .unwrap();
    assert_eq!(config["instances"], json!([]));
    assert_eq!(state["/var/lib/skillet/switches/inventory.json"], b"[]");
}

#[test]
fn invalid_retained_switch_inventory_refuses_cleanup() {
    let system = MockSystem::new();
    let files = mounted_files();
    files
        .ensure_file(
            Path::new("/var/lib/skillet/switches/inventory.json"),
            br#"["../../other"]"#,
            Some(0o600),
            &Ownership::default(),
        )
        .unwrap();
    assert!(apply_switches(&system, &files, &[]).is_err());
}

#[test]
fn switch_removal_cleans_up_secret_and_retains_empty_journal() {
    let system = MockSystem::new();
    let files = mounted_files();
    let root = Ownership::default();
    files
        .ensure_file(
            Path::new("/var/lib/skillet/switches/inventory.json"),
            br#"["office"]"#,
            Some(0o600),
            &root,
        )
        .unwrap();
    system
        .ensure_podman_secret("skillet-switch-office", "dummy")
        .unwrap();
    apply_switches(&system, &files, &[]).unwrap();
    assert!(!system
        .podman_secrets
        .lock()
        .unwrap()
        .contains("skillet-switch-office"));
    apply_switches(&system, &files, &[]).unwrap();
}

#[test]
fn dogstatsd_udp_opt_in_is_loopback_only_and_preserves_unix_socket() {
    for enabled in [false, true] {
        let config = RuntimeConfig {
            hostname: "fixture",
            network_monitoring: false,
            dogstatsd_loopback_udp: enabled,
            monitored_units: &["sshd.service".into()],
        };
        let system = MockSystem::new();
        let files = mounted_files();
        apply(
            &system,
            &files,
            &payload("00000000000000000000000000000000"),
            &config,
        )
        .unwrap();
        let state = files.files.lock().unwrap();
        let unit =
            String::from_utf8_lossy(&state["/etc/containers/systemd/datadog-agent.container"]);
        assert!(unit.contains(if enabled {
            "DD_DOGSTATSD_PORT=8125"
        } else {
            "DD_DOGSTATSD_PORT=0"
        }));
        assert!(unit.contains("DD_BIND_HOST=127.0.0.1"));
        assert!(unit.contains("DD_DOGSTATSD_NON_LOCAL_TRAFFIC=false"));
        assert!(unit.contains(DOGSTATSD_SOCKET));
        assert!(!unit.contains("PublishPort="));
    }
}

#[test]
fn switch_scrape_includes_traffic_and_poe_metrics() {
    let system = MockSystem::new();
    let files = mounted_files();
    let switch = SwitchConfig {
        name: "office".into(),
        endpoint: "http://192.0.2.1".into(),
        make: "netgear".into(),
        password: "fixture-only".into(),
        metrics_port: 9500,
        port_labels: BTreeMap::new(),
    };
    let bytes = apply_switches(&system, &files, &[switch]).unwrap();
    let config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let instance = &config["instances"][0];
    assert_eq!(instance["namespace"], "netgear");
    let metrics = instance["metrics"].as_array().unwrap();
    for metric in [
        "netgear_port_received_megabytes_total",
        "netgear_port_transmitted_megabytes_total",
        "netgear_port_connection_speed_megabits_per_second",
        "netgear_port_received_megabytes_per_second",
        "netgear_port_transmitted_megabytes_per_second",
        "netgear_port_io_megabytes_per_second",
        "netgear_received_megabytes_per_second",
        "netgear_transmitted_megabytes_per_second",
        "netgear_io_megabytes_per_second",
        "netgear_received_interval_megabytes",
        "netgear_transmitted_interval_megabytes",
        "netgear_port_poe_power_watts",
        "netgear_port_poe_voltage_volts",
        "netgear_port_poe_current_milliamperes",
        "netgear_port_poe_temperature_celsius",
        "netgear_port_poe_class",
        "netgear_port_poe_enabled",
        "netgear_port_poe_delivering_power",
        "netgear_port_poe_status",
        "netgear_port_poe_fault",
    ] {
        assert!(metrics.contains(&json!(metric)), "missing {metric}");
    }
}

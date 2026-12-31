use super::{
    profile::{
        AcceptanceOwner, HostId, HostProfile, HostService, NetworkPolicy, ReleaseUpdatePolicy,
        ServiceConfig, UiServiceDeclaration,
    },
    tailscale_config, ui_config_for_host, TAILSCALE_AUTH_KEY_CREDENTIAL,
};
use skillet_core::system::{AccountResource, ServiceResource};
use skillet_core::{
    credentials::CredentialInputs, files::LocalFileResource, test_utils::MockSystem,
};
use skillet_podman::SecretTarget;
use std::path::Path;

#[test]
fn dashboard_groups_follow_selected_service_types_and_allow_host_overrides() {
    let donbot = super::profile_for_name("donbot").unwrap();
    for name in ["jellyfin", "plex", "sonarr", "radarr", "lidarr"] {
        assert_eq!(donbot.dashboard_group(name), skillet_homer::MEDIA);
    }
    for name in ["joplin", "airtrail"] {
        assert_eq!(donbot.dashboard_group(name), skillet_homer::APPLICATIONS);
    }
    for name in ["syncthing", "syncthing-personal", "prowlarr", "sabnzbd"] {
        assert_eq!(donbot.dashboard_group(name), skillet_homer::ADMIN_PANELS);
    }
    assert_eq!(donbot.dashboard_group("files"), skillet_homer::FILES);
    let mut clamps = super::profile_for_name("clamps").unwrap();
    for name in ["homeassistant", "pihole"] {
        assert_eq!(clamps.dashboard_group(name), "Home & Infra");
    }
    let service = clamps
        .services
        .iter_mut()
        .find(|service| service.ui.is_some_and(|ui| ui.name == "homeassistant"))
        .unwrap();
    service.ui.as_mut().unwrap().dashboard_group = Some("Family");
    assert_eq!(clamps.dashboard_group("homeassistant"), "Family");
    assert_eq!(clamps.dashboard_group("pihole"), "Home & Infra");
}

#[test]
fn only_roberto_declares_and_enables_the_local_tty1_getty() {
    for host in ["clamps", "joey", "donbot"] {
        assert!(!super::profile_for_name(host).unwrap().tty1_getty);
    }
    assert!(super::profile_for_name("roberto").unwrap().tty1_getty);

    let system = MockSystem::new();
    super::enable_tty1_getty(&system).unwrap();
    assert!(system.service_is_active("getty@tty1.service").unwrap());
}

#[test]
fn jellyfin_uses_arr_library_sources_and_both_zone_root_public_names() {
    let profile = super::profile_for_name("donbot").unwrap();
    let media = profile.media_config().unwrap();
    let config = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::Jellyfin(config) => Some(config),
            _ => None,
        })
        .unwrap();
    assert_eq!(config.files_path, media.files_path);
    assert_eq!(config.music_path, media.music_path);
    assert_eq!(
        (config.data_owner, config.data_group),
        (media.data_owner, media.data_group)
    );
    let sources = config.libraries();
    assert_eq!(
        sources[0].0,
        std::path::Path::new(media.files_path).join(
            skillet_media::App::Sonarr
                .root()
                .unwrap()
                .trim_start_matches("/data/")
        )
    );
    assert_eq!(
        sources[1].0,
        std::path::Path::new(media.files_path).join(
            skillet_media::App::Radarr
                .root()
                .unwrap()
                .trim_start_matches("/data/")
        )
    );
    let services = profile.ui_services();
    let sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "custom.ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
        Some("example.invalid"),
    )
    .unwrap();
    let jellyfin = sites
        .services
        .iter()
        .find(|site| site.name == "jellyfin")
        .unwrap();
    assert_eq!(jellyfin.hostname, "video.example.invalid");
    assert_eq!(jellyfin.aliases, ["media.example.invalid"]);
    assert!(!jellyfin.tailnet_identity);
    assert_eq!(
        jellyfin.cache,
        Some(skillet_caddy::cache::Policy::JellyfinStatic)
    );
    assert!(!super::profile_for_name("clamps")
        .unwrap()
        .supports_service("jellyfin"));
}

#[test]
fn donbot_acceptance_expects_the_dedicated_magiusstaff_bridge() {
    let plan = super::profile_for_name("donbot").unwrap().acceptance_plan();
    let service = plan
        .services
        .iter()
        .find(|service| service.unit == "syncthing-magiusstaff.service")
        .unwrap();
    assert_eq!(
        service.network_mode.as_deref(),
        Some("donbot-syncthing-magiusstaff")
    );
}

#[test]
fn donbot_shares_the_yoga_library_across_media_and_file_services() {
    let library = "/var/lib/data/media/files/library/yoga-pilates";
    let plan = super::profile_for_name("donbot").unwrap().acceptance_plan();
    let consumers = plan
        .services
        .iter()
        .filter(|service| service.bind_paths.iter().any(|path| path == library))
        .map(|service| service.unit.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        consumers,
        ["filebrowser.service", "jellyfin.service", "plex.service"].into()
    );
}

#[test]
fn joplin_public_caller_drives_its_canonical_base_url_without_exposing_other_uis() {
    use skillet_core::{system::AccountResource, test_utils::MockFiles};
    use std::path::Path;
    let profile = super::profile_for_name("donbot").unwrap();
    let services = profile.ui_services();
    assert_eq!(
        services
            .iter()
            .filter(|service| !service.public_names.is_empty())
            .count(),
        3
    );
    assert_eq!(
        services
            .iter()
            .find(|service| service.name == "joplin")
            .unwrap()
            .public_names,
        ["notes"]
    );
    let sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "custom.ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
        Some("example.invalid"),
    )
    .unwrap();
    let system = MockSystem::new();
    system
        .ensure_user("giacomo", Some(1000), Some(1000))
        .unwrap();
    system.ensure_group("giacomo", Some(1000)).unwrap();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    files.record_btrfs_subvolume(Path::new("/var/lib/data/syncthing"));
    let mut inputs = CredentialInputs::default();
    inputs.insert(
        super::CADDY_SITES_CREDENTIAL,
        serde_json::to_string(&sites).unwrap(),
    );
    inputs.insert(
        skillet_joplin::DATABASE_PASSWORD_CREDENTIAL,
        "fixture password".into(),
    );
    super::apply_host_phase(
        "donbot",
        super::HostApplyPhase::Joplin,
        &system,
        &files,
        &inputs,
    )
    .unwrap();
    let rendered = files.files.lock().unwrap();
    let unit =
        std::str::from_utf8(&rendered["/etc/containers/systemd/joplin-server.container"]).unwrap();
    assert!(unit.contains("Environment=APP_BASE_URL=https://notes.example.invalid/"));
    assert!(unit.contains("Network=donbot.network"));
    assert!(unit.contains("Network=donbot-joplin.network"));
    assert!(rendered.contains_key("/etc/containers/systemd/donbot-joplin.network"));
    let database =
        std::str::from_utf8(&rendered["/etc/containers/systemd/postgresql-joplin.container"])
            .unwrap();
    assert!(database.contains("Network=donbot-joplin.network"));
    assert!(!database.contains("Network=donbot.network"));

    assert!(!unit.contains("PublishPort="));
    assert!(
        !std::str::from_utf8(&rendered["/etc/containers/systemd/postgresql-joplin.container"])
            .unwrap()
            .contains("PublishPort=")
    );
}

#[test]
fn application_and_database_acceptance_mounts_match_rendered_quadlets() {
    use skillet_core::{system::AccountResource, test_utils::MockFiles};
    use std::{collections::BTreeSet, path::Path};
    let profile = super::profile_for_name("donbot").unwrap();
    let system = MockSystem::new();
    system
        .ensure_user("giacomo", Some(1000), Some(1000))
        .unwrap();
    system.ensure_group("giacomo", Some(1000)).unwrap();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    files.record_btrfs_subvolume(Path::new("/var/lib/data/syncthing"));
    for service in &profile.services {
        match service.config {
            ServiceConfig::Joplin(config) => skillet_joplin::apply(
                &system,
                &files,
                "donbot",
                config,
                "https://joplin.example.invalid",
                &"a".repeat(32),
            )
            .unwrap(),
            ServiceConfig::Airtrail(config) => skillet_airtrail::apply(
                &system,
                &files,
                "donbot",
                config,
                "https://airtrail.example.invalid",
                &"b".repeat(32),
                &skillet_airtrail::Integrations::default(),
            )
            .unwrap(),
            _ => {}
        }
    }
    let quadlets = files.files.lock().unwrap();
    let plan = profile.acceptance_plan();
    let mut checked = 0;
    for service in &plan.services {
        let Some(name) = service.container.as_deref() else {
            continue;
        };
        if !matches!(
            name,
            "joplin-server" | "airtrail" | "postgresql-joplin" | "postgresql-airtrail"
        ) {
            continue;
        }
        let path = format!("/etc/containers/systemd/{name}.container");
        let unit = std::str::from_utf8(&quadlets[&path]).unwrap();
        let actual = unit
            .lines()
            .filter_map(|line| line.strip_prefix("Volume="))
            .map(|volume| volume.split(':').next().unwrap())
            .collect::<BTreeSet<_>>();
        let expected = service
            .bind_paths
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "acceptance mounts for {name}");
        checked += 1;
    }
    assert_eq!(checked, 4, "both app-dedicated databases must be checked");
    let metadata = files.directory_metadata.lock().unwrap();
    for path in [
        "/var/lib/data/syncthing/data/backups",
        "/var/lib/data/syncthing/data/backups/postgres",
        "/var/lib/data/syncthing/data/backups/airtrail",
    ] {
        assert_eq!(
            metadata[path].1,
            skillet_core::files::Ownership::named(Some("giacomo"), Some("giacomo"))
        );
    }
}

#[test]
fn datadog_is_optional_and_separately_credential_gated() {
    let files = skillet_core::test_utils::MockFiles::new();
    let system = MockSystem::new();
    assert!(super::apply_host_phase(
        "clamps",
        super::HostApplyPhase::Datadog,
        &system,
        &files,
        &CredentialInputs::default()
    )
    .is_err());
    assert!(files.files.lock().unwrap().is_empty());
    assert!(system.podman_secrets.lock().unwrap().is_empty());
    let clamps = super::profile_for_name("clamps").unwrap();
    assert!(clamps.supports_service("datadog"));
    assert!(!super::profile_for_name("agent")
        .unwrap()
        .supports_service("datadog"));
    assert_eq!(
        super::credentials_for_phase("clamps", super::HostApplyPhase::Datadog).unwrap(),
        ["datadog_config"]
    );
    assert!(
        !super::credentials_for_phase("clamps", super::HostApplyPhase::Full)
            .unwrap()
            .contains(&"datadog_config")
    );
    assert!(clamps
        .acceptance_plan()
        .services
        .iter()
        .all(|service| service.unit != "datadog-agent.service"));
}

#[test]
fn boot_expectations_are_profile_inputs_and_unknown_profiles_are_refused() {
    let clamps = super::boot_policy_for_host("clamps").unwrap();
    assert_eq!(clamps.signed_image, "ghcr.io/gbagnoli/ucore-clamps");
    assert_eq!(clamps.masked_units, ["systemd-resolved.service"]);
    let other = super::boot_policy_for_host("joey").unwrap();
    assert_eq!(other.masked_units, ["systemd-resolved.service"]);
    assert_eq!(other.signed_image, "ghcr.io/gbagnoli/ucore-joey");
    assert!(super::boot_policy_for_host("clamps-test-smoke").is_none());
    assert!(super::boot_policy_for_host("unknown").is_none());
}

#[test]
fn clamps_tailscale_uses_host_network_and_persistent_state() {
    let config = tailscale_config(
        "clamps-test-smoke",
        "test-auth-key".to_string(),
        "/var/lib/data/tailscale",
        false,
    );

    assert_eq!(config.name, "tailscale");
    assert_eq!(config.image, "docker.io/tailscale/tailscale:stable");
    assert_eq!(
        config.network_attachments,
        [skillet_podman::NetworkAttachment::Host]
    );
    assert_eq!(config.volumes.len(), 2);
    assert_eq!(config.volumes[0].host_path, "/var/lib/data/tailscale");
    assert_eq!(config.volumes[0].container_path, "/var/lib/tailscale");
    let service = &config.extra_config["Service"];
    assert!(service.contains(&"RuntimeDirectory=skillet-tailscale".into()));
    assert!(service.contains(&"RuntimeDirectoryMode=0700".into()));
    let container = &config.extra_config["Container"];
    assert!(container.contains(&"ContainerName=tailscale".to_string()));
    assert_eq!(
        config.network_attachments,
        [skillet_podman::NetworkAttachment::Host]
    );
    assert!(container.contains(&"AddCapability=NET_ADMIN".to_string()));
    assert!(container.contains(&"AddCapability=NET_RAW".to_string()));
    assert!(container.contains(&"AddDevice=/dev/net/tun:/dev/net/tun".to_string()));
    assert!(container.contains(&"Environment=TS_AUTH_ONCE=true".to_string()));
    assert!(container.contains(&"Environment=TS_ACCEPT_DNS=false".to_string()));
    assert!(container.contains(&"Environment=TS_HOSTNAME=clamps-test-smoke".to_string()));
    assert!(config.secrets.iter().any(|secret| {
        secret.secret_name == TAILSCALE_AUTH_KEY_CREDENTIAL
            && matches!(
                &secret.target,
                SecretTarget::Environment { env_var_name } if env_var_name == "TS_AUTHKEY"
            )
    }));
}

#[test]
fn profile_capabilities_are_the_authority_for_services_credentials_network_and_snapshots() {
    let clamps = super::profile_for_name("clamps").unwrap();
    assert_eq!(
        clamps
            .services
            .iter()
            .map(HostService::name)
            .collect::<Vec<_>>(),
        [
            "reboot",
            "network",
            "pihole",
            "tailscale",
            "syncthing",
            "nut",
            "homeassistant",
            "unifi",
            "ddns",
            "datadog",
            "btrbk",
            "filebrowser",
            "homer",
            "smtp"
        ]
    );
    let credentials = clamps.credential_consumers();
    assert!(!credentials
        .iter()
        .any(|use_| { use_.credential == super::PIHOLE_WEB_PASSWORD_CREDENTIAL }));
    assert!(credentials.iter().any(|use_| {
        use_.credential == super::TAILSCALE_AUTH_KEY_CREDENTIAL && use_.unit == "tailscale.service"
    }));
    assert!(credentials.iter().any(|use_| {
        use_.credential == super::CLOUDFLARE_ACME_TOKEN_CREDENTIAL && use_.unit == "caddy.service"
    }));
    assert_eq!(
        clamps.btrbk_config().unwrap().snapshot_subvolumes,
        [std::path::PathBuf::from("syncthing")]
    );
    assert_eq!(clamps.signed_image, Some("ghcr.io/gbagnoli/ucore-clamps"));
    assert_eq!(clamps.masked_units, ["systemd-resolved.service"]);
    assert!(clamps.requires_data_mount);
    assert!(clamps.requires_pihole_dns_listener_policy());
    let network = clamps.service_network();
    assert!(network.options.contains(&"IPv6=true".to_string()));
    assert!(network
        .options
        .contains(&"Subnet=172.26.26.0/24".to_string()));
    assert!(network
        .options
        .contains(&"Subnet=fd59:4e23:2950:11f5::/64".to_string()));

    let joey = super::profile_for_name("joey").unwrap();
    assert_eq!(
        joey.services
            .iter()
            .map(HostService::name)
            .collect::<Vec<_>>(),
        [
            "network",
            "reboot",
            "pihole",
            "tailscale",
            "syncthing",
            "datadog",
            "btrbk",
            "filebrowser",
            "homer",
            "smtp"
        ]
    );
    assert!(!joey.supports_service("unifi"));
    assert_eq!(
        joey.btrbk_config().unwrap().snapshot_subvolumes,
        [std::path::PathBuf::from("syncthing")]
    );
    assert_eq!(joey.signed_image, Some("ghcr.io/gbagnoli/ucore-joey"));
    assert_eq!(joey.masked_units, ["systemd-resolved.service"]);
    assert!(joey.requires_data_mount);
    assert!(joey.requires_pihole_dns_listener_policy());
    assert!(joey.tailscale_exit_node());
    assert!(joey
        .services
        .iter()
        .any(|service| matches!(service.config, ServiceConfig::Pihole(_))));
}

#[test]
fn donbot_declares_joplin_and_airtrail_uis_that_register_with_homer_and_caddy() {
    let donbot = super::profile_for_name("donbot").expect("Donbot profile");
    assert!(donbot.supports_service("homer"));
    assert!(donbot.supports_service("joplin"));
    assert!(donbot.supports_service("airtrail"));
    assert!(donbot.supports_service("media"));
    assert!(donbot.supports_production_service("media"));
    assert!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Full)
            .unwrap()
            .iter()
            .all(|name| *name != skillet_media::CREDENTIAL)
    );
    assert_eq!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Media).unwrap(),
        [
            skillet_media::CREDENTIAL,
            skillet_media::SABNZBD_CREDENTIAL,
            super::CADDY_SITES_CREDENTIAL
        ]
    );
    assert_eq!(
        donbot
            .ui_services()
            .iter()
            .map(|service| service.name.as_str())
            .collect::<Vec<_>>(),
        [
            "pihole",
            "syncthing",
            "partiu",
            "joplin",
            "airtrail",
            "syncthing-personal",
            "jellyfin",
            "plex",
            "gokapi",
            "prowlarr",
            "sonarr",
            "radarr",
            "lidarr",
            "sabnzbd",
            "files",
            "homer",
            skillet_caddy::pihole_dashboard::SERVICE,
        ]
    );
    assert!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Full)
            .unwrap()
            .iter()
            .all(|name| *name != skillet_joplin::DATABASE_PASSWORD_CREDENTIAL)
    );
    assert!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Full)
            .unwrap()
            .iter()
            .all(|name| {
                *name != skillet_airtrail::DATABASE_PASSWORD_CREDENTIAL
                    && *name != skillet_airtrail::INTEGRATIONS_CREDENTIAL
            })
    );
    assert_eq!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Joplin).unwrap(),
        [
            skillet_joplin::DATABASE_PASSWORD_CREDENTIAL,
            super::CADDY_SITES_CREDENTIAL
        ]
    );
    assert!(donbot
        .services
        .iter()
        .any(|service| matches!(service.config, ServiceConfig::Joplin(_))));
    assert!(donbot
        .services
        .iter()
        .any(|service| matches!(service.config, ServiceConfig::Airtrail(_))));
    assert_eq!(
        super::credentials_for_phase("donbot", super::HostApplyPhase::Airtrail).unwrap(),
        [
            skillet_airtrail::DATABASE_PASSWORD_CREDENTIAL,
            skillet_airtrail::INTEGRATIONS_CREDENTIAL,
            super::CADDY_SITES_CREDENTIAL
        ]
    );
}

#[test]
fn agent_baseline_declares_no_ui_or_credentials_and_unknown_full_profiles_fail() {
    let baseline = super::profile_for_name("agent").unwrap();
    assert_eq!(baseline.services, Vec::<HostService>::new());
    assert_eq!(
        baseline.ui_services(),
        Vec::<skillet_caddy::UiService>::new()
    );
    assert_eq!(
        baseline.credential_consumers(),
        Vec::<super::CredentialConsumer>::new()
    );
    assert!(super::ui_config_for_host("agent").is_none());
    let system = MockSystem::new();
    let files = LocalFileResource::new();
    assert!(matches!(
        super::apply_host(
            "unknown-host",
            &system,
            &files,
            &CredentialInputs::default()
        ),
        Err(super::ApplyError::UnknownHost(_))
    ));
    assert!(system.podman_secrets.lock().unwrap().is_empty());
}

#[test]
fn credential_values_are_selected_by_host_and_apply_phase() {
    assert_eq!(
        super::credentials_for_phase("clamps", super::HostApplyPhase::Ddns).unwrap(),
        [super::CLOUDFLARE_DDNS_CONFIG_CREDENTIAL]
    );
    assert_eq!(
        super::credentials_for_phase("clamps", super::HostApplyPhase::Base).unwrap(),
        Vec::<&str>::new()
    );
    assert_eq!(
        super::credentials_for_phase("clamps", super::HostApplyPhase::Full).unwrap(),
        [super::TAILSCALE_AUTH_KEY_CREDENTIAL]
    );
    assert_eq!(
        super::credentials_for_phase("clamps", super::HostApplyPhase::Caddy).unwrap(),
        [
            super::CADDY_SITES_CREDENTIAL,
            super::CLOUDFLARE_ACME_TOKEN_CREDENTIAL
        ]
    );
    assert_eq!(
        super::credentials_for_phase("joey", super::HostApplyPhase::Full).unwrap(),
        [super::TAILSCALE_AUTH_KEY_CREDENTIAL]
    );
    assert!(super::credentials_for_phase("unknown", super::HostApplyPhase::Base).is_err());
}

#[test]
fn ddns_is_caller_selected_and_independently_credential_gated() {
    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    let credentials = CredentialInputs::default();
    assert!(super::apply_host_phase(
        "clamps",
        super::HostApplyPhase::Ddns,
        &system,
        &files,
        &credentials
    )
    .is_err());
    assert!(super::apply_host_phase(
        "agent",
        super::HostApplyPhase::Ddns,
        &system,
        &files,
        &credentials
    )
    .is_err());
    assert!(system.podman_secrets.lock().unwrap().is_empty());
    assert!(files.files.lock().unwrap().is_empty());
    let profile = super::profile_for_name("clamps").unwrap();
    assert!(profile.supports_service("ddns"));
    assert!(profile.supports_production_service("ddns"));
    let mut held_profile = profile.clone();
    for service in &mut held_profile.services {
        if let super::ServiceConfig::Ddns { production_enabled } = &mut service.config {
            *production_enabled = false;
        }
    }
    assert!(held_profile.supports_service("ddns"));
    assert!(!held_profile.supports_production_service("ddns"));
    assert!(!profile
        .acceptance_plan()
        .services
        .iter()
        .any(|service| service.unit == "cloudflare-ddns.service"));
    assert!(profile
        .acceptance_plan_with_ddns(true)
        .services
        .iter()
        .any(|service| service.unit == "cloudflare-ddns.service"));
    assert!(!super::profile_for_name("agent")
        .unwrap()
        .supports_service("ddns"));
    assert!(!super::profile_for_name("joey")
        .unwrap()
        .supports_service("ddns"));
}

#[test]
fn host_ui_declarations_include_only_the_services_each_host_runs() {
    let clamps = ui_config_for_host("clamps").expect("clamps UI declaration");
    assert_eq!(
        clamps
            .services
            .iter()
            .map(|service| service.name.as_str())
            .collect::<Vec<_>>(),
        [
            "pihole",
            "syncthing",
            "homeassistant",
            "files",
            "homer",
            "double-pihole"
        ]
    );
    assert_eq!(clamps.network_name, "clamps");
    assert_eq!(clamps.services[0].upstream, "pihole");
    assert_eq!(clamps.services[0].port, 8088);
    assert!(clamps.services[0].tailnet_identity);
    assert!(!clamps.services[3].anonymous_token_refresh);
    assert_eq!(
        clamps.services[2].transport,
        skillet_caddy::UpstreamTransport::HostLoopback
    );
    assert_eq!(clamps.services[0].aliases, Vec::<String>::new());
    assert_eq!(clamps.services[1].upstream, "syncthing");
    assert_eq!(clamps.services[1].port, 8384);
    assert!(clamps.services[1].tailnet_identity);
    assert_eq!(clamps.services[1].aliases, ["sync.{host}"]);

    let joey = ui_config_for_host("joey").expect("joey UI declaration");
    assert_eq!(joey.services.len(), 5);
    assert_eq!(joey.services[0].name, "pihole");
    assert!(joey.services[0].tailnet_identity);
    assert!(!joey.services[2].anonymous_token_refresh);
    assert_eq!(joey.services[1].name, "syncthing");
    assert!(joey.services[1].tailnet_identity);
    assert_eq!(joey.services[1].aliases, ["sync.{host}"]);
    assert_eq!(joey.network_name, "joey");
    assert!(ui_config_for_host("unknown-host").is_none());
}

#[test]
fn application_acceptance_tracks_each_profiles_declared_services() {
    use super::{profile_for_name, HealthProbe, ListenerProtocol};

    let clamps = profile_for_name("clamps").unwrap().acceptance_plan();
    let clamps_names = clamps
        .services
        .iter()
        .map(|service| service.unit.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        clamps_names,
        [
            "pihole.service",
            "tailscale.service",
            "syncthing.service",
            "homeassistant.service",
            "unifi.service",
            "skillet-btrbk.timer",
            "filebrowser.service",
            "homer.service",
            "caddy.service",
            "skillet-tailnet-ui.service",
            "double-pihole.service"
        ]
    );
    let pihole = clamps
        .services
        .iter()
        .find(|service| service.unit == "pihole.service")
        .unwrap();
    assert_eq!(pihole.health_probe, Some(HealthProbe::Pihole));
    assert_eq!(pihole.owner, None);
    assert!(pihole
        .listeners
        .iter()
        .any(|listener| listener.port == 53 && listener.protocol == ListenerProtocol::Udp));
    let syncthing = clamps
        .services
        .iter()
        .find(|service| service.unit == "syncthing.service")
        .unwrap();
    assert_eq!(
        syncthing.owner,
        Some(AcceptanceOwner::Named {
            user: "giacomo".into(),
            group: "giacomo".into()
        })
    );
    let unifi = clamps
        .services
        .iter()
        .find(|service| service.unit == "unifi.service")
        .unwrap();
    assert_eq!(
        unifi.owner,
        Some(AcceptanceOwner::Numeric { uid: 999, gid: 999 })
    );

    let joey = profile_for_name("joey").unwrap().acceptance_plan();
    assert_eq!(
        joey.services
            .iter()
            .map(|service| service.unit.as_str())
            .collect::<Vec<_>>(),
        [
            "pihole.service",
            "tailscale.service",
            "syncthing.service",
            "skillet-btrbk.timer",
            "filebrowser.service",
            "homer.service",
            "caddy.service",
            "skillet-tailnet-ui.service",
            "double-pihole.service"
        ]
    );
    assert!(joey
        .services
        .iter()
        .filter(|service| matches!(service.container.as_deref(), Some("caddy")))
        .all(|service| service.network_mode.as_deref() == Some("joey")));
}

#[test]
fn host_ids_validate_ascii_dns_label_syntax() {
    for valid in ["a", "clamps", "remote-node-2"] {
        assert_eq!(
            HostId::parse(valid).as_ref().map(HostId::as_str),
            Some(valid)
        );
    }
    let max_length = "a".repeat(63);
    assert_eq!(
        HostId::parse(&max_length).as_ref().map(HostId::as_str),
        Some(max_length.as_str())
    );
    for invalid in [
        "",
        "Upper",
        "-leading",
        "trailing-",
        "has space",
        "a.b",
        "é",
    ] {
        assert!(HostId::parse(invalid).is_none(), "accepted {invalid:?}");
    }
}

#[test]
fn synthetic_profile_derives_network_and_ui_from_its_identity() {
    let profile = HostProfile {
        release_updates: ReleaseUpdatePolicy::Disabled,
        public_et_zone: None,
        id: HostId::parse("remote-node").unwrap(),
        idrac_recovery: false,
        argon_one: None,
        tty1_getty: false,
        signed_image: None,
        dual_access_services: &[],
        arr_manager_services: &[],
        pihole_dashboard: skillet_caddy::pihole_dashboard::Role::Disabled,
        masked_units: &[],
        network: NetworkPolicy {
            ipv4_subnet: "192.0.2.0/24",
            ipv4_gateway: "192.0.2.1",
            ipv6_subnet: "2001:db8::/64",
            ipv6_gateway: "2001:db8::1",
        },
        requires_data_mount: false,
        services: vec![HostService {
            config: ServiceConfig::Syncthing {
                instance: skillet_syncthing::Instance::Shared,
                files_path: "/var/lib/data/syncthing/data",
                data_path: "/srv/sync",
                data_owner: "sync",
                data_group: "sync",
                container_uid: 1000,
                container_gid: 1000,
            },
            ui: Some(UiServiceDeclaration {
                origin_policy: skillet_caddy::OriginPolicy::Equivalent,
                dashboard_group: None,
                sharing: None,
                public_names: &[],
                cache: None,
                cross_site_get_paths: &[],
                name: "sync",
                upstream: "sync",
                transport: skillet_caddy::UpstreamTransport::Bridge,
                port: 8384,
                tailnet_identity: false,
                aliases: &["files.{host}"],
            }),
        }],
    };
    assert_eq!(profile.service_network().unit_name, "remote-node");
    assert_eq!(profile.ui_services()[0].name, "sync");
    assert_eq!(profile.ui_services()[0].aliases, ["files.{host}"]);
    assert!(profile.credential_consumers().iter().any(|use_| {
        use_.credential == super::CADDY_SITES_CREDENTIAL && use_.unit == "caddy.service"
    }));
}

#[test]
fn a_credential_service_remains_eligible_when_its_ui_is_not_exposed() {
    let profile = HostProfile {
        release_updates: ReleaseUpdatePolicy::Disabled,
        public_et_zone: None,
        id: HostId::parse("pihole-node").unwrap(),
        idrac_recovery: false,
        argon_one: None,
        tty1_getty: false,
        signed_image: None,
        dual_access_services: &[],
        arr_manager_services: &[],
        pihole_dashboard: skillet_caddy::pihole_dashboard::Role::Disabled,
        masked_units: &[],
        network: NetworkPolicy {
            ipv4_subnet: "192.0.2.0/24",
            ipv4_gateway: "192.0.2.1",
            ipv6_subnet: "2001:db8::/64",
            ipv6_gateway: "2001:db8::1",
        },
        requires_data_mount: false,
        services: vec![HostService {
            config: ServiceConfig::Pihole(skillet_pihole::DnsExposure::AllInterfaces),
            ui: None,
        }],
    };
    assert_eq!(
        profile.ui_services(),
        Vec::<skillet_caddy::UiService>::new()
    );
    assert_eq!(
        profile.credential_consumers(),
        [
            super::CredentialConsumer {
                credential: skillet_pihole::dns::CREDENTIAL,
                unit: skillet_pihole::dns::UNIT,
            },
            super::CredentialConsumer {
                credential: super::PIHOLE_WEB_PASSWORD_CREDENTIAL,
                unit: "pihole.service",
            }
        ]
    );
}

#[test]
fn smtp_is_shared_and_has_an_independent_credential_phase() {
    for host in ["clamps", "joey"] {
        let profile = super::profile_for_name(host).unwrap();
        assert_eq!(
            profile
                .services
                .iter()
                .filter(|service| service.name() == "smtp")
                .count(),
            1
        );
        assert_eq!(
            super::credentials_for_phase(host, super::HostApplyPhase::Smtp).unwrap(),
            [skillet_smtp::CREDENTIAL]
        );
        assert!(
            !super::credentials_for_phase(host, super::HostApplyPhase::Full)
                .unwrap()
                .contains(&skillet_smtp::CREDENTIAL)
        );
    }
}

#[test]
fn tailscale_exit_node_is_caller_selected_and_preferences_follow_readiness() {
    assert!(super::profile_for_name("clamps")
        .unwrap()
        .tailscale_exit_node());
    assert!(!super::profile_for_name("agent")
        .unwrap()
        .tailscale_exit_node());
    for enabled in [false, true] {
        let config = tailscale_config(
            "fixture-host",
            "fixture-key".into(),
            "/var/lib/data/tailscale",
            enabled,
        );
        let container = &config.extra_config["Container"];
        assert!(container.contains(&format!(
            "Environment=TS_EXTRA_ARGS=--advertise-exit-node={enabled}"
        )));
        assert!(container.contains(&"Environment=TS_AUTH_ONCE=true".into()));
        assert!(container.contains(&"Environment=TS_DEBUG_FIREWALL_MODE=nftables".into()));
        assert!(container.contains(&"Notify=healthy".into()));
        assert!(container.contains(&"HealthCmd=tailscale status --peers=false".into()));
        assert!(config.extra_config["Service"].contains(&format!("ExecStartPost=/usr/bin/podman exec tailscale tailscale set --advertise-exit-node={enabled}")));
    }
}

#[test]
fn joey_boot_template_and_credential_unit_match_the_profile() {
    let template = include_str!("../../../../butane/joey.bu");
    let image = include_str!("../../../../butane/includes/ucore-joey.bu");
    let unit = include_str!("../../../../butane/includes/skillet-full.bu");
    let profile = super::profile_for_name("joey").unwrap();
    assert!(template.contains("device: /dev/vda"));
    for include in [
        "data-storage",
        "resolver",
        "skillet",
        "skillet-full",
        "skillet-joey",
        "ucore-bootstrap",
        "ucore-joey",
    ] {
        assert!(template.contains(&format!("local: includes/{include}.bu")));
    }
    assert!(image.contains(profile.signed_image.unwrap()));
    assert!(image.contains("name: systemd-resolved.service\n      mask: true"));
    for credential in super::credentials_for_phase("joey", super::HostApplyPhase::Full).unwrap() {
        assert!(unit.contains(&format!("LoadCredentialEncrypted={credential}:/etc/credstore.encrypted/skillet/{credential}.cred")));
    }
    assert!(unit.contains("apply --host-file /etc/skillet/host --phase full"));
    assert!(super::profile_for_name("beezelbot").is_none());
}

#[test]
fn joey_full_apply_uses_shared_services_and_is_repeatable() {
    use skillet_core::{
        system::{AccountResource, GroupIdentity, UserIdentity},
        test_utils::MockFiles,
    };
    use std::{path::Path, sync::atomic::Ordering};
    let system = MockSystem::new();
    system.user_identities.lock().unwrap().insert(
        "giacomo".into(),
        UserIdentity {
            name: "giacomo".into(),
            uid: 1042,
            primary_gid: 2047,
        },
    );
    system.group_identities.lock().unwrap().insert(
        "giacomo".into(),
        GroupIdentity {
            name: "giacomo".into(),
            gid: 2047,
        },
    );
    system.ensure_group("pihole", Some(2000)).unwrap();
    system
        .ensure_user("pihole", Some(2000), Some(2000))
        .unwrap();
    let files = MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    for path in ["/etc/subuid", "/etc/subgid"] {
        files
            .files
            .lock()
            .unwrap()
            .insert(path.into(), b"giacomo:100000:65536\n".to_vec());
    }
    let mut credentials = CredentialInputs::default();
    credentials.insert(
        super::TAILSCALE_AUTH_KEY_CREDENTIAL,
        super::tailscale::EnrollmentInput::new("fixture-auth-key".into(), false)
            .payload()
            .unwrap(),
    );
    super::apply_host("joey", &system, &files, &credentials).unwrap();
    let restarts = system.restart_count.load(Ordering::SeqCst);
    let starts = system.start_count.load(Ordering::SeqCst);
    let before = files.files.lock().unwrap().clone();
    super::apply_host("joey", &system, &files, &credentials).unwrap();
    assert_eq!(*files.files.lock().unwrap(), before);
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
    assert_eq!(system.start_count.load(Ordering::SeqCst), starts);
    let pihole =
        String::from_utf8(before["/etc/containers/systemd/pihole.container"].clone()).unwrap();
    assert!(pihole.contains("Network=joey-pihole.network"));
    assert!(pihole.contains("Environment=FTLCONF_webserver_api_password=\n"));
    assert!(!pihole.contains("WEBPASSWORD_FILE"));
    assert!(!pihole.contains("Secret="));
    assert!(!pihole.lines().any(|line| line == "Network=joey.network"));
    let syncthing = String::from_utf8_lossy(&before["/etc/containers/systemd/syncthing.container"]);
    assert!(syncthing.contains("Network=joey-syncthing.network"));
    assert!(!syncthing.lines().any(|line| line == "Network=joey.network"));
    assert!(!syncthing
        .lines()
        .any(|line| line.starts_with("PublishPort=") && line.contains("8384")));
    let network =
        String::from_utf8_lossy(&before["/etc/containers/systemd/joey-syncthing.network"]);
    assert!(network.contains("Options=isolate=strict"));
    assert!(network.contains("Internal=false"));
    for protocol in ["tcp", "udp"] {
        assert!(pihole.contains(&format!("PublishPort=53:53/{protocol}")));
    }
    let tailscale =
        String::from_utf8(before["/etc/containers/systemd/tailscale.container"].clone()).unwrap();
    assert!(tailscale.contains("Network=host"));
    assert!(tailscale.contains("--advertise-exit-node=false"));
    assert!(!before.contains_key("/etc/containers/systemd/unifi.container"));
    assert!(!before.contains_key("/etc/containers/systemd/datadog-agent.container"));
    assert!(!before.contains_key("/etc/containers/systemd/cloudflare-ddns.container"));
}

#[test]
fn every_syncthing_caller_has_matching_private_file_browsing() {
    for profile in super::declared_profiles() {
        let syncthing = profile
            .services
            .iter()
            .find(|service| matches!(service.config, ServiceConfig::Syncthing { .. }));
        let files = profile
            .services
            .iter()
            .find(|service| matches!(service.config, ServiceConfig::FileBrowser { .. }));
        assert_eq!(syncthing.is_some(), files.is_some());
        if let Some(files) = files {
            let ui = files.ui.unwrap();
            assert_eq!(ui.name, "files");
            assert!(ui.tailnet_identity);
            assert_eq!(ui.upstream, "filebrowser");
            assert_eq!(ui.cross_site_get_paths, &["/api/resources/view"]);
            let plan = profile.acceptance_plan();
            let acceptance = plan
                .services
                .iter()
                .find(|service| service.unit == "filebrowser.service")
                .unwrap();
            assert_eq!(
                acceptance.health_probe,
                Some(crate::HealthProbe::FileBrowser)
            );
        }
    }
}

#[test]
fn ups_opt_in_is_hardware_scoped_without_vm_or_ui_requirements() {
    let clamps = super::profile_for_name("clamps").unwrap();
    assert!(clamps.supports_service("nut"));
    assert!(!super::profile_for_name("joey")
        .unwrap()
        .supports_service("nut"));
    let config = clamps
        .services
        .iter()
        .find_map(|service| {
            if let ServiceConfig::Nut(config) = service.config {
                Some(config)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        (config.name, config.vendor, config.product),
        ("cyberpower", 0x0764, 0x0501)
    );
    assert!(!clamps.ui_services().iter().any(|ui| ui.name == "nut"));
    assert!(!clamps
        .acceptance_plan()
        .services
        .iter()
        .any(|service| service.unit.starts_with("nut-")));
    assert!(!clamps
        .credential_consumers()
        .iter()
        .any(|consumer| consumer.unit.starts_with("nut-")));
}

#[test]
fn nut_metrics_follow_the_datadog_phase_and_same_host_declaration() {
    use skillet_core::{files::FileReadResource as _, test_utils::MockFiles};
    use std::{path::Path, sync::atomic::Ordering};
    for attached in [false, true] {
        let files = MockFiles::new();
        files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
        files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
        let system = MockSystem::new();
        if attached {
            system.usb_devices.lock().unwrap().insert((0x0764, 0x0501));
        }
        let mut credentials = CredentialInputs::default();
        credentials.insert("datadog_config", r#"{"version":1,"api_key":"00000000000000000000000000000000","site":"datadoghq.com","tags":["env:test"]}"#.into());
        super::apply_host_phase(
            "clamps",
            super::HostApplyPhase::Datadog,
            &system,
            &files,
            &credentials,
        )
        .unwrap();
        assert!(files
            .read_file(Path::new("/etc/systemd/system/skillet-nut-metrics.timer"))
            .unwrap()
            .is_some());
        let config = files
            .read_file(Path::new("/etc/skillet/datadog/conf.d/systemd.d/conf.yaml"))
            .unwrap()
            .unwrap();
        let config = String::from_utf8(config).unwrap();
        assert!(config.contains("skillet-nut-metrics.timer"));
        assert_eq!(config.contains("nut-driver@cyberpower.service"), attached);
        let before = system.restart_count.load(Ordering::SeqCst);
        super::apply_host_phase(
            "clamps",
            super::HostApplyPhase::Datadog,
            &system,
            &files,
            &credentials,
        )
        .unwrap();
        assert_eq!(system.restart_count.load(Ordering::SeqCst), before);
    }
}

#[test]
fn native_networking_is_separate_from_full_apply_and_container_acceptance() {
    use super::{credentials_for_phase, HostApplyPhase};
    for host in ["clamps", "joey"] {
        let profile = super::profile_for_name(host).unwrap();
        assert_eq!(
            profile.host_network_selection(),
            Some(skillet_network::Selection {
                wired: true,
                wifi: true,
            })
        );
        assert_eq!(
            credentials_for_phase(host, HostApplyPhase::Network).unwrap(),
            ["network_config"]
        );
        assert!(!credentials_for_phase(host, HostApplyPhase::Full)
            .unwrap()
            .contains(&"network_config"));
        assert!(profile
            .acceptance_plan()
            .services
            .iter()
            .all(|service| service.unit != "skillet-network-prepare.service"));
    }
    let files = skillet_core::test_utils::MockFiles::new();
    assert!(super::apply_host_phase(
        "clamps",
        HostApplyPhase::Network,
        &MockSystem::new(),
        &files,
        &CredentialInputs::default()
    )
    .is_err());
    assert!(files.files.lock().unwrap().is_empty());
}

#[test]
fn syncthing_canonical_and_alias_use_the_identity_gate_and_private_backend() {
    for profile in super::declared_profiles() {
        let Some(service) = profile
            .services
            .iter()
            .find(|service| matches!(service.config, ServiceConfig::Syncthing { .. }))
        else {
            continue;
        };
        let ui = service.ui.unwrap();
        assert!(ui.tailnet_identity);
        let upstreams = profile.ui_services();
        let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
            profile.id.as_str(),
            &skillet_caddy::UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: true,
            },
            &upstreams,
            Some("example.invalid"),
        )
        .unwrap();
        sites.tailnet_users = vec!["alice@example.invalid".into()];
        let site = sites
            .services
            .iter()
            .find(|site| site.name == "syncthing")
            .unwrap();
        for hostname in std::iter::once(&site.hostname).chain(&site.aliases) {
            let section = sites
                .render()
                .split(&format!("\n{hostname} {{"))
                .nth(1)
                .unwrap()
                .split("\n}\n")
                .next()
                .unwrap()
                .to_owned();
            assert!(section.contains("forward_auth unix//run/skillet-tailnet-ui/auth.sock"));
            assert!(section.find("forward_auth").unwrap() < section.find("reverse_proxy").unwrap());
            assert!(section.contains("request_header -X-Skillet-User"));
        }
        let expected = skillet_caddy::private_network(profile.id.as_str(), ui.name).unit_name;
        let plan = profile.acceptance_plan();
        assert_eq!(
            plan.services
                .iter()
                .find(|service| service.unit == "syncthing.service")
                .unwrap()
                .network_mode
                .as_deref(),
            Some(expected.as_str())
        );
        let mut stale = sites.clone();
        stale
            .services
            .iter_mut()
            .find(|site| site.name == "syncthing")
            .unwrap()
            .tailnet_identity = false;
        assert!(skillet_caddy::CaddySites::parse(
            &serde_json::to_string(&stale).unwrap(),
            profile.id.as_str(),
            &upstreams
        )
        .is_err());
    }
}

#[test]
fn homeassistant_exports_share_the_declared_syncthing_identity_and_file_scope() {
    let profile = super::profile_for_name("clamps").unwrap();
    let backup = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::HomeAssistant(config) => Some(config),
            _ => None,
        })
        .unwrap();
    let syncthing = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::Syncthing {
                files_path,
                data_path,
                data_owner,
                data_group,
                ..
            } => Some((files_path, data_path, data_owner, data_group)),
            _ => None,
        })
        .unwrap();
    assert_eq!(backup.files_root, syncthing.0);
    assert_eq!(backup.backup_subvolume, syncthing.1);
    assert_eq!(backup.owner, syncthing.2);
    assert_eq!(backup.group, syncthing.3);
    let other = super::profile_for_name("joey").unwrap();
    assert!(!other.supports_service("homeassistant"));
}

#[test]
fn public_plex_readiness_follows_native_claim_state_only() {
    let profile = super::profile_for_name("donbot").unwrap();
    let files = skillet_core::test_utils::MockFiles::new();
    let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    super::project_ui_readiness(&profile, &files, &mut sites).unwrap();
    assert!(
        sites
            .services
            .iter()
            .find(|site| site.name == "plex")
            .unwrap()
            .setup_pending
    );
    assert!(sites
        .services
        .iter()
        .filter(|site| site.name != "plex" && site.name != "jellyfin")
        .all(|site| !site.setup_pending));
    files.files.lock().unwrap().insert(
        "/var/lib/data/plex/config/Library/Application Support/Plex Media Server/Preferences.xml"
            .into(),
        b"<Preferences PlexOnlineToken=\"synthetic-token\"/>".to_vec(),
    );
    super::project_ui_readiness(&profile, &files, &mut sites).unwrap();
    assert!(
        !sites
            .services
            .iter()
            .find(|site| site.name == "plex")
            .unwrap()
            .setup_pending
    );
}

#[test]
fn gokapi_is_opt_in_with_one_private_backend_and_separate_sharing_names() {
    let profile = super::profile_for_name("donbot").unwrap();
    let ui = profile.ui_services();
    let selected = ui.iter().find(|service| service.name == "gokapi").unwrap();
    assert!(selected.tailnet_identity);
    assert_eq!(selected.public_names, Vec::<String>::new());
    assert_eq!(selected.sharing.as_ref().unwrap().names, ["send"]);
    let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &ui,
        Some("example.invalid"),
    )
    .unwrap();
    sites.tailnet_users = vec!["owner@example.invalid".into()];
    assert!(super::gokapi_settings(&sites, "unlisted@example.invalid").is_err());
    let settings = super::gokapi_settings(&sites, "owner@example.invalid").unwrap();
    assert_eq!(settings.public_url, "https://send.example.invalid/");
    assert_eq!(profile.dashboard_group("gokapi"), skillet_homer::FILES);
    let acceptance = profile.acceptance_plan();
    let service = acceptance
        .services
        .iter()
        .find(|service| service.unit == "gokapi.service")
        .unwrap();
    assert_eq!(service.listeners, Vec::<super::AcceptanceListener>::new());
    assert_eq!(
        service.network_mode.as_deref(),
        Some(
            skillet_caddy::private_network("donbot", "gokapi")
                .unit_name
                .as_str()
        )
    );
    let config = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::Gokapi(config) => Some(config),
            _ => None,
        })
        .unwrap();
    let system = MockSystem::new();
    system.ensure_group(config.group, Some(3001)).unwrap();
    system
        .ensure_user(config.owner, Some(2001), Some(3001))
        .unwrap();
    let files = skillet_core::test_utils::MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    files.record_btrfs_subvolume(Path::new(config.backup_subvolume));
    let mut credentials = CredentialInputs::default();
    credentials.insert(
        super::CADDY_SITES_CREDENTIAL,
        serde_json::to_string(&sites).unwrap(),
    );
    credentials.insert(
        skillet_gokapi::ADMIN_CREDENTIAL,
        "owner@example.invalid".into(),
    );
    super::apply_host_phase(
        "donbot",
        super::HostApplyPhase::Gokapi,
        &system,
        &files,
        &credentials,
    )
    .unwrap();
    let generated = files.files.lock().unwrap();
    let unit = String::from_utf8_lossy(&generated["/etc/containers/systemd/gokapi.container"]);
    assert!(unit.contains("Network=donbot-gokapi.network"));
    assert!(unit.contains("EnvironmentFile=/run/skillet/gokapi/proxy.env"));
    let initializer = String::from_utf8_lossy(
        &generated["/etc/systemd/system/skillet-gokapi-initialize.service"],
    );
    assert!(initializer.contains("Requires=donbot-gokapi-network.service"));
    for host in ["clamps", "joey"] {
        assert!(!super::profile_for_name(host)
            .unwrap()
            .supports_service("gokapi"));
    }
    assert!(
        !super::credentials_for_phase("donbot", super::HostApplyPhase::Full)
            .unwrap()
            .contains(&skillet_gokapi::ADMIN_CREDENTIAL)
    );
}

fn assert_donbot_server_panel(servers: &[yaml_serde::Value]) {
    for (name, url) in [
        ("Clamps", "https://clamps.ui.example.invalid"),
        ("Joey", "https://joey.ui.example.invalid"),
        ("Roberto", "https://roberto.ui.example.invalid"),
    ] {
        assert!(servers
            .iter()
            .any(|item| item["name"] == name && item["url"] == url));
    }
}

#[test]
fn donbot_regroups_legacy_dashboard_links_once() {
    let profile = super::profile_for_name("donbot").unwrap();
    let input = r"services:
  - name: Home & Infra
    items:
      - {name: Home Assistant, url: https://homeassistant.clamps.ui.example.invalid}
      - {name: Home Assistant (Public), url: https://home.example.invalid}
      - {name: Double Pi-hole, url: https://pihole.example.invalid}
      - {name: pihole, type: PiHole, url: https://pihole.donbot.ui.example.invalid/admin/}
";
    let yaml = profile.regroup_dashboard(input).unwrap();
    assert_eq!(profile.regroup_dashboard(&yaml).unwrap(), yaml);
    assert!(!yaml.contains("homeassistant.clamps."));
    assert_eq!(yaml.matches("Home Assistant").count(), 1);
    assert!(yaml.contains("DNS Management"));
    assert!(yaml.contains("https://home.example.invalid"));
}

#[test]
fn donbot_homer_groups_and_labels_hide_the_public_gokapi_landing_page() {
    let profile = super::profile_for_name("donbot").unwrap();
    let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    sites.google_oauth = Some(skillet_caddy::dual_access::GoogleCredentials::parse(
        r#"{"client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture","cookie_secret":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}"#,
    ).unwrap());
    let links = super::dashboard_links(&profile, &sites).unwrap();
    let yaml = skillet_homer::render("donbot", &links).unwrap();
    let document: yaml_serde::Value = yaml_serde::from_str(&yaml).unwrap();
    let groups = document["services"].as_sequence().unwrap();
    let items = |section: &str| {
        groups
            .iter()
            .find(|group| group["name"] == section)
            .unwrap()["items"]
            .as_sequence()
            .unwrap()
    };
    let gokapi = items(skillet_homer::FILES)
        .iter()
        .find(|item| item["name"] == "Send and Receive")
        .unwrap();
    assert_eq!(
        gokapi["url"],
        "https://gokapi.donbot.ui.example.invalid/admin"
    );
    assert_eq!(gokapi["logo"], "assets/custom/gokapi.png");
    assert_eq!(
        profile.dashboard_card("Gokapi"),
        profile.dashboard_card("gokapi")
    );
    for name in [
        "syncthing",
        "syncthing-personal",
        "Prowlarr (Indexer)",
        "sabnzbd",
    ] {
        assert!(items(skillet_homer::ADMIN_PANELS)
            .iter()
            .any(|item| item["name"] == name));
    }
    for name in ["Sonarr (Series)", "Radarr (Movies)", "Lidarr (Music)"] {
        assert!(items(skillet_homer::MEDIA)
            .iter()
            .any(|item| item["name"] == name));
    }
    assert!(items(skillet_homer::APPLICATIONS)
        .iter()
        .any(|item| item["name"] == "Joplin (Notes)"));
    assert!(items(skillet_homer::APPLICATIONS)
        .iter()
        .any(|item| item["name"] == "Home Assistant"
            && item["url"] == "https://home.example.invalid"
            && item["logo"] == "assets/custom/homeassistant.svg"));
    assert!(!yaml.contains("homeassistant.clamps."));
    assert!(!yaml.contains("Home Assistant (Public)"));
    assert!(items(skillet_homer::APPLICATIONS)
        .iter()
        .any(|item| item["name"] == "DNS Management"));
    assert!(items(skillet_homer::ADMIN_PANELS)
        .iter()
        .any(|item| item["name"] == "pihole" && item["type"] == "PiHole"));
    assert_donbot_server_panel(items("Server"));
    let pilot = sites
        .render_dual_access(profile.dual_access_services)
        .unwrap();
    assert!(pilot.contains("example.invalid {"));
    assert!(pilot.contains("www.example.invalid {"));
    assert!(pilot.contains("redir https://donbot.ui.example.invalid{uri} 308"));
    assert!(pilot.contains("redir https://homeassistant.donbot.ui.example.invalid{uri} 308"));
    let relay = pilot
        .split("\nhomeassistant.donbot.ui.example.invalid {")
        .nth(1)
        .unwrap();
    let auth = relay
        .find("reverse_proxy skillet-oauth2-proxy:4180")
        .unwrap();
    let proxy = relay
        .find("reverse_proxy https://homeassistant.clamps.ui.example.invalid")
        .unwrap();
    assert!(auth < proxy);
    assert!(!relay[..proxy].contains("@dual_tailnet"));
    assert!(!yaml.contains("gokapi-sharing"));
    assert!(sites
        .services
        .iter()
        .any(|site| site.name == "gokapi-sharing"));
    assert_eq!(profile.regroup_dashboard(&yaml).unwrap(), yaml);
}

#[test]
fn donbot_personal_sync_is_explicit_and_does_not_expand_shared_file_browsing() {
    let profile = super::profile_for_name("donbot").unwrap();
    let personal = profile
        .services
        .iter()
        .find(|service| service.name() == "syncthing-personal")
        .unwrap();
    assert!(matches!(
        personal.config,
        super::ServiceConfig::Syncthing {
            instance: skillet_syncthing::Instance::Personal,
            data_path: "/home/giacomo/.local/syncthing",
            data_owner: "giacomo",
            ..
        }
    ));
    assert!(personal.ui.unwrap().tailnet_identity);
    assert_eq!(
        profile
            .services
            .iter()
            .filter(|s| s.name() == "filebrowser")
            .count(),
        1
    );
    assert_eq!(
        personal.credential_consumers()[0].credential,
        "syncthing_personal_initial"
    );
    let acceptance = profile.acceptance_plan();
    let personal = acceptance
        .services
        .iter()
        .find(|s| s.unit == "syncthing-personal.service")
        .unwrap();
    assert_eq!(personal.listeners.len(), 2);
    assert!(personal
        .listeners
        .iter()
        .all(|listener| listener.port == 22202));
    let shared = acceptance
        .services
        .iter()
        .find(|s| s.unit == "syncthing.service")
        .unwrap();
    assert!(shared
        .listeners
        .iter()
        .all(|listener| listener.port == 22000));
    for host in ["clamps", "joey"] {
        assert!(!super::profile_for_name(host)
            .unwrap()
            .supports_service("syncthing-personal"));
    }
}

#[test]
fn shared_baseline_grants_et_on_available_lans_without_restricting_ssh() {
    use skillet_core::{
        firewall::{FirewallPort, FirewallProtocol},
        test_utils::MockFiles,
    };
    use std::sync::atomic::Ordering;
    let system = MockSystem::new();
    let files = MockFiles::new();
    super::apply_base(&system, &files, &super::profile_for_name("clamps").unwrap()).unwrap();
    assert_eq!(
        *system.firewall_ports.lock().unwrap(),
        std::collections::HashSet::from([FirewallPort {
            port: 2022,
            protocol: FirewallProtocol::Tcp
        }])
    );
    let restarts = system.restart_count.load(Ordering::SeqCst);
    super::apply_base(&system, &files, &super::profile_for_name("clamps").unwrap()).unwrap();
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
}

#[test]
fn normal_reboot_is_opt_in_and_installed_without_activation() {
    use skillet_core::files::FileReadResource;
    use skillet_core::system::ServiceResource;
    for (host, enabled, calendar) in [
        ("clamps", true, "*-*-* 06:30:00 Europe/Paris"),
        ("joey", true, "*-*-* 01:30:00 Europe/Madrid"),
        ("roberto", true, "*-*-* 03:00:00 Europe/Madrid"),
    ] {
        let profile = super::profile_for_name(host).unwrap();
        assert_eq!(profile.supports_service("reboot"), enabled);
        assert!(!profile.supports_service("kexec"));
        assert!(!profile.supports_service("weekly-reboot"));
        let system = MockSystem::new();
        let files = skillet_core::test_utils::MockFiles::new();
        super::install_kexec(&system, &files, &profile).unwrap();
        let timer = files
            .read_file(Path::new(skillet_kexec::service::UPDATE_TIMER_DROPIN))
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&timer).contains(&format!("OnCalendar={calendar}")));

        let content = files
            .read_file(&Path::new("/etc/systemd/system").join(skillet_kexec::service::NORMAL_UNIT))
            .unwrap();
        assert_eq!(content.is_some(), enabled);
        assert_eq!(
            system
                .service_is_active(skillet_kexec::service::WEEKLY_TIMER)
                .unwrap(),
            host == "donbot"
        );
        if let Some(content) = content {
            assert!(String::from_utf8_lossy(&content)
                .contains("/usr/bin/skillet kexec firmware-reboot"));
        }
        assert!(!profile.acceptance_plan().services.iter().any(|s| matches!(
            s.unit.as_str(),
            skillet_kexec::service::UNIT | skillet_kexec::service::NORMAL_UNIT
        )));
        assert!(!system
            .services
            .lock()
            .unwrap()
            .contains_key(skillet_kexec::service::NORMAL_UNIT));
    }
}

#[test]
fn donbot_weekly_reboot_hands_off_to_kexec_only_at_its_weekly_time() {
    use skillet_core::files::FileReadResource;
    use skillet_core::system::ServiceResource;
    use std::sync::atomic::Ordering;

    let profile = super::profile_for_name("donbot").unwrap();
    let weekly = profile
        .services
        .iter()
        .find_map(|service| match service.config {
            ServiceConfig::WeeklyReboot {
                staging_calendar,
                reboot_calendar,
                handoff,
            } => Some((staging_calendar, reboot_calendar, handoff)),
            _ => None,
        })
        .expect("Donbot weekly reboot declaration");
    assert_eq!(
        weekly,
        (
            "*-*-* 05:30:00 Europe/Madrid",
            "Tue *-*-* 06:30:00 Europe/Madrid",
            skillet_kexec::service::WeeklyHandoff::Kexec,
        )
    );
    assert!(profile.supports_service("weekly-reboot"));
    assert!(!profile.supports_service("kexec"));
    assert!(!profile.supports_service("reboot"));

    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    super::install_kexec(&system, &files, &profile).unwrap();

    let timer_path = Path::new("/etc/systemd/system").join(skillet_kexec::service::WEEKLY_TIMER);
    let timer =
        String::from_utf8(files.read_file(&timer_path).unwrap().expect("weekly timer")).unwrap();
    assert!(timer.contains("OnCalendar=Tue *-*-* 06:30:00 Europe/Madrid"));
    assert!(timer.contains(&format!("Unit={}", skillet_kexec::service::UNIT)));

    let staging_timer = files
        .read_file(Path::new(skillet_kexec::service::UPDATE_TIMER_DROPIN))
        .unwrap()
        .expect("daily staging timer drop-in");
    assert!(
        String::from_utf8_lossy(&staging_timer).contains("OnCalendar=*-*-* 05:30:00 Europe/Madrid")
    );
    let update_service_dropin = files
        .read_file(Path::new(skillet_kexec::service::UPDATE_DROPIN))
        .unwrap()
        .expect("empty automatic activation hook drop-in");
    assert_eq!(
        String::from_utf8_lossy(&update_service_dropin),
        "[Unit]\nOnSuccess=\n"
    );
    assert!(!system
        .service_is_active(skillet_kexec::service::UNIT)
        .unwrap());
    assert!(!system
        .service_is_active(skillet_kexec::service::TIMER)
        .unwrap());
    assert!(!system
        .service_is_active(skillet_kexec::service::REBOOT_TIMER)
        .unwrap());
    // Installing the weekly policy leaves the operator's reboot hold in force.
    assert!(!system
        .service_is_active(skillet_kexec::service::WEEKLY_TIMER)
        .unwrap());

    let starts = system.start_count.load(Ordering::SeqCst);
    let restarts = system.restart_count.load(Ordering::SeqCst);
    super::install_kexec(&system, &files, &profile).unwrap();
    assert_eq!(system.start_count.load(Ordering::SeqCst), starts);
    assert_eq!(system.restart_count.load(Ordering::SeqCst), restarts);
    assert!(!system
        .service_is_active(skillet_kexec::service::UNIT)
        .unwrap());
}

#[test]
fn weekly_reboot_rejects_a_second_reboot_mode() {
    let mut profile = super::profile_for_name("donbot").unwrap();
    profile.services.push(HostService {
        config: ServiceConfig::NormalReboot {
            staging_calendar: "*-*-* 04:00:00 Europe/Madrid",
        },
        ui: None,
    });
    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    assert!(super::install_kexec(&system, &files, &profile).is_err());
}

#[test]
fn base_apply_installs_clamps_activation_without_starting_it() {
    use skillet_core::files::FileReadResource;
    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    super::apply_host_phase(
        "clamps",
        super::HostApplyPhase::Base,
        &system,
        &files,
        &CredentialInputs::default(),
    )
    .unwrap();
    assert!(files
        .read_file(&Path::new("/etc/systemd/system").join(skillet_kexec::service::NORMAL_UNIT))
        .unwrap()
        .is_some());
    assert!(!system
        .services
        .lock()
        .unwrap()
        .contains_key(skillet_kexec::service::NORMAL_UNIT));
}

#[test]
fn unifi_backup_storage_follows_selected_shared_syncthing() {
    let clamps = super::profile_for_name("clamps").unwrap();
    let config = clamps.unifi_backup_config().unwrap();
    assert_eq!(
        config.destination(),
        std::path::Path::new("/var/lib/data/syncthing/data/backups/unifi")
    );
    for host in ["joey", "donbot"] {
        assert!(super::profile_for_name(host)
            .unwrap()
            .unifi_backup_config()
            .is_none());
    }
}

#[test]
fn local_unifi_readiness_is_a_bounded_optional_ha_startup_dependency() {
    let files = skillet_core::test_utils::MockFiles::new();
    let system = MockSystem::new();
    let mut profile = super::profile_for_name("clamps").unwrap();
    super::unifi_dependency::install(&system, &files, &profile).unwrap();
    let path = Path::new("/etc/systemd/system/homeassistant.service.d/50-skillet-unifi-ready.conf");
    let content = skillet_core::files::FileReadResource::read_file(&files, path)
        .unwrap()
        .unwrap();
    let content = String::from_utf8(content).unwrap();
    assert!(content.contains("Wants=skillet-unifi-ready.service"));
    assert!(content.contains("After=skillet-unifi-ready.service"));
    assert!(!content.contains("Requires="));
    assert!(!content.contains("PartOf="));
    profile
        .services
        .retain(|service| !matches!(service.config, ServiceConfig::Unifi));
    system
        .fail_reload_once
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(super::unifi_dependency::install(&system, &files, &profile).is_err());
    super::unifi_dependency::install(&system, &files, &profile).unwrap();
    assert_eq!(
        skillet_core::files::FileReadResource::read_file(
            &files,
            Path::new("/var/lib/skillet/unifi-ready/ha.applied")
        )
        .unwrap()
        .unwrap(),
        b"disabled"
    );
    assert!(
        skillet_core::files::FileReadResource::read_file(&files, path)
            .unwrap()
            .is_none()
    );
    assert!(skillet_unifi::readiness::CONTENT.contains("TimeoutStartSec=210"));
    assert!(skillet_unifi::readiness::CONTENT.contains("--network=host --read-only --cap-drop=all"));
    assert!(skillet_unifi::readiness::CONTENT
        .contains("ExecStopPost=/usr/bin/podman rm --force --ignore"));
    assert!(!skillet_unifi::readiness::CONTENT.contains("[Install]"));
    assert!(!skillet_unifi::readiness::CONTENT.contains("Restart=always"));
}

#[test]
fn donbot_dual_access_inventory_is_limited_to_the_pilot_suffix() {
    use skillet_caddy::{dual_access::DnsInventory, CaddySites, UiEnvironment};
    let donbot = super::profile_for_name("donbot").unwrap();
    let pilot = &["homer", "files"];
    assert!(donbot
        .dual_access_services
        .contains(&skillet_caddy::pihole_dashboard::SERVICE));
    assert_eq!(
        donbot.dual_access_services.len() - 1,
        donbot
            .ui_services()
            .iter()
            .filter(|ui| ui.tailnet_identity)
            .count()
    );
    let mut sites = CaddySites::from_host_with_zone(
        "donbot",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &donbot.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let inventory = DnsInventory::from_sites(&sites, pilot).unwrap();
    assert_eq!(inventory.suffix, "donbot.ui.example.invalid");
    assert_eq!(inventory.login_hostname, "auth.donbot.ui.example.invalid");
    assert_eq!(
        inventory.ui_hostnames.into_iter().collect::<Vec<_>>(),
        [
            "donbot.ui.example.invalid",
            "files.donbot.ui.example.invalid",
            "homer.donbot.ui.example.invalid",
        ]
    );
    assert!(DnsInventory::from_sites(&sites, &["plex"]).is_err());
    let addresses = [
        "100.64.0.1".parse().unwrap(),
        "fd7a:115c:a1e0::1".parse().unwrap(),
    ];
    let inventory = DnsInventory::from_sites(&sites, pilot).unwrap();
    let hosts = inventory.pihole_hosts(&addresses).unwrap();
    assert_eq!(hosts.len(), 8);
    assert!(hosts.contains(&"100.64.0.1 files.donbot.ui.example.invalid".into()));
    assert!(inventory
        .pihole_hosts(&["192.0.2.1".parse().unwrap()])
        .is_err());
    let (oauth, users) = skillet_caddy::dual_access::google_proxy_config(
        &inventory,
        &["test@example.invalid".into()],
    )
    .unwrap();
    assert!(oauth.contains("https://auth.donbot.ui.example.invalid/oauth2/callback"));
    assert_eq!(users, "test@example.invalid\n");
    let rendered = sites.render_dual_access(pilot).unwrap();
    assert_eq!(rendered.matches("reverse_proxy @dual_public").count(), 3);
    assert_eq!(rendered.matches("forward_auth @dual_tailnet").count(), 3);
    assert_eq!(
        rendered
            .matches("@login path /oauth2/start /oauth2/callback")
            .count(),
        1
    );
    assert!(!sites.render().contains("skillet-oauth2-proxy"));
    sites.services[0].aliases.push(inventory.login_hostname);
    assert!(DnsInventory::from_sites(&sites, pilot).is_err());
}

#[test]
fn public_et_ingress_is_declared_only_by_donbot() {
    use skillet_core::test_utils::MockFiles;

    for host in ["clamps", "joey", "donbot", "agent"] {
        let system = MockSystem::new();
        let files = MockFiles::new();
        let profile = super::profile_for_name(host).unwrap();
        super::apply_base(&system, &files, &profile).unwrap();
        super::apply_base(&system, &files, &profile).unwrap();
        let expected = if host == "donbot" {
            std::collections::HashSet::from([("FedoraServer".to_string(), super::ET_PORT)])
        } else {
            std::collections::HashSet::new()
        };
        assert_eq!(
            *system.firewall_zone_ports.lock().unwrap(),
            expected,
            "{host}"
        );
    }
}

#[test]
fn idrac_recovery_stages_only_on_selected_hosts_and_requires_operator_settings() {
    use skillet_core::files::{FileMutationResource, FileReadResource, Ownership};
    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    let unit = "skillet-idrac-recovery.service";
    let policy = Path::new("/etc/skillet/idrac-recovery/skillet-idrac-recovery.cil");
    assert!(super::profile_for_name("clamps").unwrap().idrac_recovery);
    for other in ["joey", "donbot"] {
        assert!(!super::profile_for_name(other).unwrap().idrac_recovery);
    }
    super::idrac_recovery::install(&system, &files).unwrap();
    assert!(files.read_file(policy).unwrap().is_some());
    assert!(!system.services.lock().unwrap().contains_key(unit));
    assert!(super::idrac_recovery::dashboard_link(&files)
        .unwrap()
        .is_none());

    files
        .ensure_file(
            Path::new("/etc/skillet/idrac-recovery/web.env"),
            b"RECOVERY_ORIGIN=https://control.example.test\n",
            Some(0o640),
            &Ownership::named(Some("root"), Some("idrac-recovery")),
        )
        .unwrap();
    super::idrac_recovery::install(&system, &files).unwrap();
    let link = super::idrac_recovery::dashboard_link(&files)
        .unwrap()
        .unwrap();
    assert_eq!(link.name, "Donbot Recovery");
    assert_eq!(link.group, skillet_homer::HOME_INFRA);
    assert_eq!(link.hostname, "control.example.test");
    assert!(system.services.lock().unwrap().contains_key(unit));
    assert!(files
        .read_file(Path::new("/var/lib/skillet/idrac-recovery/applied"))
        .unwrap()
        .is_some());
}

#[test]
fn roberto_reuses_joeys_services_with_dhcp_and_tailnet_dns() {
    let joey = super::profile_for_name("joey").unwrap();
    let roberto = super::profile_for_name("roberto").unwrap();
    assert_eq!(
        roberto
            .services
            .iter()
            .map(HostService::name)
            .collect::<Vec<_>>(),
        joey.services
            .iter()
            .map(HostService::name)
            .filter(|name| *name != "network")
            .collect::<Vec<_>>()
    );
    assert!(roberto.host_network_selection().is_none());
    assert!(roberto.public_et_zone.is_none());
    assert_eq!(roberto.dual_access_services, &[] as &[&str]);
    assert_eq!(roberto.signed_image, Some("ghcr.io/gbagnoli/ucore-roberto"));
    assert!(roberto.services.iter().any(|service| matches!(
        service.config,
        ServiceConfig::Pihole(skillet_pihole::DnsExposure::TailnetOnly)
    )));
    assert!(roberto.services.iter().any(|service| matches!(
        service.config,
        ServiceConfig::Datadog {
            production_region: "italy",
            ..
        }
    )));
}

#[test]
fn donbot_arr_manager_scope_is_guest_owned_and_limited_to_media_tools() {
    let profile = super::profile_for_name("donbot").unwrap();
    let services = profile.ui_services();
    let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &services,
        Some("example.invalid"),
    )
    .unwrap();
    let payload = serde_json::to_string(&sites).unwrap();
    sites
        .enable_arr_manager(profile.arr_manager_services)
        .unwrap();
    assert_eq!(serde_json::to_string(&sites).unwrap(), payload);
    assert!(skillet_caddy::CaddySites::parse(&payload, "donbot", &services).is_ok());
    let header = "header_up X-Skillet-Tag-Scope arr-manager";
    for rendered in [
        sites.render(),
        sites
            .render_dual_access(profile.dual_access_services)
            .unwrap(),
    ] {
        for service in [
            "sonarr",
            "radarr",
            "lidarr",
            "prowlarr",
            "sabnzbd",
            "homer",
            "airtrail",
            "files",
            "syncthing",
        ] {
            let site = rendered
                .split_once(&format!("\n{service}.donbot.ui.example.invalid {{"))
                .unwrap()
                .1
                .split("\n}\n")
                .next()
                .unwrap();
            assert!(
                site.contains("request_header -X-Skillet-Tag-Scope"),
                "{service}"
            );
            assert_eq!(
                site.contains(header),
                profile.arr_manager_services.contains(&service),
                "{service}"
            );
            if let Some((before_google, google)) = site.split_once("reverse_proxy @dual_public") {
                assert_eq!(
                    before_google.contains(header),
                    profile.arr_manager_services.contains(&service)
                );
                assert!(!google.contains(header));
            }
        }
    }
    assert!(sites.enable_arr_manager(&["plex"]).is_err());
}

#[test]
fn clamps_accepts_replica_payload_with_optional_zigbee() {
    use skillet_caddy::{pihole_dashboard, CaddySites, UiEnvironment};
    let profile = super::profile_for_name("clamps").unwrap();
    let zigbee = profile.zigbee_ui().unwrap();
    let mut services = profile.ui_services();
    services.push(zigbee.clone());
    let mut sites = CaddySites::from_host_with_zone(
        "clamps",
        &UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: false,
        },
        &services,
        Some("example.invalid"),
    )
    .unwrap();
    sites.version = 14;
    sites.dashboard_vips = Some(pihole_dashboard::ServiceAddresses {
        ipv4: "100.64.0.1".parse().unwrap(),
        ipv6: "fd7a:115c:a1e0::1".parse().unwrap(),
    });
    let payload = serde_json::to_string(&sites).unwrap();
    let parsed = super::parse_profile_caddy_sites(&payload, &profile, vec![zigbee]).unwrap();
    assert_eq!(parsed, sites);
}

#[test]
fn donbot_accepts_caddy_payloads_from_before_the_pihole_dashboard() {
    use skillet_caddy::{pihole_dashboard, CaddySites, UiEnvironment};
    let profile = super::profile_for_name("donbot").unwrap();
    let mut services = profile.ui_services();
    for includes_dashboard in [true, false] {
        let sites = CaddySites::from_host_with_zone(
            "donbot",
            &UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: true,
            },
            &services,
            Some("example.invalid"),
        )
        .unwrap();
        let payload = serde_json::to_string(&sites).unwrap();
        let mut parsed = super::parse_profile_caddy_sites(&payload, &profile, Vec::new()).unwrap();
        parsed
            .select_pihole_dashboard(profile.pihole_dashboard)
            .unwrap();
        assert_eq!(
            parsed.render().contains("handle /api1/*"),
            includes_dashboard
        );
        services.retain(|service| service.name != pihole_dashboard::SERVICE);
    }
}

#[test]
fn each_homer_links_to_one_combined_dashboard_and_keeps_native_pihole() {
    for host in ["donbot", "clamps", "joey", "roberto"] {
        let profile = super::profile_for_name(host).unwrap();
        let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
            host,
            &skillet_caddy::UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: false,
            },
            &profile.ui_services(),
            Some("example.invalid"),
        )
        .unwrap();
        if host == "donbot" {
            sites.dashboard_vips = Some(skillet_caddy::pihole_dashboard::ServiceAddresses {
                ipv4: "100.64.0.1".parse().unwrap(),
                ipv6: "fd7a:115c:a1e0::1".parse().unwrap(),
            });
        }
        let links = super::dashboard_links(&profile, &sites).unwrap();
        let dashboard: Vec<_> = links
            .iter()
            .filter(|link| {
                link.name
                    == if host == "donbot" {
                        "DNS Management"
                    } else {
                        "Double Pi-hole"
                    }
            })
            .collect();
        assert_eq!(dashboard.len(), 1);
        assert_eq!(
            dashboard[0].hostname,
            if host == "donbot" {
                "pihole.example.invalid"
            } else {
                "double-pihole.donbot.ui.example.invalid"
            }
        );
        assert!(links.iter().any(|link| link.service_type == Some("PiHole")));
    }
}

#[test]
fn home_homer_lists_public_and_private_dashboard_destinations() {
    for host in ["clamps", "joey", "donbot"] {
        let profile = super::profile_for_name(host).unwrap();
        let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
            host,
            &skillet_caddy::UiEnvironment {
                ui_domain: "ui.example.invalid".into(),
                acme_staging: false,
            },
            &profile.ui_services(),
            Some("example.invalid"),
        )
        .unwrap();
        sites.version = 16;
        sites.dashboard_vips = Some(skillet_caddy::pihole_dashboard::ServiceAddresses {
            ipv4: "100.64.0.1".parse().unwrap(),
            ipv6: "fd7a:115c:a1e0::1".parse().unwrap(),
        });
        let links = super::dashboard_links(&profile, &sites).unwrap();
        let public = links
            .iter()
            .find(|link| link.hostname == "pihole.example.invalid")
            .unwrap();
        if host == "donbot" {
            assert_eq!(public.group, skillet_homer::APPLICATIONS);
            assert_eq!(public.name, "DNS Management");
        }
        let private = links
            .iter()
            .find(|link| link.hostname == "pihole-home.ui.example.invalid")
            .unwrap();
        assert_eq!(private.group, skillet_homer::ADMIN_PANELS);
        assert_eq!(private.name, "DNS Management (Private)");
        let yaml = skillet_homer::render(host, &links).unwrap();
        assert_eq!(profile.regroup_dashboard(&yaml).unwrap(), yaml);
    }
}

#[test]
fn donbot_dreeve_apply_starts_web_and_backup_before_garmin_enrollment() {
    let profile = super::profile_for_name("donbot").unwrap();
    let mut sites = skillet_caddy::CaddySites::from_host_with_zone(
        "donbot",
        &skillet_caddy::UiEnvironment {
            ui_domain: "ui.example.invalid".into(),
            acme_staging: true,
        },
        &profile.ui_services(),
        Some("example.invalid"),
    )
    .unwrap();
    let email = "owner@example.invalid";
    sites.tailnet_users = vec![email.into()];
    sites.google_oauth = Some(
        skillet_caddy::dual_access::GoogleCredentials::parse(
            &serde_json::json!({
                "client_id": "fixture.apps.googleusercontent.com",
                "client_secret": "fixture",
                "cookie_secret": "a".repeat(43)
            })
            .to_string(),
        )
        .unwrap(),
    );
    assert!(super::dreeve_dashboard_link(&sites).unwrap().is_none());
    let sites = sites
        .with_dreeve(skillet_caddy::dreeve::Policy {
            primary: skillet_caddy::dreeve::Identity {
                google: email.into(),
                tailnet: email.into(),
            },
            secondary: None,
            publish_short_alias: false,
        })
        .unwrap();
    assert_dreeve_dashboard_links(&profile, &sites);
    let mut credentials = CredentialInputs::default();
    credentials.insert(
        super::CADDY_SITES_CREDENTIAL,
        serde_json::to_string(&sites).unwrap(),
    );
    credentials.insert(
        skillet_dreeve::CREDENTIAL,
        serde_json::to_string(&skillet_dreeve::Deployment {
            version: 1,
            primary: skillet_dreeve::ApplicationAccount {
                admin_username: "fixture".into(),
                admin_password_hash: format!("$2y$12${}", "A".repeat(53)),
                google_oidc: None,
                app_secret: "a".repeat(64),
                garmin_email: String::new(),
                garmin_since: "-30d".into(),
            },
            secondary: None,
        })
        .unwrap(),
    );
    let system = MockSystem::new();
    let files = skillet_core::test_utils::MockFiles::new();
    files.record_btrfs_mount(Path::new("/var"), "/dev/test", "/", "btrfs");
    files.record_btrfs_mount(Path::new("/var/lib/data"), "/dev/test", "/data", "btrfs");
    super::apply_host_phase(
        "donbot",
        super::HostApplyPhase::Dreeve,
        &system,
        &files,
        &credentials,
    )
    .unwrap();
    {
        let generated = files.files.lock().unwrap();
        assert!(generated.contains_key("/etc/containers/systemd/dreeve-primary.container"));
        assert!(generated.contains_key("/etc/containers/systemd/dreeve-primary-daemon.container"));
        assert!(generated.contains_key("/etc/systemd/system/dreeve-primary-backup.timer"));
        assert!(!generated.contains_key("/etc/containers/systemd/dreeve-primary-garmin.container"));
        assert!(!generated.contains_key("/etc/containers/systemd/dreeve-secondary.container"));
    }
    files.files.lock().unwrap().insert(
        "/var/lib/data/dreeve/primary/garmin-tokens/skillet-enrolled".into(),
        email.as_bytes().to_vec(),
    );
    super::apply_host_phase(
        "donbot",
        super::HostApplyPhase::Dreeve,
        &system,
        &files,
        &credentials,
    )
    .unwrap();
    let generated = files.files.lock().unwrap();
    let connector =
        std::str::from_utf8(&generated["/etc/containers/systemd/dreeve-primary-garmin.container"])
            .unwrap();
    assert!(connector.contains("Environment=SINCE=-30d"));
    assert!(!connector.contains(email));
}

fn assert_dreeve_dashboard_links(profile: &HostProfile, sites: &skillet_caddy::CaddySites) {
    for (published, hostname) in [
        (false, "dreever.donbot.ui.example.invalid"),
        (true, "fit.example.invalid"),
    ] {
        let mut sites = sites.clone();
        sites.dreeve.as_mut().unwrap().publish_short_alias = published;
        let links = super::dashboard_links(profile, &sites).unwrap();
        let card = links.iter().find(|link| link.name == "Dreeve").unwrap();
        assert_eq!(card.group, skillet_homer::APPLICATIONS);
        assert_eq!(card.hostname, hostname);
    }
}

#[test]
fn release_timers_require_the_image_contract_and_follow_explicit_selection() {
    let files = skillet_core::test_utils::MockFiles::new();
    let system = MockSystem::new();
    super::release_updates::install(&system, &files, true).unwrap();
    assert!(system.services.lock().unwrap().is_empty());
    files.files.lock().unwrap().insert(
        "/usr/share/skillet/release-update-v1".into(),
        b"1\n".to_vec(),
    );
    for unit in super::release_updates::image_units() {
        files.files.lock().unwrap().insert(
            format!("/usr/lib/systemd/system/{}", unit.name),
            unit.content.into_bytes(),
        );
    }
    super::release_updates::install(&system, &files, true).unwrap();
    for timer in super::release_updates::MONITORED_UNITS {
        assert!(system.service_is_active(timer).unwrap());
    }
    super::release_updates::install(&system, &files, false).unwrap();
    for timer in super::release_updates::MONITORED_UNITS {
        assert!(!system.service_is_active(timer).unwrap());
    }
}

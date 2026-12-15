//! Private Double Pi-hole dashboard and its explicitly bounded API routes.
use crate::CaddyError;
use skillet_core::{
    files::{FileMutationResource, FileReadResource, Ownership},
    system::{AccountLookupResource, AccountResource, PodmanSecretResource, ServiceResource},
};
use skillet_podman::{NetworkAttachment, PodmanConfig, ProcessIdentity, Volume};
use std::{collections::BTreeMap, fmt::Write as _, path::Path};

pub const SERVICE: &str = "double-pihole";
pub const PORT: u16 = 8080;
const IMAGE: &str = "ghcr.io/gbagnoli/dobbelt-pi-hole:latest";
pub const CONFIG_DIR: &str = "/etc/skillet/double-pihole";
const PEER_PREFIX: &str = "/skillet-pihole-peer/v1";
pub(crate) const PEER_AUTH_PREFIX: &str = "/auth/pihole-peer/";
pub const HOME_TAG: &str = "tag:pihole-home";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Role {
    #[default]
    Disabled,
    Dashboard,
    Receiver {
        dashboard: &'static str,
    },
}

pub const HOME_MEMBERS: [(&str, &str); 3] =
    [("donbot", "Donbot"), ("clamps", "Clamps"), ("joey", "Joey")];

pub fn shared_hostname(ui_domain: &str) -> String {
    format!("{SERVICE}.donbot.{ui_domain}")
}

pub fn private_hostname(ui_domain: &str) -> String {
    format!("pihole-home.{ui_domain}")
}

/// Generate the UI overrides against the dashboard asset contract.
pub fn nginx_config() -> String {
    let count = HOME_MEMBERS.len();
    let mut config = format!(
        "server {{\n    listen {PORT};\n    root /usr/share/nginx/html;\n    index index.html;\n    sub_filter_once on;\n    sub_filter 'const DEFAULT_SERVER_COUNT = 2;' 'const DEFAULT_SERVER_COUNT = {count};';\n    sub_filter 'const PROXY_AUTHENTICATION = false;' 'const PROXY_AUTHENTICATION = true;';\n"
    );
    for (index, (_, label)) in HOME_MEMBERS.iter().enumerate() {
        let _ = writeln!(
            config,
            "    sub_filter 'label: \"Pi-hole {}\"' 'label: \"{label}\"';",
            index + 1
        );
    }
    config.push_str("}\n");
    config
}

pub(crate) fn apply<S, F>(system: &S, files: &F, host: &str) -> Result<(), CaddyError>
where
    S: AccountLookupResource + AccountResource + PodmanSecretResource + ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
{
    let root = Ownership::named(Some("root"), Some("root"));
    let directory = Path::new(CONFIG_DIR);
    files.ensure_directory(directory, Some(0o755), &root)?;
    let config = nginx_config();
    files.ensure_file(
        &directory.join("default.conf"),
        config.as_bytes(),
        Some(0o644),
        &root,
    )?;
    let network = crate::private_network(host, SERVICE);
    skillet_podman::ensure_network(system, files, &network)?;
    skillet_podman::container(
        system,
        files,
        PodmanConfig {
            name: SERVICE.into(),
            image: IMAGE.into(),
            network_attachments: vec![NetworkAttachment::Bridge(network.unit_name)],
            port_publications: Vec::new(),
            storage_dependency: None,
            process_identity: ProcessIdentity::ImageDefault,
            namespace_mapping: None,
            volumes: vec![Volume {
                host_path: CONFIG_DIR.into(),
                container_path: "/etc/nginx/conf.d".into(),
                options: Some("ro,z".into()),
                host_mode: None,
                host_ownership: None,
            }],
            secrets: Vec::new(),
            config_revisions: vec![config.into_bytes()],
            extra_config: BTreeMap::from([
                ("Service".into(), vec!["Restart=always".into()]),
                ("Install".into(), vec!["WantedBy=multi-user.target".into()]),
                (
                    "Container".into(),
                    vec![
                        format!("ContainerName={SERVICE}"),
                        "ReadOnly=true".into(),
                        "AutoUpdate=registry".into(),
                        "Pull=newer".into(),
                        "NoNewPrivileges=true".into(),
                        "DropCapability=all".into(),
                    ],
                ),
            ]),
        },
    )?;
    Ok(())
}

pub(crate) fn dashboard_routes(host: &str, ui_domain: &str) -> String {
    let mut config = String::new();
    for (index, (member, _)) in HOME_MEMBERS.iter().enumerate() {
        let route = format!("/api{}", index + 1);
        let (prefix, upstream) = if *member == host {
            ("/api", "pihole:8088".into())
        } else {
            (PEER_PREFIX, format!("https://pihole.{member}.{ui_domain}"))
        };
        write_route(&mut config, &route, prefix, &upstream, None);
    }
    config
}

pub(crate) fn receiver_route(dashboard: &str) -> String {
    let mut config = String::new();
    write_route(
        &mut config,
        PEER_PREFIX,
        "/api",
        "pihole:8088",
        Some(dashboard),
    );
    config
}

fn write_route(
    config: &mut String,
    path: &str,
    upstream_prefix: &str,
    upstream: &str,
    dashboard: Option<&str>,
) {
    // Match decoded paths after stripping the slot prefix. A domain mutation
    // may only reach the native exact allow/deny endpoints, not configuration.
    let reads = [
        "/clients",
        "/clients/_suggestions",
        "/config/dns/cnameRecords",
        "/config/dns/hosts",
        "/dns/blocking",
        "/domains",
        "/groups",
        "/history",
        "/history/clients",
        "/lists",
        "/network/devices",
        "/queries",
        "/stats/query_types",
        "/stats/summary",
        "/stats/top_clients",
        "/stats/top_domains",
        "/stats/upstreams",
    ];
    let paths = reads.map(|path| format!("\"{path}\"")).join(", ");
    let _ = writeln!(
        config,
        r#"        handle {path}/* {{
            route {{
                uri strip_prefix {path}
                @pihole_allowed expression `({{http.request.method}} == "GET" && {{http.request.uri.path}} in [{paths}]) || ({{http.request.method}} == "POST" && {{http.request.uri.path}} in ["/dns/blocking", "/domains/allow/exact", "/domains/deny/exact"]) || ({{http.request.method}} == "DELETE" && ({{http.request.uri.path}}.matches("^/domains/(allow|deny)/exact/[A-Za-z0-9][A-Za-z0-9.-]*$") || {{http.request.uri.path}}.matches("^/network/devices/[1-9][0-9]*$")))`
                handle @pihole_allowed {{
                    route {{"#
    );
    if let Some(node) = dashboard {
        let _ = writeln!(
            config,
            r"                        forward_auth unix//run/skillet-tailnet-ui/auth.sock {{
                            uri {PEER_AUTH_PREFIX}{node}?
                            header_up X-Skillet-Peer {{http.request.remote}}
                        }}"
        );
    }
    let upstream_headers = if upstream_prefix == "/api" {
        "header_up Host pi.hole\n                            header_up Origin http://pi.hole"
    } else {
        "header_up Host {upstream_hostport}"
    };
    let _ = writeln!(
        config,
        r"                        rewrite * {upstream_prefix}{{uri}}
                        reverse_proxy {upstream} {{
                            {upstream_headers}
                            header_up -X-Skillet-User
                            header_up -Authorization
                            header_up -Cookie
                            header_up -X-FTL-SID
                        }}
                    }}
                }}
                respond 403
            }}
        }}"
    );
}

#[cfg(test)]
#[path = "pihole_dashboard/tests.rs"]
mod tests;

pub const HOME_SERVICE: &str = "svc:pihole-home";

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceAddresses {
    pub ipv4: std::net::Ipv4Addr,
    pub ipv6: std::net::Ipv6Addr,
}

impl ServiceAddresses {
    pub fn validate(self) -> Result<(), CaddyError> {
        if !crate::auth::is_tailnet_ip(self.ipv4.into())
            || !crate::auth::is_tailnet_ip(self.ipv6.into())
        {
            return Err(CaddyError::InvalidConfiguration(
                "invalid Tailscale Service addresses".into(),
            ));
        }
        Ok(())
    }
}

const UNIT: &str = "skillet-pihole-home.service";
const UNIT_PATH: &str = "/etc/systemd/system/skillet-pihole-home.service";
const FILTER_PATH: &str = "/etc/skillet/pihole-home.nft";

// Podman checks whether the destination is local before DNAT. Restrict
// incoming VIP traffic before that check, independently of tailnet grants.
fn service_filter(addresses: ServiceAddresses) -> String {
    format!(
        r#"destroy table inet skillet_pihole_home
table inet skillet_pihole_home {{
    chain ingress {{
        type filter hook prerouting priority -110; policy accept;
        ip daddr {ipv4} jump dashboard
        ip6 daddr {ipv6} jump dashboard
    }}
    chain dashboard {{
        iifname "tailscale0" tcp dport 443 accept
        drop
    }}
}}
"#,
        ipv4 = addresses.ipv4,
        ipv6 = addresses.ipv6
    )
}

fn service_unit(addresses: ServiceAddresses) -> String {
    let serve = "/usr/bin/podman exec tailscale tailscale serve";
    format!(
        "# Managed by Skillet: {HOME_SERVICE}
[Unit]
Description=Double Pi-hole Tailscale Service
Requires=tailscale.service caddy.service double-pihole.service
After=tailscale.service caddy.service double-pihole.service
PartOf=tailscale.service caddy.service double-pihole.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/sbin/nft -f {FILTER_PATH}
ExecStart=/usr/sbin/ip -4 route add local {ipv4}/32 dev lo table local proto 242
ExecStart=/usr/sbin/ip -6 route add local {ipv6}/128 dev lo table local proto 242
ExecStart={serve} --yes --service={HOME_SERVICE} --tun
ExecStart={serve} advertise {HOME_SERVICE}
ExecStopPost=-{serve} drain {HOME_SERVICE}
ExecStopPost=-/usr/sbin/ip -4 route del local {ipv4}/32 dev lo table local proto 242
ExecStopPost=-/usr/sbin/ip -6 route del local {ipv6}/128 dev lo table local proto 242
ExecStopPost=-/usr/sbin/nft destroy table inet skillet_pihole_home

[Install]
WantedBy=multi-user.target
",
        ipv4 = addresses.ipv4,
        ipv6 = addresses.ipv6
    )
}

pub(crate) fn apply_service<
    S: ServiceResource + ?Sized,
    F: FileMutationResource + FileReadResource + ?Sized,
>(
    system: &S,
    files: &F,
    addresses: Option<ServiceAddresses>,
) -> Result<(), CaddyError> {
    let path = Path::new(UNIT_PATH);
    let filter_path = Path::new(FILTER_PATH);
    let existing = files.read_file(path)?;
    if existing
        .as_ref()
        .is_some_and(|bytes| !bytes.starts_with(b"# Managed by Skillet: svc:pihole-home\n"))
    {
        return Err(CaddyError::InvalidConfiguration(
            "unmanaged dashboard Service unit".into(),
        ));
    }
    let Some(addresses) = addresses else {
        if existing.is_some() {
            system.service_stop(UNIT)?;
            system.service_disable(UNIT)?;
        }
        return Ok(());
    };
    addresses.validate()?;
    let content = service_unit(addresses);
    let filter = service_filter(addresses);
    if existing.as_deref() != Some(content.as_bytes())
        || files.read_file(filter_path)?.as_deref() != Some(filter.as_bytes())
    {
        if existing.is_some() && system.service_is_active(UNIT)? {
            system.service_stop(UNIT)?;
        }
        let root = Ownership::named(Some("root"), Some("root"));
        files.ensure_file(filter_path, filter.as_bytes(), Some(0o644), &root)?;
        files.ensure_file(path, content.as_bytes(), Some(0o644), &root)?;
    }
    system.daemon_reload()?;
    system.service_enable(UNIT)?;
    system.service_start(UNIT)?;
    Ok(())
}

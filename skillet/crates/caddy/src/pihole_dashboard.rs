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
const IMAGE: &str = "ghcr.io/gbagnoli/dobbelt-pi-hole@sha256:1d1a8e2f44eb91df8a3f7542fb3c3afa86fd54042d36a08f4d5fc6b76e5530f5";
pub const CONFIG_DIR: &str = "/etc/skillet/double-pihole";
const PEER_PREFIX: &str = "/skillet-pihole-peer/v1";
pub(crate) const PEER_AUTH_PREFIX: &str = "/auth/pihole-peer/";
pub(crate) const HOME_TAG: &str = "tag:pihole-home";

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

/// Generate the UI overrides against the pinned dashboard asset contract.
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
                @pihole_allowed expression `({{http.request.method}} == "GET" && {{http.request.uri.path}} in [{paths}]) || ({{http.request.method}} == "POST" && {{http.request.uri.path}} in ["/dns/blocking", "/domains/allow/exact", "/domains/deny/exact"]) || ({{http.request.method}} == "DELETE" && {{http.request.uri.path}}.matches("^/domains/(allow|deny)/exact/[A-Za-z0-9][A-Za-z0-9.-]*$"))`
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

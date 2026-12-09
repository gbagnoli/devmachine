//! OAuth edge and the peer-authenticated Home Assistant handoff.
use crate::{auth, dual_access};

pub(super) fn render_public(hostname: &str, upstream: &str, login: &str) -> String {
    let google = dual_access::render_google_auth(hostname, login, "/", "");
    let mcp = auth::HA_MCP_PATH;
    format!(
        r#"
{hostname} {{
    tls {{
        resolvers 1.1.1.1 1.0.0.1
    }}
    route {{
        header Strict-Transport-Security "max-age=31536000"
        header Cache-Control no-store
        @cross_origin expression `{{http.request.header.Origin}} != "" && {{http.request.header.Origin}} != "https://{hostname}"`
        respond @cross_origin 403
        @cross_site expression `{{http.request.header.Sec-Fetch-Site}} == "cross-site" && !({{http.request.method}} == "GET" && {{http.request.uri.path}} == "/" && {{http.request.header.Origin}} == "" && {{http.request.header.Sec-Fetch-Mode}} == "navigate")`
        respond @cross_site 403
        @ha_mcp path {mcp} {mcp}/*
        respond @ha_mcp 403
        request_header -X-Skillet-User
        request_header -X-Skillet-Peer
{google}
        reverse_proxy https://{upstream} {{
            header_up Host {upstream}
            header_up X-Skillet-HA-Relay 1
            header_up -X-Skillet-User
            header_up -X-Skillet-HA-Companion
            header_up -X-Skillet-HA-Client
            header_up -Cookie
        }}
    }}
}}
"#
    )
}

pub(super) fn render_receive(peer: &str, ui_domain: &str) -> String {
    let public_host = format!("homeassistant.{peer}.{ui_domain}");
    let mcp = auth::HA_MCP_PATH;
    format!(
        r"
        @ha_relay header X-Skillet-HA-Relay *
        handle @ha_relay {{
            route {{
                forward_auth unix//run/skillet-tailnet-ui/auth.sock {{
                    uri /auth/ha-relay/{peer}?
                    header_up X-Skillet-Peer {{http.request.remote}}
                }}
                @relay_mcp path {mcp} {mcp}/*
                respond @relay_mcp 403
                reverse_proxy unix//run/skillet-ui-host/homeassistant.sock {{
                    header_up -X-Skillet-HA-Relay
                    header_up -X-Skillet-Peer
                    header_up -X-Skillet-User
                    header_up Host {public_host}
                    header_up Origin https://{public_host}
                    header_up X-Forwarded-Host {public_host}
                    header_up X-Forwarded-For {{http.request.remote.host}}
                    header_up X-Forwarded-Proto https
                }}
            }}
        }}
"
    )
}

/// Native HA authentication over a separate origin.
pub(super) fn render_companion(hostname: &str, upstream: &str) -> String {
    let mcp = auth::HA_MCP_PATH;
    format!(
        r#"
{hostname} {{
    tls {{
        resolvers 1.1.1.1 1.0.0.1
    }}
    route {{
        header Strict-Transport-Security "max-age=31536000"
        header Cache-Control no-store
        @trusted_login_source remote_ip 100.64.0.0/10 fd7a:115c:a1e0::/48
        respond @trusted_login_source 403
        @cross_origin expression `{{http.request.header.Origin}} != "" && {{http.request.header.Origin}} != "https://{hostname}"`
        respond @cross_origin 403
        @ha_mcp path {mcp} {mcp}/*
        respond @ha_mcp 403
        reverse_proxy https://{upstream} {{
            header_up Host {upstream}
            header_up -X-Skillet-HA-Relay
            header_up X-Skillet-HA-Companion 1
            header_up X-Skillet-HA-Client {{http.request.remote.host}}
            header_up -X-Skillet-User
            header_up -X-Skillet-Peer
        }}
    }}
}}
"#
    )
}

pub(super) fn render_companion_receive(peer: &str, zone: &str) -> String {
    let mcp = auth::HA_MCP_PATH;
    format!(
        r"
        @ha_companion header X-Skillet-HA-Companion 1
        handle @ha_companion {{
            route {{
                forward_auth unix//run/skillet-tailnet-ui/auth.sock {{
                    uri /auth/ha-relay/{peer}?
                    header_up X-Skillet-Peer {{http.request.remote}}
                }}
                @missing_client not header X-Skillet-HA-Client *
                respond @missing_client 403
                @companion_mcp path {mcp} {mcp}/*
                respond @companion_mcp 403
                reverse_proxy unix//run/skillet-ui-host/homeassistant.sock {{
                    header_up Host home-bypass.{zone}
                    header_up X-Forwarded-Host home-bypass.{zone}
                    header_up X-Forwarded-For {{http.request.header.X-Skillet-HA-Client}}
                    header_up X-Forwarded-Proto https
                    header_up -X-Skillet-HA-Companion
                    header_up -X-Skillet-HA-Client
                    header_up -X-Skillet-HA-Relay
                    header_up -X-Skillet-User
                    header_up -X-Skillet-Peer
                }}
            }}
        }}
"
    )
}

#[cfg(test)]
#[path = "homeassistant_relay/tests.rs"]
mod tests;

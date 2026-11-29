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

#[cfg(test)]
#[path = "homeassistant_relay/tests.rs"]
mod tests;

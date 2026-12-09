use super::*;

#[test]
fn receiver_authorizes_the_socket_peer_before_reconstructing_trusted_headers() {
    let route = render_receive("relay", "ui.example.invalid");
    let auth = route.find("uri /auth/ha-relay/relay?").unwrap();
    let proxy = route
        .find("reverse_proxy unix//run/skillet-ui-host/homeassistant.sock")
        .unwrap();
    assert!(auth < proxy);
    assert!(route.contains("header_up X-Skillet-Peer {http.request.remote}"));
    assert!(route.contains("header_up X-Forwarded-For {http.request.remote.host}"));
    assert!(route.contains("respond @relay_mcp 403"));
}

#[test]
fn companion_preserves_native_auth_and_uses_a_distinct_relay_header() {
    let edge = render_companion("home-bypass.example.invalid", "ha.clamps.example.invalid");
    assert!(edge.contains("respond @trusted_login_source 403"));
    assert!(edge.contains("respond @cross_origin 403"));
    assert!(edge.contains("respond @ha_mcp 403"));
    assert!(edge.contains("header_up -X-Skillet-HA-Relay"));
    assert!(edge.contains("header_up X-Skillet-HA-Client {http.request.remote.host}"));
    assert!(!edge.contains("forward_auth"));
    let receiver = render_companion_receive("donbot", "example.invalid");
    assert!(receiver.contains("uri /auth/ha-relay/donbot?"));
    assert!(receiver.contains("header_up Host home-bypass.example.invalid"));
    assert!(
        receiver.contains("header_up X-Forwarded-For {http.request.header.X-Skillet-HA-Client}")
    );
    assert!(receiver.contains("respond @companion_mcp 403"));
    assert!(receiver.find("forward_auth").unwrap() < receiver.find("reverse_proxy").unwrap());
}

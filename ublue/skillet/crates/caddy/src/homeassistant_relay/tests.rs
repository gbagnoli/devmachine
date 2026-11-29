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

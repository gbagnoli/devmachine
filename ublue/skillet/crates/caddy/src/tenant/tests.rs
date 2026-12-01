use super::*;

#[test]
fn same_host_callback_uses_an_isolated_google_proxy_and_host_only_cookie() {
    let tenant = Tenant {
        hostname: "tenant.example.com".into(),
        users: vec!["member@example.com".into()],
        google: dual_access::GoogleCredentials::parse(
            &serde_json::json!({
                "client_id": "test.apps.googleusercontent.com",
                "client_secret": "fixture",
                "cookie_secret": "A".repeat(43),
            })
            .to_string(),
        )
        .unwrap(),
    };
    let (config, users) = tenant.configuration().unwrap();
    assert_eq!(users, "member@example.com\n");
    assert!(config.contains("https://tenant.example.com/oauth2/callback"));
    assert!(config.contains("__Host-skillet-magiusstaff"));
    assert!(!config.contains("cookie_domains"));
    let caddy = tenant.render();
    assert!(caddy.contains("reverse_proxy skillet-oauth2-magiusstaff:4180"));
    assert!(caddy.contains("/oauth2/start?rd=https://tenant.example.com/"));
    assert!(caddy.contains("reverse_proxy syncthing-magiusstaff:8384"));
    assert!(!caddy.contains("skillet-oauth2-proxy:4180"));
    assert!(!caddy.contains("forward_auth"));
}

use super::*;
use std::collections::BTreeMap;
fn test_policy() -> ProvisioningPolicy {
    ProvisioningPolicy::new(Environment::Test)
}
#[test]
fn shared_inventory_expands_titles_aliases_and_both_address_families() {
    let root = prefix(test_policy());
    let entry = format!("{root}/entries/printer");
    let fields: BTreeMap<(String, String), String> = BTreeMap::from([
        (
            (format!("{root}/local-prefix"), "Password".into()),
            "home".into(),
        ),
        (
            (entry.clone(), "names".into()),
            "printer, laser\nprint".into(),
        ),
        ((entry.clone(), "ipv4".into()), "192.0.2.20".into()),
        ((entry.clone(), "ipv6".into()), "fd12:3456:789a::20".into()),
    ]);
    let read = |p: &str, f: &str| Ok(fields.get(&(p.into(), f.into())).cloned());
    let input = input(
        test_policy(),
        "example.invalid",
        std::slice::from_ref(&entry),
        &read,
    )
    .unwrap();
    assert_eq!(input.hosts().unwrap(), ["192.0.2.20 printer.home.example.invalid laser.home.example.invalid print.home.example.invalid", "fd12:3456:789a::20 printer.home.example.invalid laser.home.example.invalid print.home.example.invalid"]);
    let other = vec!["skillet/environments/prod/dns/entries/secret".into()];
    assert!(
        super::input(test_policy(), "example.invalid", &other, &read)
            .unwrap()
            .records
            .is_empty()
    );
}
#[test]
fn generated_hosts_use_existing_addresses_and_reject_manual_conflicts() {
    let policy = ProvisioningPolicy::new(Environment::Production);
    let entry = format!("{}/entries/clamps", prefix(policy));
    let read = |p: &str, f: &str| -> Result<Option<String>, VaultError> {
        Ok(if p.ends_with("local-prefix") {
            Some("home".into())
        } else if f == "address" || f == "ipv4" {
            Some("192.0.2.40".into())
        } else {
            None
        })
    };
    let records = input(policy, "example.invalid", &[], &read).unwrap();
    assert!(records
        .hosts()
        .unwrap()
        .iter()
        .any(|s| s.ends_with(" clamps.home.example.invalid")));
    assert!(records
        .hosts()
        .unwrap()
        .iter()
        .any(|s| s.ends_with(" clamps-wifi.home.example.invalid")));
    assert!(input(policy, "example.invalid", &[entry], &read).is_err());
}
#[test]
fn invalid_addresses_and_relative_names_fail_without_values_in_errors() {
    let policy = test_policy();
    let root = prefix(policy);
    let entry = format!("{root}/entries/printer");
    for (field, value) in [
        ("ipv4", "fd12::20"),
        ("ipv6", "192.0.2.20"),
        ("names", "bad name"),
    ] {
        let read = |p: &str, f: &str| -> Result<Option<String>, VaultError> {
            Ok(if p.ends_with("local-prefix") {
                Some("home".into())
            } else if f == field {
                Some(value.into())
            } else {
                None
            })
        };
        assert!(input(
            policy,
            "example.invalid",
            std::slice::from_ref(&entry),
            &read
        )
        .is_err());
    }
}

#[test]
fn private_records_cannot_shadow_the_tailnet_ui_namespace() {
    let policy = test_policy();
    let entry = format!("{}/entries/printer", prefix(policy));
    let read = |p: &str, f: &str| -> Result<Option<String>, VaultError> {
        Ok(if p.ends_with("local-prefix") || p.ends_with("ui-domain") {
            Some("home".into())
        } else if f == "ipv4" {
            Some("192.0.2.20".into())
        } else {
            None
        })
    };
    assert!(input(policy, "example.invalid", &[entry], &read).is_err());
}

#[test]
fn misspelled_collection_group_is_an_error_instead_of_silent_empty_inventory() {
    let policy = test_policy();
    let path = format!("{}/entries /printer", prefix(policy));
    let read = |p: &str, _: &str| -> Result<Option<String>, VaultError> {
        Ok(if p.ends_with("local-prefix") {
            Some("home".into())
        } else {
            None
        })
    };
    assert!(matches!(
        input(policy, "example.invalid", &[path], &read),
        Err(Error::Entry(_))
    ));
}

#[test]
fn pilot_dns_preserves_existing_entries_and_rejects_conflicts() {
    let inventory = || skillet_caddy::dual_access::DnsInventory {
        suffix: "fixture.ui.example.invalid".into(),
        login_hostname: "auth.fixture.ui.example.invalid".into(),
        ui_hostnames: ["files.fixture.ui.example.invalid".into()].into(),
        homeassistant_upstream: None,
    };
    let addresses = vec![
        "100.64.0.1".parse().unwrap(),
        "fd7a:115c:a1e0::1".parse().unwrap(),
    ];
    let mut input = skillet_pihole::dns::Input {
        version: 1,
        records: vec![skillet_pihole::dns::Record {
            names: vec!["printer.lan.example.invalid".into()],
            addresses: vec!["192.0.2.1".parse().unwrap()],
        }],
    };
    super::append_pilot_records(&mut input, inventory(), addresses.clone()).unwrap();
    let hosts = input.hosts().unwrap();
    assert_eq!(hosts.len(), 3);
    assert!(hosts
        .iter()
        .any(|line| line == "192.0.2.1 printer.lan.example.invalid"));
    assert!(hosts.iter().any(|line| line
        == "100.64.0.1 files.fixture.ui.example.invalid auth.fixture.ui.example.invalid"));
    assert!(super::append_pilot_records(&mut input, inventory(), addresses).is_err());
}

#[test]
fn tailnet_hosts_use_magicdns_names_and_exclude_external_unapproved_and_smoke_devices() {
    let device = |authorized, is_external, tags| crate::tailscale::DnsDevice {
        name: "Phone.tail123.ts.net.".into(),
        addresses: vec![
            "100.64.0.4".parse().unwrap(),
            "fd7a:115c:a1e0::4".parse().unwrap(),
        ],
        authorized,
        is_external,
        tags,
    };
    let mut input = Input {
        version: 1,
        records: vec![],
    };
    append_tailnet_devices(
        &mut input,
        vec![
            device(true, false, vec![]),
            device(false, false, vec![]),
            device(true, true, vec![]),
            device(true, false, vec![crate::tailscale::SMOKE_TAG.into()]),
        ],
    )
    .unwrap();
    assert_eq!(
        input.hosts().unwrap(),
        [
            "100.64.0.4 phone.tail123.ts.net",
            "fd7a:115c:a1e0::4 phone.tail123.ts.net"
        ]
    );
    assert!(append_tailnet_devices(&mut input, vec![]).is_err());
    let mut foreign = device(true, false, vec![]);
    foreign.name = "example.com".into();
    assert!(append_tailnet_devices(&mut input, vec![foreign]).is_err());
}

use super::*;
use crate::vault::{SecretStore, VaultError};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{ExitStatus, Output},
};

#[derive(Default)]
struct Store {
    values: BTreeMap<String, String>,
    fields: BTreeMap<(String, String), String>,
    reads: RefCell<Vec<String>>,
}
impl SecretStore for Store {
    fn get(&self, path: &str) -> Result<Option<String>, VaultError> {
        self.reads.borrow_mut().push(path.into());
        Ok(self.values.get(path).cloned())
    }
    fn get_field(&self, path: &str, field: &str) -> Result<Option<String>, VaultError> {
        self.reads.borrow_mut().push(format!("{path}:{field}"));
        Ok(self.fields.get(&(path.into(), field.into())).cloned())
    }
    fn entry_exists(&self, path: &str) -> Result<bool, VaultError> {
        Ok(self.fields.keys().any(|(entry, _)| entry == path))
    }
    fn ensure_unchanged(&self) -> Result<(), VaultError> {
        Ok(())
    }
    fn save_verified(&mut self, path: &str, secret: &str) -> Result<(), VaultError> {
        self.values.insert(path.into(), secret.into());
        Ok(())
    }
}
#[derive(Default)]
struct Guest {
    payloads: RefCell<Vec<Vec<u8>>>,
    state: &'static [u8],
    retained: &'static [u8],
}
impl GuestTransport for Guest {
    fn execute(
        &self,
        command: &skillet_vm::transport::GuestCommand<'_>,
        input: Option<&[u8]>,
    ) -> skillet_vm::Result<Output> {
        if let Some(payload) = input {
            self.payloads.borrow_mut().push(payload.to_vec());
        }
        Ok(Output {
            status: ExitStatus::from_raw(0),
            stdout: if command.arguments.contains(&"skillet-partiu-state-check") {
                self.retained.to_vec()
            } else {
                self.state.to_vec()
            },
            stderr: vec![],
        })
    }
    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        panic!("unexpected upload")
    }
}
fn test_store(key_path: &str) -> Store {
    Store {
        values: BTreeMap::from([(key_path.into(), "a".repeat(64))]),
        ..Store::default()
    }
}
fn deliver_with(
    store: &mut Store,
    guest: &Guest,
    host: &str,
    env: Environment,
    instance: Option<&str>,
) -> Result<(), CredentialDeliveryError> {
    deliver(
        host,
        ProvisioningPolicy::new(env),
        instance,
        store,
        guest,
        credential::ActivationPolicy::DeferConsumer,
        None,
    )
}
#[test]
fn production_optional_provider_values_are_included_and_missing_values_omitted() {
    let mut store = test_store(SECRET_KEY);
    store.values.insert(CARTO_KEY.into(), "carto-token".into());
    store
        .values
        .insert(UNSPLASH_KEY.into(), "unsplash-access-key".into());
    store.fields.insert(
        (UNSPLASH_KEY.into(), "secret-key".into()),
        "not-an-input".into(),
    );
    store.values.insert(AI_PROVIDER.into(), "openai".into());
    store.values.insert(AI_MODEL.into(), "gpt-test".into());
    store
        .values
        .insert(AI_API_KEY.into(), "fixture-api-key".into());
    let guest = Guest::default();
    deliver_with(&mut store, &guest, "donbot", Environment::Production, None).unwrap();
    let settings: Settings = serde_json::from_slice(&guest.payloads.borrow()[0]).unwrap();
    assert_eq!(settings.carto_api_key.as_deref(), Some("carto-token"));
    assert_eq!(settings.aviationstack_api_key, None);
    assert_eq!(
        settings.unsplash_access_key.as_deref(),
        Some("unsplash-access-key")
    );
    assert!(!store
        .reads
        .borrow()
        .iter()
        .any(|read| read.starts_with(&format!("{UNSPLASH_KEY}:"))));
    let ai = settings.ai_suggestions.unwrap();
    assert_eq!(ai.provider, "openai");
    assert_eq!(ai.model.as_deref(), Some("gpt-test"));
    assert_eq!(ai.base_url, None);
    assert_eq!(ai.api_key.as_deref(), Some("fixture-api-key"));
}
#[test]
fn shared_admin_is_production_only_and_matches_existing_ui_allowlist() {
    let mut store = test_store(SECRET_KEY);
    store
        .fields
        .insert((SHARED_ADMIN.into(), "Username".into()), "17".into());
    store.fields.insert(
        (SHARED_ADMIN.into(), "Password".into()),
        "one@example.org, two@example.org".into(),
    );
    store.values.insert(
        UI_USERS.into(),
        "one@example.org\ntwo@example.org\nother@example.org".into(),
    );
    let guest = Guest::default();
    deliver_with(&mut store, &guest, "donbot", Environment::Production, None).unwrap();
    let settings: Settings = serde_json::from_slice(&guest.payloads.borrow()[0]).unwrap();
    let shared = settings.shared_admin.unwrap();
    assert_eq!(shared.user_id, 17);
    assert_eq!(shared.logins, ["one@example.org", "two@example.org"]);
    assert!(settings.oidc.is_none());
}
#[test]
fn shared_admin_rejects_malformed_or_non_allowlisted_logins() {
    for (id, logins) in [
        ("0", "one@example.org,two@example.org"),
        ("2", "one@example.org,"),
        ("2", "one@example.org,ONE@example.org"),
        ("2", "one@example.org,outsider@example.org"),
    ] {
        let mut store = test_store(SECRET_KEY);
        store
            .fields
            .insert((SHARED_ADMIN.into(), "Username".into()), id.into());
        store
            .fields
            .insert((SHARED_ADMIN.into(), "Password".into()), logins.into());
        store
            .values
            .insert(UI_USERS.into(), "one@example.org\ntwo@example.org".into());
        assert!(deliver_with(
            &mut store,
            &Guest::default(),
            "donbot",
            Environment::Production,
            None
        )
        .is_err());
    }
}
#[test]
fn existing_shared_admin_entry_with_missing_field_fails_closed() {
    let mut store = test_store(SECRET_KEY);
    store.fields.insert(
        (SHARED_ADMIN.into(), "Password".into()),
        "one@example.org,two@example.org".into(),
    );
    store
        .values
        .insert(UI_USERS.into(), "one@example.org\ntwo@example.org".into());
    assert!(deliver_with(
        &mut store,
        &Guest::default(),
        "donbot",
        Environment::Production,
        None
    )
    .is_err());
}
#[test]
fn test_instance_reads_only_its_generated_key_and_omits_production_providers() {
    let path = "skillet/environments/test/hosts/donbot/instances/partiu-check/partiu/secret-key";
    let mut store = test_store(path);
    store
        .values
        .insert(CARTO_KEY.into(), "should-not-read".into());
    store
        .values
        .insert(UNSPLASH_KEY.into(), "should-not-read".into());
    store
        .values
        .insert(AI_PROVIDER.into(), "should-not-read".into());
    let guest = Guest::default();
    deliver_with(
        &mut store,
        &guest,
        "donbot",
        Environment::Test,
        Some("partiu-check"),
    )
    .unwrap();
    assert_eq!(&*store.reads.borrow(), &[path]);
    let settings: Settings = serde_json::from_slice(&guest.payloads.borrow()[0]).unwrap();
    assert_eq!(settings.carto_api_key, None);
    assert_eq!(settings.unsplash_access_key, None);
    assert!(settings.ai_suggestions.is_none());
}
#[test]
fn wrong_host_is_denied_before_vault_or_guest_access() {
    let mut store = Store::default();
    let guest = Guest::default();
    assert!(deliver_with(&mut store, &guest, "clamps", Environment::Production, None).is_err());
    assert!(store.reads.borrow().is_empty());
    assert!(guest.payloads.borrow().is_empty());
}
#[test]
fn missing_key_is_rejected_when_guest_has_an_initialized_credential() {
    let mut store = Store::default();
    let guest = Guest {
        state: b"present\n",
        ..Guest::default()
    };
    assert!(deliver_with(&mut store, &guest, "donbot", Environment::Production, None).is_err());
    assert!(store.values.is_empty());
    assert!(guest.payloads.borrow().is_empty());
}

#[test]
fn missing_key_is_rejected_when_only_native_state_remains() {
    let mut store = Store::default();
    let guest = Guest {
        state: b"absent\n",
        retained: b"present",
        ..Guest::default()
    };
    assert!(deliver_with(&mut store, &guest, "donbot", Environment::Production, None).is_err());
    assert!(store.values.is_empty());
    assert!(guest.payloads.borrow().is_empty());
}

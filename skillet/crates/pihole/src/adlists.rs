//! Reconcile fleet subscriptions through the private Pi-hole v6 API.
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const STOCK: &str = "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts";
const PRO: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/adblock/pro.txt";
const TIF: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/adblock/tif.txt";
const SAMSUNG: &str =
    "https://raw.githubusercontent.com/Rake-Pro/pihole-blocklists/main/samsung-tv-only.txt";
const TV_GROUP: &str = "Samsung TVs";
const SUBSCRIPTIONS: [Subscription; 4] = [
    Subscription {
        address: STOCK,
        label: "StevenBlack Hosts",
        scope: Scope::Default,
    },
    Subscription {
        address: PRO,
        label: "HaGeZi Multi Pro",
        scope: Scope::Default,
    },
    Subscription {
        address: TIF,
        label: "HaGeZi Threat Intelligence Feeds",
        scope: Scope::Default,
    },
    Subscription {
        address: SAMSUNG,
        label: "Samsung TV only",
        scope: Scope::SamsungTvs,
    },
];

#[derive(Clone, Copy)]
enum Scope {
    Default,
    SamsungTvs,
}

#[derive(Clone, Copy)]
struct Subscription {
    address: &'static str,
    label: &'static str,
    scope: Scope,
}

#[derive(Deserialize)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Deserialize)]
struct List {
    address: String,
    groups: Vec<u32>,
    enabled: bool,
    status: u8,
    comment: Option<String>,
    #[cfg(test)]
    #[serde(default)]
    number: Option<u64>,
}

#[derive(Deserialize)]
struct Groups {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    id: u32,
    enabled: bool,
}

struct Api<'a>(&'a str);

impl Api<'_> {
    fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Vec<u8>, String> {
        let mut command = Command::new("podman");
        command.args([
            "exec",
            "-i",
            self.0,
            "curl",
            "--silent",
            "--fail",
            "--noproxy",
            "*",
            "--connect-timeout",
            "2",
            "--max-time",
            if path == "action/gravity" {
                "300"
            } else {
                "10"
            },
            "--request",
            method,
        ]);
        if body.is_some() {
            command.args([
                "--header",
                "Content-Type: application/json",
                "--data-binary",
                "@-",
            ]);
        }
        let mut child = command
            .arg(format!("http://127.0.0.1:8088/api/{path}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        let write = body.map_or(Ok(()), |body| {
            child
                .stdin
                .take()
                .expect("piped curl stdin")
                .write_all(body.to_string().as_bytes())
        });
        let output = child
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Pi-hole API {method} {path} failed ({})",
                output.status
            ));
        }
        write.map_err(|error| error.to_string())?;
        Ok(output.stdout)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        serde_json::from_slice(&self.request("GET", path, None)?)
            .map_err(|error| format!("invalid Pi-hole response for {path}: {error}"))
    }

    fn ready_lists(&self) -> Result<Lists, String> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            match self.get("lists?type=block") {
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_secs(2)),
                result => return result,
            }
        }
    }

    fn tv_group(&self) -> Result<u32, String> {
        let lookup = || {
            self.get::<Groups>("groups").map(|groups| {
                groups
                    .groups
                    .into_iter()
                    .find(|group| group.name == TV_GROUP)
            })
        };
        let group =
            if let Some(group) = lookup()? {
                group
            } else {
                self.request("POST", "groups", Some(&json!({
                "name": TV_GROUP, "enabled": true, "comment": "Assign Samsung TV clients here"
            })))?;
                lookup()?.ok_or("Pi-hole did not retain the Samsung TVs group")?
            };
        if group.id == 0 || !group.enabled {
            return Err("The Samsung TVs group must be enabled and separate from Default".into());
        }
        Ok(group.id)
    }
}

fn lookup<'a>(lists: &'a Lists, address: &str) -> Option<&'a List> {
    lists.lists.iter().find(|list| list.address == address)
}

fn desired_groups(list: Option<&List>, subscription: Subscription, tv: u32) -> Vec<u32> {
    if matches!(subscription.scope, Scope::SamsungTvs) {
        return vec![tv];
    }
    let mut groups = list.map_or_else(Vec::new, |list| list.groups.clone());
    if !groups.contains(&0) {
        groups.push(0);
    }
    groups
}

fn encoded(address: &str) -> String {
    use std::fmt::Write as _;
    let mut path = String::new();
    for byte in address.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            path.push(char::from(byte));
        } else {
            write!(path, "%{byte:02X}").expect("writing to a String");
        }
    }
    path
}

fn verify(
    lists: &Lists,
    tv: u32,
    subscriptions: &[Subscription],
) -> Result<Option<(&'static str, u8)>, String> {
    let mut unusable = None;
    for subscription in subscriptions {
        let list = lookup(lists, subscription.address)
            .ok_or_else(|| format!("Pi-hole did not retain managed list {}", subscription.label))?;
        if !list.enabled || list.groups != desired_groups(Some(list), *subscription, tv) {
            return Err(format!(
                "Pi-hole did not retain the intended scope for managed list {}",
                subscription.label
            ));
        }
        if unusable.is_none() && !matches!(list.status, 1..=3) {
            unusable = Some((subscription.label, list.status));
        }
    }
    Ok(unusable)
}

/// Apply only to the fleet's private, identity-protected Pi-hole backends.
pub fn reconcile() -> Result<(), String> {
    reconcile_container("pihole", &SUBSCRIPTIONS)
}

fn reconcile_container(container: &str, subscriptions: &[Subscription]) -> Result<(), String> {
    let api = Api(container);
    let lists = api.ready_lists()?;
    let tv = api.tv_group()?;
    let mut changed = false;
    for subscription in subscriptions {
        let existing = lookup(&lists, subscription.address);
        let groups = desired_groups(existing, *subscription, tv);
        if existing.is_some_and(|list| list.enabled && groups == list.groups) {
            continue;
        }
        let comment = existing.map_or(Some(subscription.label), |list| list.comment.as_deref());
        let body = json!({"address": subscription.address, "type": "block", "groups": groups, "comment": comment, "enabled": true});
        if existing.is_some() {
            api.request(
                "PUT",
                &format!("lists/{}?type=block", encoded(subscription.address)),
                Some(&body),
            )?;
        } else {
            api.request("POST", "lists?type=block", Some(&body))?;
        }
        changed = true;
    }
    let current = if changed {
        api.get("lists?type=block")?
    } else {
        lists
    };
    if verify(&current, tv, subscriptions)?.is_some() || changed {
        tracing::info!("Refreshing Pi-hole Gravity for managed subscriptions");
        api.request("POST", "action/gravity", None)?;
        let refreshed = api.get("lists?type=block")?;
        if let Some((label, status)) = verify(&refreshed, tv, subscriptions)? {
            return Err(format!(
                "Pi-hole Gravity left managed list {label} unusable (status {status})"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Podman and the Pi-hole container image"]
    fn real_pihole_reconciles_subscriptions_and_tv_group() {
        let temp = tempfile::tempdir().unwrap();
        let addresses = [
            "file:///etc/pihole/skillet-0.txt",
            "file:///etc/pihole/skillet-1.txt",
            "file:///etc/pihole/skillet-2.txt",
            "file:///etc/pihole/skillet-3.txt",
        ];
        let mut subscriptions = SUBSCRIPTIONS;
        for (index, subscription) in subscriptions.iter_mut().enumerate() {
            std::fs::write(
                temp.path().join(format!("skillet-{index}.txt")),
                format!("blocked-{index}.example.org\n"),
            )
            .unwrap();
            subscription.address = addresses[index];
        }
        let container = crate::auth_tests::start_adlists(temp.path());
        let api = Api(&container.0);
        api.ready_lists().unwrap();
        api.request(
            "POST",
            "lists?type=block",
            Some(
                &json!({"address": subscriptions[3].address, "groups": [0], "enabled": true, "comment": "retained"}),
            ),
        )
        .unwrap();
        reconcile_container(&container.0, &subscriptions).unwrap();
        let tv = api.tv_group().unwrap();
        let lists = api.get::<Lists>("lists?type=block").unwrap();
        for (subscription, group) in subscriptions.iter().zip([0, 0, 0, tv]) {
            let list = lookup(&lists, subscription.address).unwrap();
            assert!(
                matches!(list.status, 1..=3),
                "{} status {}",
                subscription.label,
                list.status
            );
            assert!(list.enabled);
            assert_eq!(list.groups, [group]);
            assert_eq!(list.number, Some(1), "{}", subscription.label);
        }
        assert_eq!(
            lookup(&lists, subscriptions[3].address)
                .unwrap()
                .comment
                .as_deref(),
            Some("retained")
        );
        reconcile_container(&container.0, &subscriptions).unwrap();
        let lists = api.get::<Lists>("lists?type=block").unwrap();
        assert_eq!(verify(&lists, tv, &subscriptions).unwrap(), None);
        let clients: Value = api.get("clients").unwrap();
        assert_eq!(clients["clients"], json!([]));
    }

    #[test]
    fn unusable_status_reports_the_known_list_and_numeric_status() {
        let subscription = Subscription {
            address: "https://example.invalid/list",
            label: "Known fixture",
            scope: Scope::Default,
        };
        let lists = Lists {
            lists: vec![List {
                address: subscription.address.into(),
                groups: vec![0],
                enabled: true,
                status: 4,
                comment: None,
                number: Some(0),
            }],
        };
        assert_eq!(
            verify(&lists, 1, &[subscription]).unwrap(),
            Some(("Known fixture", 4))
        );
    }
}

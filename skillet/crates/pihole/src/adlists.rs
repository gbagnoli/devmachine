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
const SUBSCRIPTIONS: [(&str, &str); 4] = [
    (STOCK, "StevenBlack Hosts"),
    (PRO, "HaGeZi Multi Pro"),
    (TIF, "HaGeZi Threat Intelligence Feeds"),
    (SAMSUNG, "Samsung TV only"),
];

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

fn desired_groups(list: Option<&List>, address: &str, tv: u32) -> Vec<u32> {
    if address == SAMSUNG {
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

fn verify(lists: &Lists, tv: u32) -> Result<bool, String> {
    let mut needs_gravity = false;
    for (address, _) in SUBSCRIPTIONS {
        let list = lookup(lists, address)
            .ok_or_else(|| format!("Pi-hole did not retain subscription {address}"))?;
        if !list.enabled || list.groups != desired_groups(Some(list), address, tv) {
            return Err(format!(
                "Pi-hole did not retain the intended scope for {address}"
            ));
        }
        needs_gravity |= !matches!(list.status, 1..=3);
    }
    Ok(needs_gravity)
}

/// Apply only to the fleet's private, identity-protected Pi-hole backends.
pub fn reconcile() -> Result<(), String> {
    reconcile_container("pihole")
}

fn reconcile_container(container: &str) -> Result<(), String> {
    let api = Api(container);
    let lists = api.ready_lists()?;
    let tv = api.tv_group()?;
    let mut changed = false;
    for (address, label) in SUBSCRIPTIONS {
        let existing = lookup(&lists, address);
        let groups = desired_groups(existing, address, tv);
        if existing.is_some_and(|list| list.enabled && groups == list.groups) {
            continue;
        }
        let comment = existing.map_or(Some(label), |list| list.comment.as_deref());
        let body = json!({"address": address, "type": "block", "groups": groups, "comment": comment, "enabled": true});
        if existing.is_some() {
            api.request(
                "PUT",
                &format!("lists/{}?type=block", encoded(address)),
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
    if verify(&current, tv)? || changed {
        tracing::info!("Refreshing Pi-hole Gravity for managed subscriptions");
        api.request("POST", "action/gravity", None)?;
        if verify(&api.get("lists?type=block")?, tv)? {
            return Err("Pi-hole Gravity did not download all managed subscriptions".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires disposable Pi-hole container and live subscriptions"]
    fn real_pihole_reconciles_subscriptions_and_tv_group() {
        let temp = tempfile::tempdir().unwrap();
        let (container, _) = crate::auth_tests::start(temp.path(), "", "adlists");
        let api = Api(&container.0);
        api.ready_lists().unwrap();
        api.request(
            "POST",
            "lists?type=block",
            Some(
                &json!({"address": SAMSUNG, "groups": [0], "enabled": true, "comment": "retained"}),
            ),
        )
        .unwrap();
        reconcile_container(&container.0).unwrap();
        let tv = api.tv_group().unwrap();
        let lists = api.get::<Lists>("lists?type=block").unwrap();
        assert!(!verify(&lists, tv).unwrap());
        assert_eq!(
            lookup(&lists, SAMSUNG).unwrap().comment.as_deref(),
            Some("retained")
        );
        reconcile_container(&container.0).unwrap();
        let lists = api.get::<Lists>("lists?type=block").unwrap();
        assert!(!verify(&lists, tv).unwrap());
        let clients: Value = api.get("clients").unwrap();
        assert_eq!(clients["clients"], json!([]));
    }
}

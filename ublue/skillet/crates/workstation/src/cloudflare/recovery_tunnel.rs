use super::{json, validate_fqdn, Cloudflare, CloudflareError, Method, Result};
use serde::Deserialize;

pub(crate) struct RecoveryRoute<'a> {
    pub hostname: &'a str,
    pub port: u16,
}

#[derive(Deserialize)]
struct AccessApp {
    aud: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    domain: String,
    #[serde(default)]
    self_hosted_domains: Vec<String>,
    #[serde(default)]
    destinations: Vec<Destination>,
}

#[derive(Deserialize)]
struct Destination {
    #[serde(default)]
    uri: String,
}

#[derive(Deserialize)]
struct Tunnel {
    id: uuid::Uuid,
    name: String,
    remote_config: bool,
}

fn invalid(message: &str) -> CloudflareError {
    CloudflareError::Invalid(message.into())
}

impl Cloudflare {
    pub(crate) fn verify_recovery_access(
        &self,
        token: &str,
        account: &str,
        audience: &str,
        routes: &[RecoveryRoute<'_>; 2],
    ) -> Result<()> {
        let path = format!("accounts/{account}/access/apps");
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("aud", audience)
            .append_pair("per_page", "100")
            .finish();
        let apps: Vec<AccessApp> =
            serde_json::from_value(self.result(token, Method::GET, path, Some(query), None)?)?;
        let mut matches = apps
            .iter()
            .filter(|app| app.aud == audience && app.kind == "self_hosted");
        let app = matches
            .next()
            .ok_or_else(|| invalid("configured recovery Access application was not found"))?;
        if matches.next().is_some()
            || !routes.iter().all(|route| {
                app.domain == route.hostname
                    || app
                        .self_hosted_domains
                        .iter()
                        .any(|name| name == route.hostname)
                    || app
                        .destinations
                        .iter()
                        .any(|destination| destination.uri == route.hostname)
            })
        {
            return Err(invalid(
                "both recovery hostnames must belong to the configured Access application",
            ));
        }
        Ok(())
    }

    pub(crate) fn ensure_recovery_tunnel(
        &self,
        token: &str,
        account: &str,
        name: &str,
    ) -> Result<uuid::Uuid> {
        let path = format!("accounts/{account}/cfd_tunnel");
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("name", name)
            .append_pair("is_deleted", "false")
            .finish();
        let tunnels: Vec<Tunnel> = serde_json::from_value(self.result(
            token,
            Method::GET,
            path.clone(),
            Some(query),
            None,
        )?)?;
        let tunnel = match tunnels.as_slice() {
            [] => serde_json::from_value(self.result(
                token,
                Method::POST,
                path,
                None,
                Some(json!({"name": name, "config_src": "cloudflare"})),
            )?)?,
            [tunnel] if tunnel.name == name && tunnel.remote_config => return Ok(tunnel.id),
            _ => {
                return Err(invalid(
                    "recovery tunnel ownership or configuration source is ambiguous",
                ))
            }
        };
        let tunnel: Tunnel = tunnel;
        if tunnel.name != name || !tunnel.remote_config {
            return Err(invalid(
                "Cloudflare did not return the expected remotely managed tunnel",
            ));
        }
        Ok(tunnel.id)
    }

    pub(crate) fn configure_recovery_tunnel(
        &self,
        token: &str,
        account: &str,
        tunnel: uuid::Uuid,
        team: &str,
        audience: &str,
        routes: &[RecoveryRoute<'_>; 2],
    ) -> Result<String> {
        let path = format!("accounts/{account}/cfd_tunnel/{tunnel}");
        let mut ingress = Vec::new();
        for route in routes {
            ingress.push(json!({
                "hostname": route.hostname,
                "service": format!("http://127.0.0.1:{}", route.port),
                "originRequest": {"access": {"required": true, "teamName": team, "audTag": [audience]}},
            }));
        }
        ingress.push(json!({"service":"http_status:404"}));
        self.result(
            token,
            Method::PUT,
            format!("{path}/configurations"),
            None,
            Some(json!({"config": {"ingress": ingress}})),
        )?;
        self.result(token, Method::GET, format!("{path}/token"), None, None)?
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| invalid("Cloudflare did not return a connector token"))
    }

    pub(crate) fn publish_recovery_dns(
        &self,
        token: &str,
        zone: &str,
        tunnel: uuid::Uuid,
        owner: &str,
        routes: &[RecoveryRoute<'_>; 2],
    ) -> Result<()> {
        let records = self.list_records(token, zone)?;
        let target = format!("{tunnel}.cfargotunnel.com");
        let path = format!("zones/{zone}/dns_records");
        for route in routes {
            validate_fqdn(route.hostname)?;
            let mut matching = records
                .iter()
                .filter(|record| record.name == route.hostname);
            if let Some(record) = matching.next() {
                if matching.next().is_some()
                    || record.record_type != "CNAME"
                    || record.comment.as_deref() != Some(owner)
                    || record.content != target
                {
                    return Err(invalid(
                        "refusing to overwrite an existing recovery hostname record",
                    ));
                }
            }
        }
        for route in routes {
            let body = json!({
                "type":"CNAME", "name":route.hostname, "content":target,
                "proxied":true, "ttl":1, "comment":owner
            });
            if let Some(record) = records.iter().find(|record| record.name == route.hostname) {
                super::validate_token_id(&record.id)?;
                let record_path = format!("{path}/{}", record.id);
                let current = self.result(token, Method::GET, record_path.clone(), None, None)?;
                if current["name"] != route.hostname
                    || current["content"] != target
                    || current["type"] != "CNAME"
                    || current["comment"] != owner
                {
                    return Err(invalid(
                        "recovery hostname ownership changed during reconciliation",
                    ));
                }
                if current["proxied"] != true {
                    self.result(token, Method::PATCH, record_path, None, Some(body))?;
                }
            } else {
                self.result(token, Method::POST, path.clone(), None, Some(body))?;
            }
        }
        Ok(())
    }
}

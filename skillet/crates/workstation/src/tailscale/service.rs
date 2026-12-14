//! Workstation-only ownership and approval of the home dashboard Service.
use super::{
    find_device_by_hostname, path_segment, OAuthCredentials, Result, TailscaleError, SERVER_TAG,
};
use reqwest::Method;
use serde_json::{json, Value};
use skillet_caddy::pihole_dashboard::{ServiceAddresses, HOME_SERVICE, HOME_TAG};

const OWNER: &str = "skillet:prod:double-pihole:home";

fn invalid(reason: &str) -> TailscaleError {
    TailscaleError::Invalid(format!("{HOME_SERVICE}: {reason}"))
}

fn addresses(value: &Value) -> Result<ServiceAddresses> {
    if value["name"] != HOME_SERVICE
        || value["comment"] != OWNER
        || value["tags"] != json!([HOME_TAG])
        || value["ports"] != json!(["tcp:443"])
    {
        return Err(invalid(
            "unexpected ownership, tags or ports; refusing to overwrite",
        ));
    }
    let [v4, v6]: [String; 2] = serde_json::from_value(value["addrs"].clone())?;
    let result = ServiceAddresses {
        ipv4: v4.parse().map_err(|_| invalid("invalid IPv4"))?,
        ipv6: v6.parse().map_err(|_| invalid("invalid IPv6"))?,
    };
    result.validate().map_err(|_| invalid("non-tailnet VIP"))?;
    Ok(result)
}

impl OAuthCredentials {
    fn dashboard_host(&self, host: &str, token: &str) -> Result<String> {
        let device = find_device_by_hostname(self, host, SERVER_TAG)?;
        let id = path_segment(&device.id)?;
        let actual = self
            .api
            .request(Method::GET, &format!("/device/{id}"), Some(token), None)?;
        if super::device_record(&actual, HOME_TAG).as_ref() != Some(&device) {
            return Err(invalid(
                "expected the enrolled server to also carry tag:pihole-home",
            ));
        }
        Ok(id)
    }

    pub fn ensure_dashboard_service(&self, host: &str) -> Result<ServiceAddresses> {
        let token = self.access_token("devices:core services")?;
        self.dashboard_host(host, &token)?;
        let path = format!("/tailnet/-/services/{HOME_SERVICE}");
        match self.api.request(Method::GET, &path, Some(&token), None) {
            Ok(service) => addresses(&service),
            Err(TailscaleError::ServiceAbsent) => {
                let body = json!({"name": HOME_SERVICE, "comment": OWNER, "tags":[HOME_TAG], "ports":["tcp:443"]});
                let created = self.api.request(
                    Method::PUT,
                    &path,
                    Some(&token),
                    Some(("application/json", &body.to_string())),
                )?;
                addresses(&created)
            }
            Err(error) => Err(error),
        }
    }

    pub fn dashboard_addresses(&self) -> Result<ServiceAddresses> {
        let token = self.access_token("services")?;
        let path = format!("/tailnet/-/services/{HOME_SERVICE}");
        addresses(&self.api.request(Method::GET, &path, Some(&token), None)?)
    }

    pub fn approve_dashboard_host(&self, host: &str) -> Result<()> {
        let token = self.access_token("devices:core services")?;
        let id = self.dashboard_host(host, &token)?;
        let service = format!("/tailnet/-/services/{HOME_SERVICE}");
        addresses(
            &self
                .api
                .request(Method::GET, &service, Some(&token), None)?,
        )?;
        let path = format!("{service}/device/{id}/approved");
        let current = self.api.request(Method::GET, &path, Some(&token), None)?;
        if current["approved"] == false {
            self.api.request(
                Method::POST,
                &path,
                Some(&token),
                Some(("application/json", r#"{"approved":true}"#)),
            )?;
        }
        if self.api.request(Method::GET, &path, Some(&token), None)?["approved"] != true {
            return Err(invalid("host approval was not confirmed"));
        }
        Ok(())
    }
}

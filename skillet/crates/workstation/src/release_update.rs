//! Release verification and credential-free activation use the deployment owner.
use crate::deployment::DeploymentError;
use serde::Deserialize;
use skillet_cli_common::promotion;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const REPOSITORY: &str = "gbagnoli/devmachine";
const WORKFLOW: &str = "gbagnoli/devmachine/.github/workflows/skillet-release.yml";
const LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("release update refused: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Deployment(#[from] DeploymentError),
}

type Result<T> = std::result::Result<T, Error>;

fn http_client() -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .user_agent("skillet-release-update")
        .timeout(Duration::from_secs(120))
}

/// Stable versions only. A 0.x minor is a compatibility boundary.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Version(pub u64, pub u64, pub u64);
impl Version {
    pub fn parse(text: &str) -> Result<Self> {
        let values = text
            .split('.')
            .map(|part| {
                if part.is_empty()
                    || (part.len() > 1 && part.starts_with('0'))
                    || !part.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(Error::Invalid("invalid stable version"));
                }
                part.parse::<u64>()
                    .map_err(|_| Error::Invalid("invalid stable version"))
            })
            .collect::<Result<Vec<_>>>()?;
        match values.as_slice() {
            [major, minor, patch] => Ok(Self(*major, *minor, *patch)),
            _ => Err(Error::Invalid("invalid stable version")),
        }
    }
    pub fn permits(self, candidate: Self) -> bool {
        self.0 == candidate.0 && self.1 == candidate.1 && candidate > self
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    version: String,
    commit: String,
}

/// The private temporary directory owns every downloaded byte until staging completes.
pub struct VerifiedRelease {
    _directory: tempfile::TempDir,
    pub version: String,
    pub commit: String,
    pub generic: PathBuf,
    pub caller: PathBuf,
}

fn command(program: &str, args: &[&std::ffi::OsStr]) -> Result<Vec<u8>> {
    use std::process::Stdio;
    let mut child = Command::new("/usr/bin/timeout")
        .arg("120")
        .arg(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or(Error::Invalid("tool stdout unavailable"))?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > LIMIT {
        let _ = child.kill();
        let _ = child.wait();
        read?;
        return Err(Error::Invalid("tool output exceeds size limit"));
    }
    if !child.wait()?.success() {
        return Err(Error::Invalid(
            "release tool failed; candidate was not activated",
        ));
    }
    Ok(bytes)
}

fn fetch(client: &reqwest::blocking::Client, url: &str, path: &Path) -> Result<()> {
    if !url.starts_with(&format!(
        "https://github.com/{REPOSITORY}/releases/download/skillet-v"
    )) {
        return Err(Error::Invalid("unexpected release asset URL"));
    }
    let mut response = client.get(url).send()?.error_for_status()?.take(LIMIT + 1);
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    if std::io::copy(&mut response, &mut file)? > LIMIT {
        return Err(Error::Invalid("release asset exceeds size limit"));
    }
    file.flush()?;
    file.sync_all()?;
    Ok(())
}

pub fn download(host: &str, current: &str) -> Result<Option<VerifiedRelease>> {
    if skillet_hosts::profile_for_name(host).is_none() {
        return Err(Error::Invalid("unknown host profile"));
    }
    let current = Version::parse(current)?;
    let client = http_client().build()?;
    let releases: Vec<Release> = client
        .get(format!(
            "https://api.github.com/repos/{REPOSITORY}/releases?per_page=100"
        ))
        .send()?
        .error_for_status()?
        .json()?;
    let release = releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            r.tag_name
                .strip_prefix("skillet-v")
                .and_then(|v| Version::parse(v).ok())
                .map(|v| (v, r))
        })
        .filter(|(version, _)| current.permits(*version))
        .max_by_key(|(version, _)| *version);
    let Some((_, release)) = release else {
        return Ok(None);
    };
    verify_download(&client, host, &release).map(Some)
}

fn verify_download(
    client: &reqwest::blocking::Client,
    host: &str,
    release: &Release,
) -> Result<VerifiedRelease> {
    let target = match std::env::consts::ARCH {
        "x86_64" => "x86_64-unknown-linux-musl",
        "aarch64" => "aarch64-unknown-linux-musl",
        _ => return Err(Error::Invalid("unsupported architecture")),
    };
    let name = format!("skillet-{target}.tar.gz");
    let directory = tempfile::Builder::new()
        .prefix("skillet-update-")
        .tempdir()?;
    let archive = directory.path().join(&name);
    let bundle = directory.path().join("attestation.json");
    for (name, path) in [
        (&name, &archive),
        (&format!("{name}.sigstore.json"), &bundle),
    ] {
        let assets = release
            .assets
            .iter()
            .filter(|a| a.name == *name)
            .collect::<Vec<_>>();
        if assets.len() != 1 {
            return Err(Error::Invalid("missing or ambiguous release asset"));
        }
        fetch(client, &assets[0].browser_download_url, path)?;
    }
    attest(&archive, &bundle, &release.tag_name, None)?;
    // Extract only fixed leaves after verification. Never unpack arbitrary archive paths.
    let identity_bytes = command(
        "/usr/bin/tar",
        &[
            "-xOzf".as_ref(),
            archive.as_os_str(),
            "./release.json".as_ref(),
        ],
    )?;
    if identity_bytes.len() > 4096 {
        return Err(Error::Invalid("invalid release identity"));
    }
    let identity: Identity = serde_json::from_slice(&identity_bytes)?;
    if release.tag_name != format!("skillet-v{}", identity.version)
        || !promotion::valid_hex(&identity.commit, 40)
    {
        return Err(Error::Invalid("release identity mismatch"));
    }
    attest(&archive, &bundle, &release.tag_name, Some(&identity.commit))?;
    let generic = extract(&archive, directory.path(), "skillet")?;
    let caller_name = format!("skillet-{host}");
    let caller = extract(&archive, directory.path(), &caller_name)?;
    for (name, path) in [("skillet", &generic), (caller_name.as_str(), &caller)] {
        let version = command(
            path.to_str()
                .ok_or(Error::Invalid("non-UTF8 candidate path"))?,
            &["--version".as_ref()],
        )?;
        if version
            != format!(
                "{name} {}+git.{}\n",
                identity.version,
                &identity.commit[..12]
            )
            .as_bytes()
        {
            return Err(Error::Invalid("release binary identity mismatch"));
        }
    }
    Ok(VerifiedRelease {
        _directory: directory,
        version: identity.version,
        commit: identity.commit,
        generic,
        caller,
    })
}

fn attest(archive: &Path, bundle: &Path, tag: &str, commit: Option<&str>) -> Result<()> {
    let source_ref = format!("refs/tags/{tag}");
    let mut args: Vec<&std::ffi::OsStr> = vec![
        "attestation".as_ref(),
        "verify".as_ref(),
        archive.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
        "--bundle".as_ref(),
        bundle.as_os_str(),
        "--hostname".as_ref(),
        "github.com".as_ref(),
        "--deny-self-hosted-runners".as_ref(),
        "--cert-oidc-issuer".as_ref(),
        "https://token.actions.githubusercontent.com".as_ref(),
        "--repo".as_ref(),
        REPOSITORY.as_ref(),
        "--signer-workflow".as_ref(),
        WORKFLOW.as_ref(),
        "--source-ref".as_ref(),
        source_ref.as_ref(),
    ];
    if let Some(commit) = commit {
        args.push(std::ffi::OsStr::new("--source-digest"));
        args.push(std::ffi::OsStr::new(commit));
    }
    let proof = command("/usr/bin/gh", &args)?;
    let records: Vec<serde_json::Value> = serde_json::from_slice(&proof)?;
    if records.is_empty()
        || records.iter().any(|record| {
            !record
                .get("verificationResult")
                .is_some_and(serde_json::Value::is_object)
                || !record
                    .get("attestation")
                    .is_some_and(serde_json::Value::is_object)
        })
    {
        return Err(Error::Invalid(
            "verifier supplied no successful provenance record",
        ));
    }
    Ok(())
}

fn extract(archive: &Path, directory: &Path, name: &str) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;
    let bytes = command(
        "/usr/bin/tar",
        &[
            "-xOzf".as_ref(),
            archive.as_os_str(),
            format!("./{name}").as_ref(),
        ],
    )?;
    if bytes.len() as u64 > LIMIT {
        return Err(Error::Invalid("executable exceeds size limit"));
    }
    let path = directory.join(name);
    fs::write(&path, bytes)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}

#[cfg(test)]
#[path = "release_update/tests.rs"]
mod tests;

pub mod runtime;

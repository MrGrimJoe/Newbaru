//! HTTP client for the CDRCA registry API.
//! The server side lives in the site repo: functions/api/newbaru/[[path]].ts.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The MIB Works site that hosts the registry. Override with `NEWBARU_REGISTRY`.
const DEFAULT_SITE: &str = "https://mibworks.pages.dev";

pub fn site_url() -> String {
    std::env::var("NEWBARU_REGISTRY")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_SITE.to_string())
        .trim_end_matches('/')
        .to_string()
}

pub fn base_url() -> String {
    format!("{}/api/newbaru", site_url())
}

/// Turns an error status into the registry's own explanation.
async fn checked(resp: reqwest::Response) -> Result<reqwest::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body: serde_json::Value = resp.json().await.unwrap_or_default();
    let message = body["error"]["message"].as_str().unwrap_or("request failed");
    anyhow::bail!("registry: {message} (HTTP {status})")
}

#[derive(Debug, Deserialize)]
pub struct PackageInfo {
    pub manifest: crate::manifest::Manifest,
    #[serde(rename = "latestVersion")]
    pub latest_version: String,
    pub readme: String,
    pub versions: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct VersionInfo {
    pub manifest: crate::manifest::Manifest,
    #[serde(rename = "githubReleaseAssetUrl")]
    pub github_release_asset_url: String,
    /// Not in the original contract text but required for the transactional
    /// install's checksum step — flag with the registry team if genuinely absent.
    pub integrity: Option<String>,
    #[serde(default)]
    pub deprecated: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SearchResult {
    pub name: String,
    pub description: String,
    #[serde(rename = "type")]
    pub package_type: String,
    #[serde(rename = "latestVersion")]
    pub latest_version: String,
}

pub struct RegistryClient {
    http: reqwest::Client,
    base_url: String,
    token: Option<String>,
}

impl RegistryClient {
    pub fn new(token: Option<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url(),
            token,
        }
    }

    fn authed(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.token {
            Some(t) => builder.bearer_auth(t),
            None => builder,
        }
    }

    pub async fn search(&self, query: &str) -> Result<Vec<SearchResult>> {
        let url = format!("{}/search", self.base_url);
        let resp = self
            .http
            .get(&url)
            .query(&[("q", query)])
            .send()
            .await
            .context("GET /search failed")?;
        let resp = checked(resp).await?;
        resp.json().await.context("parsing /search response")
    }

    /// Raw registry answer for a path under the API root.
    pub async fn get_json(&self, path: &str) -> Result<serde_json::Value> {
        let resp = self
            .http
            .get(format!("{}/{path}", self.base_url))
            .send()
            .await
            .with_context(|| format!("GET {path} failed"))?;
        checked(resp).await?.json().await.with_context(|| format!("parsing the response for {path}"))
    }

    /// `get_json` for ordinary packages: library collections have no package manifest.
    async fn get_package<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let value = self.get_json(path).await?;
        if value["type"] == "collection" {
            anyhow::bail!("this is a library collection: use 'nbaru library install <name>'");
        }
        serde_json::from_value(value).with_context(|| format!("parsing the response for {path}"))
    }

    pub async fn package_info(&self, name: &str) -> Result<PackageInfo> {
        self.get_package(&format!("packages/{name}")).await
    }

    pub async fn version_info(&self, name: &str, version: &str) -> Result<VersionInfo> {
        self.get_package(&format!("packages/{name}/{version}")).await
    }

    /// Uploads a release. `body` is `{ manifest, archive (base64), readme, collection? }`.
    /// Returns the release status ("live", or "pending" for unsandboxed plugins).
    pub async fn publish(&self, name: &str, body: &serde_json::Value) -> Result<String> {
        let url = format!("{}/packages/{}/releases", self.base_url, name);
        let resp = self
            .authed(self.http.post(&url))
            .json(body)
            .send()
            .await
            .context("uploading the release failed")?;
        let out: serde_json::Value = checked(resp).await?.json().await?;
        Ok(out["status"].as_str().unwrap_or("live").to_string())
    }

    /// Yank, restore or deprecate one of your releases.
    pub async fn manage(&self, name: &str, version: &str, body: &serde_json::Value) -> Result<()> {
        let url = format!("{}/packages/{}/{}", self.base_url, name, version);
        let resp = self
            .authed(self.http.patch(&url))
            .json(body)
            .send()
            .await
            .context("updating the release failed")?;
        checked(resp).await?;
        Ok(())
    }

    /// Downloads a release asset (from GitHub, per the URL the registry returned)
    /// directly to the given path. Never goes through npm.
    pub async fn download_asset(&self, url: &str, dest: &std::path::Path) -> Result<()> {
        use futures_util::StreamExt;
        use std::io::Write;

        let resp = self
            .http
            .get(url)
            .send()
            .await
            .context("downloading release asset failed")?
            .error_for_status()
            .context("release asset download returned an error status")?;

        let mut file = std::fs::File::create(dest)?;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("reading download stream")?;
            file.write_all(&chunk)?;
        }
        Ok(())
    }
}

pub type DependencyMap = HashMap<String, String>;

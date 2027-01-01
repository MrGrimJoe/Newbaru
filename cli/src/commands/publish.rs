use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::path::Path;

use crate::manifest::Manifest;
use crate::registry::RegistryClient;

/// Packs the project and uploads it as a new, immutable release.
pub async fn run(project_root: &Path) -> Result<()> {
    let manifest = Manifest::load(&project_root.join("newbaru.json")).context("loading newbaru.json")?;
    let Some(token) = crate::auth::load_token()? else {
        bail!("not logged in — run 'nbaru login' first");
    };

    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("release.ba");
    crate::ba::pack(project_root, &archive)?;
    let body = serde_json::json!({
        "manifest": manifest,
        "archive": STANDARD.encode(std::fs::read(&archive)?),
        "readme": std::fs::read_to_string(project_root.join("README.md")).unwrap_or_default(),
    });

    let status = RegistryClient::new(Some(token)).publish(&manifest.name, &body).await?;
    println!("Published {}@{}", manifest.name, manifest.version);
    if status == "pending" {
        println!("It asks for unsandboxed access, so it stays hidden until a registry admin approves it.");
    }
    Ok(())
}

//! `nbaru library ...` - validate, release, install, update and roll back
//! library collections (see `collection.rs` and docs/RESOURCE-SPEC.md).

use crate::collection::{self, CollectionLock, LibraryManifest, LibraryStore, Severity};
use crate::registry::RegistryClient;
use crate::store::Store;
use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use semver::{Version, VersionReq};
use std::collections::BTreeSet;
use std::path::Path;

const CLI_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Splits `name` or `name@range`. A bare version like `1.4.0` is an exact pin.
fn parse_spec(spec: &str) -> Result<(String, Option<VersionReq>)> {
    match spec.split_once('@') {
        None => Ok((spec.to_string(), None)),
        Some((n, v)) => {
            let req = if semver::Version::parse(v).is_ok() {
                VersionReq::parse(&format!("={v}"))?
            } else {
                VersionReq::parse(v)?
            };
            Ok((n.to_string(), Some(req)))
        }
    }
}

pub fn validate(project: &Path) -> Result<()> {
    let m = LibraryManifest::load(project)?;
    let diags = m.validate(project);
    for d in &diags {
        println!("{d}");
    }
    let errors = diags.iter().filter(|d| d.severity == Severity::Error).count();
    if errors > 0 {
        bail!("{} has {errors} error(s)", m.name);
    }
    println!("{}@{}: {} resource(s), no errors", m.name, m.version, m.resources.len());
    Ok(())
}

pub fn release(project: &Path) -> Result<()> {
    let store = LibraryStore::open_default()?;
    let rel = store.publish(project)?;
    println!("released {}@{} ({} resources)", rel.library, rel.version, rel.resources.len());
    println!("release hash: {}", rel.release_hash);
    Ok(())
}

pub async fn publish(project: &Path) -> Result<()> {
    let token = crate::auth::load_token()?.context("not logged in — run 'nbaru login' first")?;
    let rel = LibraryStore::open_default()?.publish(project)?;
    let m = &rel.manifest;

    let mut files: BTreeSet<&str> = m.assets.values().map(String::as_str).collect();
    files.insert(collection::LIBRARY_MANIFEST);
    for r in &m.resources {
        files.insert(&r.entry);
        files.extend(r.files.iter().map(String::as_str));
    }
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
    for f in files {
        tar.append_path_with_name(project.join(f), f)?;
    }
    let archive = tar.into_inner()?.finish()?;

    let body = serde_json::json!({
        "collection": true,
        "manifest": { "name": m.name, "version": m.version, "description": m.description },
        "archive": STANDARD.encode(archive),
        "readme": std::fs::read_to_string(project.join("README.md")).unwrap_or_default(),
    });
    RegistryClient::new(Some(token)).publish(&m.name, &body).await?;
    println!("Published {}@{}", m.name, m.version);
    Ok(())
}

/// Copies the newest matching registry release of `name`, and its library
/// dependencies, into the local store. A registry problem only matters when
/// the store has nothing that satisfies the request.
async fn fetch(store: &LibraryStore, name: &str, req: Option<VersionReq>) -> Result<()> {
    let client = RegistryClient::new(None);
    let mut queue = vec![(name.to_string(), req)];
    let mut seen = BTreeSet::new();
    while let Some((name, req)) = queue.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let matches = |v: &Version| req.as_ref().map_or(v.pre.is_empty(), |r| r.matches(v));
        let have = store.versions(&name)?.into_iter().filter(|v| matches(v)).next_back();
        let info = match client.get_json(&format!("packages/{name}")).await {
            Ok(info) => info,
            Err(_) if have.is_some() => continue,
            Err(e) => return Err(e),
        };
        let listed = info["versions"].as_array().into_iter().flatten().filter_map(|v| v.as_str());
        let newest = listed.filter_map(|v| Version::parse(v).ok()).filter(|v| matches(v)).max();
        let version = match newest {
            Some(v) if have.as_ref().map_or(true, |h| &v > h) => v,
            _ => continue,
        };
        let remote = client.get_json(&format!("packages/{name}/{version}")).await?;
        let tmp = tempfile::tempdir()?;
        let tarball = tmp.path().join("release.tar.gz");
        let url = remote["githubReleaseAssetUrl"].as_str().context("release has no download link")?;
        client.download_asset(url, &tarball).await?;
        Store::verify_checksum(&tarball, remote["integrity"].as_str().context("release has no integrity hash")?)?;
        let src = tmp.path().join("src");
        tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&tarball)?)).unpack(&src)?;
        let release = store.publish(&src)?;
        if release.library != name {
            bail!("registry returned library '{}' when '{name}' was asked for", release.library);
        }
        for (dep, range) in &release.manifest.dependencies {
            queue.push((dep.clone(), Some(VersionReq::parse(range)?)));
        }
    }
    Ok(())
}

pub async fn install(project: &Path, spec: &str, resources: &[String], upgrade: bool) -> Result<()> {
    let store = LibraryStore::open_default()?;
    let (name, req) = parse_spec(spec)?;
    fetch(&store, &name, req.clone()).await?;
    let sel = if resources.is_empty() { None } else { Some(resources) };
    let summary = collection::install(&store, project, &name, req.as_ref(), sel, upgrade, CLI_VERSION)?;
    for (lib, ver, res) in summary.installed {
        println!("{lib}@{ver}: {}", res.join(", "));
    }
    Ok(())
}

pub fn rollback(project: &Path, name: &str) -> Result<()> {
    let store = LibraryStore::open_default()?;
    let v = collection::rollback(&store, project, name, CLI_VERSION)?;
    println!("{name} rolled back to {v}");
    Ok(())
}

pub fn list(project: &Path) -> Result<()> {
    let lock = CollectionLock::load(project)?;
    if lock.libraries.is_empty() {
        println!("no libraries installed");
    }
    for (n, l) in lock.libraries {
        let kind = if l.direct { "" } else { " (dependency)" };
        println!("{n}@{}{kind}: {}", l.version, l.resources.join(", "));
    }
    Ok(())
}

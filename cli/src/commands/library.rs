//! `nbaru library ...` - validate, release, install, update and roll back
//! library collections (see `collection.rs` and docs/RESOURCE-SPEC.md).

use crate::collection::{self, CollectionLock, LibraryManifest, LibraryStore, Severity};
use anyhow::{bail, Result};
use semver::VersionReq;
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

pub fn install(project: &Path, spec: &str, resources: &[String], upgrade: bool) -> Result<()> {
    let store = LibraryStore::open_default()?;
    let (name, req) = parse_spec(spec)?;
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

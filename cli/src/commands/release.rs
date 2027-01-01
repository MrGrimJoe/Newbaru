//! Version management: bump a manifest's version, yank or deprecate a published release.

use anyhow::{bail, Context, Result};
use semver::{Prerelease, Version};
use std::path::Path;

use crate::registry::RegistryClient;

fn next_version(current: &Version, bump: &str) -> Result<Version> {
    let mut v = current.clone();
    v.pre = Prerelease::EMPTY;
    v.build = Default::default();
    // A pre-release becomes its own stable version before anything is incremented.
    let finishing = !current.pre.is_empty();
    match bump {
        "patch" if finishing => {}
        "patch" => v.patch += 1,
        "minor" => {
            if !(finishing && v.patch == 0) {
                v.minor += 1;
                v.patch = 0;
            }
        }
        "major" => {
            if !(finishing && v.minor == 0 && v.patch == 0) {
                v.major += 1;
                v.minor = 0;
                v.patch = 0;
            }
        }
        exact => return Version::parse(exact).context("use patch, minor, major or an exact version like 1.2.0"),
    }
    Ok(v)
}

/// Changes only the top-level "version" value, keeping the file's layout and key order.
fn set_version(raw: &str, new: &str) -> Result<String> {
    let mut expected: serde_json::Value = serde_json::from_str(raw).context("manifest is not valid JSON")?;
    let old = expected["version"].as_str().context("manifest has no \"version\"")?.to_string();
    expected["version"] = new.into();
    let quoted = format!("\"{old}\"");
    for (at, _) in raw.match_indices(&quoted) {
        let candidate = format!("{}\"{new}\"{}", &raw[..at], &raw[at + quoted.len()..]);
        if serde_json::from_str::<serde_json::Value>(&candidate).ok().as_ref() == Some(&expected) {
            return Ok(candidate);
        }
    }
    bail!("could not find the version field to change")
}

/// `nbaru version [patch|minor|major|x.y.z]`; with no argument, prints the current version.
pub fn version(project: &Path, bump: Option<&str>) -> Result<()> {
    let path = ["newbaru.json", "newbaru-library.json"]
        .iter()
        .map(|f| project.join(f))
        .find(|p| p.is_file())
        .context("no newbaru.json or newbaru-library.json here")?;
    let raw = std::fs::read_to_string(&path)?;
    let value: serde_json::Value = serde_json::from_str(&raw)?;
    let current = Version::parse(value["version"].as_str().unwrap_or("")).context("current version is not valid semver")?;
    let Some(bump) = bump else {
        println!("{current}");
        return Ok(());
    };
    let new = next_version(&current, bump)?;
    std::fs::write(&path, set_version(&raw, &new.to_string())?)?;
    println!("{current} -> {new}");
    Ok(())
}

/// `spec` is `name@version`.
pub async fn manage(spec: &str, change: serde_json::Value) -> Result<()> {
    let (name, version) = spec.split_once('@').context("use name@version")?;
    let token = crate::auth::load_token()?.context("not logged in — run 'nbaru login' first")?;
    RegistryClient::new(Some(token)).manage(name, version, &change).await?;
    println!("Updated {name}@{version}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bumps() {
        let next = |v: &str, b: &str| next_version(&Version::parse(v).unwrap(), b).unwrap().to_string();
        assert_eq!(next("1.2.3", "patch"), "1.2.4");
        assert_eq!(next("1.2.3", "minor"), "1.3.0");
        assert_eq!(next("1.2.3", "major"), "2.0.0");
        assert_eq!(next("1.2.3-beta.1", "patch"), "1.2.3");
        assert_eq!(next("2.0.0-beta.1", "major"), "2.0.0");
    }

    #[test]
    fn only_the_top_level_version_changes() {
        let raw = r#"{ "resources": [{ "version": "1.0.0" }], "version": "1.0.0" }"#;
        assert_eq!(
            set_version(raw, "1.0.1").unwrap(),
            r#"{ "resources": [{ "version": "1.0.0" }], "version": "1.0.1" }"#
        );
    }
}

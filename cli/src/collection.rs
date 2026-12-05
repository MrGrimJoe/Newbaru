//! Library collections: the shared packaging model behind Quark and Animations.
//!
//! Three concepts, kept apart (full write-up in `docs/RESOURCE-SPEC.md`):
//!
//! * **Plugin**   - extends Newbaru itself (`type: "plugin"` in `newbaru.json`).
//! * **Library**  - a maintained, versioned collection of resources, described by
//!                  `newbaru-library.json`. The unit of publishing. (This is NOT the
//!                  older `type: "library"` package, which is a script bundle that
//!                  extends a plugin; that mechanism is untouched.)
//! * **Resource** - an independently addressable, independently versioned item
//!                  inside a library (`<library>/<resource>@<version>`).
//!
//! A *release* is an immutable, content-addressed snapshot of one library version.
//! File contents live once in a blob store keyed by sha256, so identical files
//! shared between resources, or between releases, are stored a single time.
//!
//! Nothing here touches `newbaru.json`, which stays a fixed registry contract.

use anyhow::{anyhow, bail, Context, Result};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

pub const LIBRARY_MANIFEST: &str = "newbaru-library.json";
pub const COLLECTION_LOCK: &str = "newbaru-libraries.lock.json";
pub const INSTALL_DIR: &str = "newbaru_libraries";

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

/// How safely a resource can be lifted out of its source project. Declared by
/// whoever extracts the resource; never guessed silently.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Portability {
    /// Needs nothing beyond its own files.
    Portable,
    /// Portable, but declares extra dependencies (`external` / `requires`).
    PortableWithDependencies,
    /// Only works through a named framework adapter (`adapter`).
    NeedsAdapter,
    /// Could not be safely extracted. Cannot be released.
    Unsafe,
}

impl Default for Portability {
    fn default() -> Self {
        Portability::Portable
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PropDecl {
    pub name: String,
    #[serde(rename = "type", default = "default_prop_type")]
    pub ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
}

fn default_prop_type() -> String {
    "string".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEntry {
    pub name: String,
    /// Free-form on purpose: "component", "animation", "effect", "html", ...
    pub kind: String,
    pub version: String,
    /// Main file, relative to the library root.
    pub entry: String,
    /// Extra files belonging to this resource only.
    #[serde(default)]
    pub files: Vec<String>,
    /// Ids from the library's shared `assets` table this resource needs.
    #[serde(default)]
    pub assets: Vec<String>,
    /// Other resources: `"navbar"` (same library) or `"other-lib/navbar"`.
    #[serde(default)]
    pub depends: BTreeMap<String, String>,
    /// External packages (npm names) the resource needs at runtime.
    #[serde(default)]
    pub external: BTreeMap<String, String>,
    /// Runtime capabilities / plugins it needs, e.g. `{"quark": "^1"}`.
    #[serde(default)]
    pub requires: BTreeMap<String, String>,
    /// Properties exposed for configuration.
    #[serde(default)]
    pub props: Vec<PropDecl>,
    /// Global styles / CSS variables / window globals it relies on or defines.
    /// Listed explicitly so they are never silently discarded.
    #[serde(default)]
    pub globals: Vec<String>,
    #[serde(default)]
    pub portability: Portability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Compat {
    /// Range of Newbaru CLI versions this library supports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newbaru: Option<String>,
    /// Plugin name -> supported version range.
    #[serde(default)]
    pub plugins: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryManifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub repository: String,
    #[serde(default)]
    pub compat: Compat,
    /// Library-level dependencies: other libraries and the range required.
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    /// Shared asset table: id -> path. Stored once per release however many
    /// resources reference it.
    #[serde(default)]
    pub assets: BTreeMap<String, String>,
    pub resources: Vec<ResourceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tag = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{tag}[{}]: {}", self.code, self.message)
    }
}

pub fn has_errors(d: &[Diagnostic]) -> bool {
    d.iter().any(|x| x.severity == Severity::Error)
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !s.starts_with('-')
}

/// Library-relative path: forward slashes, no `..`, not absolute.
fn safe_rel(p: &str) -> bool {
    if p.is_empty() || p.contains('\\') {
        return false;
    }
    Path::new(p)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
}

impl LibraryManifest {
    pub fn load(root: &Path) -> Result<Self> {
        let p = root.join(LIBRARY_MANIFEST);
        let raw = std::fs::read_to_string(&p)
            .with_context(|| format!("could not read {}", p.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("{} is not valid", p.display()))
    }

    pub fn resource(&self, name: &str) -> Option<&ResourceEntry> {
        self.resources.iter().find(|r| r.name == name)
    }

    /// Every problem found, not just the first. Checks the files on disk too.
    pub fn validate(&self, root: &Path) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let mut warnings: Vec<Diagnostic> = Vec::new();
        let mut err = |code: &'static str, message: String| {
            out.push(Diagnostic { severity: Severity::Error, code, message })
        };

        if !is_slug(&self.name) {
            err("bad-name", format!("library name {:?} must be lowercase letters, digits, '-' or '_'", self.name));
        }
        if Version::parse(&self.version).is_err() {
            err("bad-version", format!("library version {:?} is not valid semver", self.version));
        }
        if let Some(r) = &self.compat.newbaru {
            if VersionReq::parse(r).is_err() {
                err("bad-compat", format!("compat.newbaru {r:?} is not a valid version range"));
            }
        }
        for (p, r) in &self.compat.plugins {
            if VersionReq::parse(r).is_err() {
                err("bad-compat", format!("compat.plugins.{p} {r:?} is not a valid version range"));
            }
        }
        for (lib, r) in &self.dependencies {
            if !is_slug(lib) {
                err("bad-dependency", format!("dependency name {lib:?} is invalid"));
            }
            if lib == &self.name {
                err("self-dependency", "a library cannot depend on itself".into());
            }
            if VersionReq::parse(r).is_err() {
                err("bad-dependency", format!("dependency {lib} range {r:?} is not valid"));
            }
        }
        for (id, path) in &self.assets {
            if !is_slug(id) {
                err("bad-asset", format!("asset id {id:?} is invalid"));
            }
            if !safe_rel(path) {
                err("bad-path", format!("asset {id}: path {path:?} must be relative and stay inside the library"));
            } else if !root.join(path).is_file() {
                err("missing-asset", format!("asset {id}: file {path:?} does not exist"));
            }
        }

        let mut seen = BTreeSet::new();
        for r in &self.resources {
            let who = format!("resource {:?}", r.name);
            if !is_slug(&r.name) {
                err("bad-name", format!("{who}: name must be lowercase letters, digits, '-' or '_'"));
            }
            if !seen.insert(r.name.clone()) {
                err("duplicate-resource", format!("{who} is declared more than once"));
            }
            if r.kind.trim().is_empty() {
                err("bad-kind", format!("{who}: kind is required"));
            }
            if Version::parse(&r.version).is_err() {
                err("bad-version", format!("{who}: version {:?} is not valid semver", r.version));
            }
            for f in std::iter::once(&r.entry).chain(r.files.iter()) {
                if !safe_rel(f) {
                    err("bad-path", format!("{who}: path {f:?} must be relative and stay inside the library"));
                } else if !root.join(f).is_file() {
                    err("missing-file", format!("{who}: file {f:?} does not exist"));
                }
            }
            for a in &r.assets {
                if !self.assets.contains_key(a) {
                    err("unknown-asset", format!("{who}: asset {a:?} is not in the library's assets table"));
                }
            }
            for (dep, range) in r.depends.iter().chain(r.external.iter()).chain(r.requires.iter()) {
                if VersionReq::parse(range).is_err() {
                    err("bad-dependency", format!("{who}: {dep} range {range:?} is not valid"));
                }
            }
            for dep in r.depends.keys() {
                match dep.split_once('/') {
                    None => {
                        if dep == &r.name {
                            err("self-dependency", format!("{who} depends on itself"));
                        } else if self.resource(dep).is_none() {
                            err("unknown-dependency", format!("{who}: depends on {dep:?}, which this library does not contain"));
                        }
                    }
                    Some((lib, _res)) => {
                        if !self.dependencies.contains_key(lib) {
                            err("undeclared-library", format!("{who}: depends on {dep:?} but library {lib:?} is not in `dependencies`"));
                        }
                    }
                }
            }
            match r.portability {
                Portability::Unsafe => err("unsafe-resource", format!("{who} is marked unsafe to extract and cannot be released")),
                Portability::NeedsAdapter if r.adapter.as_deref().map_or(true, |a| a.trim().is_empty()) => {
                    err("missing-adapter", format!("{who} is marked needs-adapter but names no adapter"))
                }
                Portability::Portable if !(r.external.is_empty() && r.requires.is_empty()) => {
                    err("portability-mismatch", format!("{who} is marked portable but declares external/requires dependencies; use portable-with-dependencies"))
                }
                _ => {}
            }
            if r.adapter.is_some() && r.portability != Portability::NeedsAdapter {
                warnings.push(Diagnostic { severity: Severity::Warning, code: "unused-adapter", message: format!("{who}: adapter is set but portability is not needs-adapter") });
            }
        }

        out.extend(warnings);
        // In-library dependency cycles.
        if let Some(cycle) = self.find_cycle() {
            out.push(Diagnostic { severity: Severity::Error, code: "dependency-cycle", message: format!("resource dependency cycle: {}", cycle.join(" -> ")) });
        }
        out
    }

    fn find_cycle(&self) -> Option<Vec<String>> {
        fn visit(m: &LibraryManifest, n: &str, stack: &mut Vec<String>, done: &mut BTreeSet<String>) -> Option<Vec<String>> {
            if let Some(i) = stack.iter().position(|s| s == n) {
                let mut c = stack[i..].to_vec();
                c.push(n.to_string());
                return Some(c);
            }
            if done.contains(n) {
                return None;
            }
            let r = m.resource(n)?;
            stack.push(n.to_string());
            for d in r.depends.keys().filter(|d| !d.contains('/')) {
                if let Some(c) = visit(m, d, stack, done) {
                    return Some(c);
                }
            }
            stack.pop();
            done.insert(n.to_string());
            None
        }
        let mut done = BTreeSet::new();
        for r in &self.resources {
            if let Some(c) = visit(self, &r.name, &mut Vec::new(), &mut done) {
                return Some(c);
            }
        }
        None
    }

    /// The resources needed to use `selected` (all when `None`): the selection plus
    /// everything it depends on inside this library.
    pub fn closure(&self, selected: Option<&[String]>) -> Result<Vec<String>> {
        let mut want: Vec<String> = match selected {
            Some(s) if !s.is_empty() => s.to_vec(),
            _ => self.resources.iter().map(|r| r.name.clone()).collect(),
        };
        let mut out = BTreeSet::new();
        while let Some(n) = want.pop() {
            if !out.insert(n.clone()) {
                continue;
            }
            let r = self.resource(&n).ok_or_else(|| {
                let known: Vec<_> = self.resources.iter().map(|r| r.name.as_str()).collect();
                anyhow!("library {} has no resource {:?} (it has: {})", self.name, n, known.join(", "))
            })?;
            want.extend(r.depends.keys().filter(|d| !d.contains('/')).cloned());
        }
        Ok(out.into_iter().collect())
    }
}

// ---------------------------------------------------------------------------
// Releases
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReleasedResource {
    pub version: String,
    /// relative path -> sha256 of contents
    pub files: BTreeMap<String, String>,
    /// asset id -> sha256 of contents
    pub assets: BTreeMap<String, String>,
    /// Hash over version + files + assets. Same version must mean same hash.
    pub content_hash: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub library: String,
    pub version: String,
    pub manifest: LibraryManifest,
    pub resources: BTreeMap<String, ReleasedResource>,
    /// asset id -> sha256, for the whole library
    pub assets: BTreeMap<String, String>,
    pub release_hash: String,
}

fn sha_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// BTreeMap keys and fixed struct field order make serde_json output canonical.
fn canonical_hash<T: Serialize>(v: &T) -> Result<String> {
    Ok(sha_hex(&serde_json::to_vec(v)?))
}

pub struct LibraryStore {
    root: PathBuf,
}

impl LibraryStore {
    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(root.join("blobs"))?;
        std::fs::create_dir_all(root.join("releases"))?;
        Ok(Self { root })
    }

    /// `NEWBARU_LIBRARY_STORE` if set, else a `libraries` folder in the CLI's data dir.
    pub fn open_default() -> Result<Self> {
        if let Ok(p) = std::env::var("NEWBARU_LIBRARY_STORE") {
            if !p.is_empty() {
                return Self::at(p);
            }
        }
        let dirs = directories::ProjectDirs::from("", "", "Newbaru")
            .context("could not determine this OS's local data directory")?;
        Self::at(dirs.data_local_dir().join("libraries"))
    }

    fn blob_path(&self, hash: &str) -> PathBuf {
        self.root.join("blobs").join(hash)
    }

    fn release_path(&self, lib: &str, version: &str) -> PathBuf {
        self.root.join("releases").join(lib).join(format!("{version}.json"))
    }

    fn put_blob(&self, bytes: &[u8]) -> Result<String> {
        let h = sha_hex(bytes);
        let p = self.blob_path(&h);
        if !p.exists() {
            let tmp = self.root.join("blobs").join(format!(".{h}.tmp"));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &p)?;
        }
        Ok(h)
    }

    pub fn blob(&self, hash: &str) -> Result<Vec<u8>> {
        let bytes = std::fs::read(self.blob_path(hash))
            .with_context(|| format!("blob {hash} is missing from the library store"))?;
        if sha_hex(&bytes) != hash {
            bail!("blob {hash} is corrupted (contents do not match its hash)");
        }
        Ok(bytes)
    }

    pub fn versions(&self, lib: &str) -> Result<Vec<Version>> {
        let dir = self.root.join("releases").join(lib);
        let mut v = Vec::new();
        if dir.is_dir() {
            for e in std::fs::read_dir(dir)? {
                let name = e?.file_name().to_string_lossy().to_string();
                if let Some(s) = name.strip_suffix(".json") {
                    if let Ok(ver) = Version::parse(s) {
                        v.push(ver);
                    }
                }
            }
        }
        v.sort();
        Ok(v)
    }

    pub fn release(&self, lib: &str, version: &str) -> Result<Release> {
        let p = self.release_path(lib, version);
        let raw = std::fs::read_to_string(&p)
            .with_context(|| format!("no release {lib}@{version} in the library store"))?;
        let rel: Release = serde_json::from_str(&raw)?;
        if canonical_hash(&(&rel.manifest, &rel.resources, &rel.assets))? != rel.release_hash {
            bail!("release {lib}@{version} has been modified after publishing (hash mismatch)");
        }
        Ok(rel)
    }

    /// Snapshot `root` as an immutable release.
    ///
    /// Refuses to: publish a manifest with errors; overwrite an existing version with
    /// different content; reuse a resource version for changed content.
    pub fn publish(&self, root: &Path) -> Result<Release> {
        let manifest = LibraryManifest::load(root)?;
        let diags = manifest.validate(root);
        if has_errors(&diags) {
            let msgs: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
            bail!("{} cannot be released:\n  {}", manifest.name, msgs.join("\n  "));
        }

        let mut assets = BTreeMap::new();
        for (id, path) in &manifest.assets {
            assets.insert(id.clone(), self.put_blob(&std::fs::read(root.join(path))?)?);
        }
        let mut resources = BTreeMap::new();
        for r in &manifest.resources {
            let mut files = BTreeMap::new();
            for f in std::iter::once(&r.entry).chain(r.files.iter()) {
                files.insert(f.clone(), self.put_blob(&std::fs::read(root.join(f))?)?);
            }
            let ra: BTreeMap<String, String> = r.assets.iter().map(|a| (a.clone(), assets[a].clone())).collect();
            let content_hash = canonical_hash(&(&r.version, &files, &ra))?;
            resources.insert(r.name.clone(), ReleasedResource { version: r.version.clone(), files, assets: ra, content_hash });
        }
        let release_hash = canonical_hash(&(&manifest, &resources, &assets))?;
        let release = Release {
            library: manifest.name.clone(),
            version: manifest.version.clone(),
            manifest,
            resources,
            assets,
            release_hash,
        };

        // Same library version already published?
        let existing = self.release_path(&release.library, &release.version);
        if existing.exists() {
            let prev = self.release(&release.library, &release.version)?;
            if prev.release_hash == release.release_hash {
                return Ok(prev); // idempotent
            }
            bail!(
                "{}@{} is already published with different content. Published releases are immutable; bump the library version.",
                release.library, release.version
            );
        }
        // A resource version may never be reused for changed content.
        for v in self.versions(&release.library)? {
            let prev = self.release(&release.library, &v.to_string())?;
            for (name, now) in &release.resources {
                if let Some(old) = prev.resources.get(name) {
                    if old.version == now.version && old.content_hash != now.content_hash {
                        bail!(
                            "resource {}/{}@{} changed since {}@{} but kept the same version; bump the resource version.",
                            release.library, name, now.version, prev.library, prev.version
                        );
                    }
                }
            }
        }

        let dir = existing.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!(".{}.tmp", release.version));
        std::fs::write(&tmp, serde_json::to_vec_pretty(&release)?)?;
        std::fs::rename(&tmp, &existing)?;
        Ok(release)
    }
}

// ---------------------------------------------------------------------------
// Cross-library dependency resolution
// ---------------------------------------------------------------------------

/// Picks one version per library satisfying every constraint, starting from
/// `roots` and following each chosen release's `dependencies`.
pub fn resolve_graph(store: &LibraryStore, roots: &[(String, VersionReq)]) -> Result<BTreeMap<String, Version>> {
    let mut picks: BTreeMap<String, Version> = BTreeMap::new();
    for _ in 0..50 {
        let mut constraints: BTreeMap<String, Vec<(VersionReq, String)>> = BTreeMap::new();
        for (n, r) in roots {
            constraints.entry(n.clone()).or_default().push((r.clone(), "the project".into()));
        }
        for (n, v) in &picks {
            let rel = store.release(n, &v.to_string())?;
            for (dep, range) in &rel.manifest.dependencies {
                let req = VersionReq::parse(range).with_context(|| format!("{n}@{v}: bad range for {dep}"))?;
                constraints.entry(dep.clone()).or_default().push((req, format!("{n}@{v}")));
            }
        }
        let mut next = BTreeMap::new();
        for (name, cs) in &constraints {
            let best = store.versions(name)?.into_iter().rev().find(|v| cs.iter().all(|(r, _)| r.matches(v)));
            match best {
                Some(v) => {
                    next.insert(name.clone(), v);
                }
                None => {
                    let have: Vec<String> = store.versions(name)?.iter().map(|v| v.to_string()).collect();
                    let wants: Vec<String> = cs.iter().map(|(r, by)| format!("{r} (required by {by})")).collect();
                    bail!(
                        "no version of library {name} satisfies all of: {}. Available: {}",
                        wants.join("; "),
                        if have.is_empty() { "none".into() } else { have.join(", ") }
                    );
                }
            }
        }
        if next == picks {
            return Ok(picks);
        }
        picks = next;
    }
    bail!("library dependency resolution did not settle (conflicting ranges keep changing the choice)")
}

// ---------------------------------------------------------------------------
// Install, lock, rollback
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LockedLibrary {
    pub version: String,
    pub release_hash: String,
    /// Resources actually installed (selection plus their dependencies).
    pub resources: Vec<String>,
    /// Earlier installed versions, oldest first. Used by rollback.
    #[serde(default)]
    pub history: Vec<String>,
    /// True when the user asked for this library directly, false when it was
    /// pulled in as a dependency of another library.
    #[serde(default = "yes")]
    pub direct: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct CollectionLock {
    #[serde(default)]
    pub libraries: BTreeMap<String, LockedLibrary>,
}

impl CollectionLock {
    pub fn load(project: &Path) -> Result<Self> {
        let p = project.join(COLLECTION_LOCK);
        if !p.exists() {
            return Ok(Self::default());
        }
        serde_json::from_str(&std::fs::read_to_string(&p)?).with_context(|| format!("{} is not valid", p.display()))
    }

    pub fn save(&self, project: &Path) -> Result<()> {
        std::fs::write(project.join(COLLECTION_LOCK), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

fn install_dir(project: &Path, lib: &str, version: &str) -> PathBuf {
    project.join(INSTALL_DIR).join(lib).join(version)
}

/// Writes only the files of `resources` (and the shared assets they reference) for
/// one release. Layout: `<lib>/<version>/<resource>/<file>` and
/// `<lib>/<version>/_assets/<asset-id>`. Older version folders are left in place.
fn materialize(store: &LibraryStore, rel: &Release, resources: &[String], project: &Path) -> Result<()> {
    let base = install_dir(project, &rel.library, &rel.version);
    let mut assets: BTreeSet<&String> = BTreeSet::new();
    for name in resources {
        let r = rel.resources.get(name).ok_or_else(|| anyhow!("release {}@{} has no resource {name}", rel.library, rel.version))?;
        for (path, hash) in &r.files {
            let dest = base.join(name).join(path);
            std::fs::create_dir_all(dest.parent().unwrap())?;
            std::fs::write(&dest, store.blob(hash)?)?;
        }
        assets.extend(r.assets.keys());
    }
    for id in assets {
        let dest = base.join("_assets").join(id);
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(&dest, store.blob(&rel.assets[id])?)?;
    }
    Ok(())
}

pub fn check_cli_compat(rel: &Release, cli_version: &str) -> Result<()> {
    if let Some(r) = &rel.manifest.compat.newbaru {
        let req = VersionReq::parse(r)?;
        let mut v = Version::parse(cli_version)?;
        // A beta CLI counts as its base version; semver ranges skip pre-releases.
        v.pre = semver::Prerelease::EMPTY;
        if !req.matches(&v) {
            bail!("{}@{} requires Newbaru {r}, but this CLI is {cli_version}", rel.library, rel.version);
        }
    }
    Ok(())
}

#[derive(Debug)]
pub struct InstallSummary {
    pub installed: Vec<(String, String, Vec<String>)>,
}

/// Install `name` (optionally only `selected` resources) plus everything it needs.
///
/// A library already in the lock stays at its locked version unless `upgrade` is set
/// or an explicit `req` is given. Dependencies come from `resolve_graph`.
pub fn install(
    store: &LibraryStore,
    project: &Path,
    name: &str,
    req: Option<&VersionReq>,
    selected: Option<&[String]>,
    upgrade: bool,
    cli_version: &str,
) -> Result<InstallSummary> {
    let mut lock = CollectionLock::load(project)?;
    let any = VersionReq::STAR;

    // Roots: this request, plus everything already locked (kept at its pinned version).
    let mut roots: Vec<(String, VersionReq)> = Vec::new();
    for (n, l) in &lock.libraries {
        if n == name {
            continue;
        }
        roots.push((n.clone(), VersionReq::parse(&format!("={}", l.version))?));
    }
    let own_req = match (req, lock.libraries.get(name), upgrade) {
        (Some(r), _, _) => r.clone(),
        (None, Some(l), false) => VersionReq::parse(&format!("={}", l.version))?,
        _ => any,
    };
    roots.push((name.to_string(), own_req));
    let picks = resolve_graph(store, &roots)?;

    // Per-library selected resources (resource-level cross-library deps pull in only what is needed).
    let mut want: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let top = store.release(name, &picks[name].to_string())?;
    for r in top.manifest.closure(selected)? {
        want.entry(name.to_string()).or_default().insert(r);
    }
    // Keep what was previously installed for other libraries.
    for (n, l) in &lock.libraries {
        if n != name {
            want.entry(n.clone()).or_default().extend(l.resources.iter().cloned());
        } else if selected.is_some() && !upgrade {
            // Adding resources to an existing install keeps the ones already there.
            want.entry(n.clone()).or_default().extend(l.resources.iter().cloned());
        }
    }
    let mut queue: Vec<String> = want.iter().flat_map(|(l, rs)| rs.iter().map(move |r| format!("{l}/{r}"))).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let (lib, res) = id.split_once('/').unwrap();
        let ver = picks.get(lib).ok_or_else(|| anyhow!("library {lib} was not resolved"))?;
        let rel = store.release(lib, &ver.to_string())?;
        let entry = rel.manifest.resource(res).ok_or_else(|| anyhow!("{lib}@{ver} has no resource {res:?}"))?;
        for dep in entry.depends.keys() {
            let (dl, dr) = match dep.split_once('/') {
                Some((l, r)) => (l.to_string(), r.to_string()),
                None => (lib.to_string(), dep.clone()),
            };
            let dver = picks.get(&dl).ok_or_else(|| anyhow!("{id} needs library {dl}, which was not resolved"))?;
            let drel = store.release(&dl, &dver.to_string())?;
            if drel.manifest.resource(&dr).is_none() {
                bail!("{id} depends on {dl}/{dr}, but {dl}@{dver} has no such resource");
            }
            if want.entry(dl.clone()).or_default().insert(dr.clone()) {
                queue.push(format!("{dl}/{dr}"));
            }
        }
    }

    // Compatibility, then write everything, then update the lock last.
    let mut summary = InstallSummary { installed: Vec::new() };
    let mut new_entries = BTreeMap::new();
    for (lib, ver) in &picks {
        let rel = store.release(lib, &ver.to_string())?;
        check_cli_compat(&rel, cli_version)?;
        let mut res: Vec<String> = want.get(lib).cloned().unwrap_or_default().into_iter().collect();
        if res.is_empty() {
            res = rel.manifest.closure(None)?; // dependency pulled in with no resource-level detail
        }
        materialize(store, &rel, &res, project)?;
        let mut entry = LockedLibrary {
            version: ver.to_string(),
            release_hash: rel.release_hash.clone(),
            resources: res.clone(),
            history: Vec::new(),
            direct: lib == name || lock.libraries.get(lib).map_or(false, |l| l.direct),
        };
        if let Some(old) = lock.libraries.get(lib) {
            entry.history = old.history.clone();
            if old.version != entry.version {
                entry.history.push(old.version.clone());
            }
        }
        summary.installed.push((lib.clone(), ver.to_string(), res));
        new_entries.insert(lib.clone(), entry);
    }
    lock.libraries.extend(new_entries);
    lock.save(project)?;
    Ok(summary)
}

/// Switch `name` back to the version it had before its last change. Newer files stay
/// on disk; only the lock moves.
pub fn rollback(store: &LibraryStore, project: &Path, name: &str, cli_version: &str) -> Result<String> {
    let mut lock = CollectionLock::load(project)?;
    let cur = lock.libraries.get(name).cloned().ok_or_else(|| anyhow!("{name} is not installed"))?;
    let prev = cur.history.last().cloned().ok_or_else(|| anyhow!("{name} has no earlier version to roll back to"))?;
    let rel = store.release(name, &prev)?;
    check_cli_compat(&rel, cli_version)?;
    // Keep only resources the older release still has.
    let res: Vec<String> = cur.resources.iter().filter(|r| rel.resources.contains_key(*r)).cloned().collect();
    let dropped: Vec<&String> = cur.resources.iter().filter(|r| !rel.resources.contains_key(*r)).collect();
    if !dropped.is_empty() {
        bail!("cannot roll back {name} to {prev}: it does not contain installed resource(s) {dropped:?}");
    }
    materialize(store, &rel, &res, project)?;
    let mut history = cur.history.clone();
    history.pop();
    lock.libraries.insert(
        name.to_string(),
        LockedLibrary { version: prev.clone(), release_hash: rel.release_hash, resources: res, history, direct: cur.direct },
    );
    lock.save(project)?;
    Ok(prev)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    /// A small "rossy-day" library in a temp dir.
    fn rossy(version: &str, navbar_src: &str, navbar_v: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(r, "navbar/navbar.html", navbar_src);
        write(r, "card/card.html", "<div class=card></div>");
        write(r, "modal/modal.html", "<dialog></dialog>");
        write(r, "shared/logo.svg", "<svg/>");
        let m = serde_json::json!({
            "name": "rossy-day", "version": version, "license": "IOSL",
            "compat": { "newbaru": ">=0.2.0" },
            "assets": { "logo": "shared/logo.svg" },
            "resources": [
                { "name": "navbar", "kind": "component", "version": navbar_v, "entry": "navbar/navbar.html", "assets": ["logo"] },
                { "name": "card", "kind": "component", "version": "1.1.0", "entry": "card/card.html", "assets": ["logo"] },
                { "name": "modal", "kind": "component", "version": "2.0.0", "entry": "modal/modal.html",
                  "depends": { "card": "^1" } }
            ]
        });
        write(r, LIBRARY_MANIFEST, &m.to_string());
        d
    }

    fn store() -> (tempfile::TempDir, LibraryStore) {
        let d = tempfile::tempdir().unwrap();
        let s = LibraryStore::at(d.path()).unwrap();
        (d, s)
    }

    #[test]
    fn validate_reports_every_problem() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.html", "x");
        let m = serde_json::json!({
            "name": "Bad Name", "version": "nope",
            "resources": [
              { "name": "a", "kind": "component", "version": "1.0.0", "entry": "a.html", "depends": {"ghost": "^1"} },
              { "name": "a", "kind": "component", "version": "1.0.0", "entry": "../escape.html" },
              { "name": "u", "kind": "effect", "version": "1.0.0", "entry": "a.html", "portability": "unsafe" },
              { "name": "n", "kind": "effect", "version": "1.0.0", "entry": "a.html", "portability": "needs-adapter" }
            ]
        });
        write(d.path(), LIBRARY_MANIFEST, &m.to_string());
        let diags = LibraryManifest::load(d.path()).unwrap().validate(d.path());
        let codes: BTreeSet<_> = diags.iter().map(|x| x.code).collect();
        for c in ["bad-name", "bad-version", "unknown-dependency", "duplicate-resource", "bad-path", "unsafe-resource", "missing-adapter"] {
            assert!(codes.contains(c), "missing diagnostic {c}: {codes:?}");
        }
    }

    #[test]
    fn cycle_is_detected() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.html", "x");
        let m = serde_json::json!({ "name": "c", "version": "1.0.0", "resources": [
            { "name": "a", "kind": "k", "version": "1.0.0", "entry": "a.html", "depends": {"b": "*"} },
            { "name": "b", "kind": "k", "version": "1.0.0", "entry": "a.html", "depends": {"a": "*"} } ]});
        write(d.path(), LIBRARY_MANIFEST, &m.to_string());
        let diags = LibraryManifest::load(d.path()).unwrap().validate(d.path());
        assert!(diags.iter().any(|x| x.code == "dependency-cycle"));
    }

    #[test]
    fn release_is_immutable_and_idempotent() {
        let (_sd, s) = store();
        let lib = rossy("1.4.0", "<nav/>", "1.2.0");
        let a = s.publish(lib.path()).unwrap();
        let b = s.publish(lib.path()).unwrap();
        assert_eq!(a.release_hash, b.release_hash);
        // Same library version, changed content: refused.
        write(lib.path(), "card/card.html", "<div class=changed></div>");
        let err = s.publish(lib.path()).unwrap_err().to_string();
        assert!(err.contains("immutable"), "{err}");
    }

    #[test]
    fn resource_version_cannot_be_reused_for_changed_content() {
        let (_sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        let err = s.publish(rossy("1.4.1", "<nav class=new/>", "1.2.0").path()).unwrap_err().to_string();
        assert!(err.contains("navbar") && err.contains("bump the resource version"), "{err}");
        // Bumping the resource version is accepted.
        s.publish(rossy("1.4.1", "<nav class=new/>", "1.3.0").path()).unwrap();
        assert_eq!(s.versions("rossy-day").unwrap().len(), 2);
    }

    #[test]
    fn identical_files_are_stored_once() {
        let (sd, s) = store();
        let lib = rossy("1.4.0", "<nav/>", "1.2.0");
        write(lib.path(), "card/copy.html", "<div class=card></div>"); // same bytes as card.html
        let mut m: serde_json::Value = serde_json::from_str(&fs::read_to_string(lib.path().join(LIBRARY_MANIFEST)).unwrap()).unwrap();
        m["resources"][1]["files"] = serde_json::json!(["card/copy.html"]);
        write(lib.path(), LIBRARY_MANIFEST, &m.to_string());
        s.publish(lib.path()).unwrap();
        // navbar, card (x2 identical), modal, logo => 4 distinct blobs.
        let n = fs::read_dir(sd.path().join("blobs")).unwrap().count();
        assert_eq!(n, 4, "expected deduplicated blobs");
    }

    #[test]
    fn selective_install_only_writes_selected_closure_and_needed_assets() {
        let (_sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        let proj = tempfile::tempdir().unwrap();
        let sel = vec!["modal".to_string()];
        let sum = install(&s, proj.path(), "rossy-day", None, Some(&sel), false, "0.2.9").unwrap();
        assert_eq!(sum.installed[0].2, vec!["card".to_string(), "modal".to_string()]);
        let base = proj.path().join(INSTALL_DIR).join("rossy-day").join("1.4.0");
        assert!(base.join("modal/modal/modal.html").is_file());
        assert!(base.join("card/card/card.html").is_file());
        assert!(!base.join("navbar").exists(), "navbar was not requested");
        assert!(base.join("_assets/logo").is_file(), "card needs the shared logo");
    }

    #[test]
    fn lock_pins_and_rollback_restores_previous() {
        let (_sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        s.publish(rossy("1.5.0", "<nav v2/>", "1.3.0").path()).unwrap();
        let proj = tempfile::tempdir().unwrap();
        let req = VersionReq::parse("=1.4.0").unwrap();
        install(&s, proj.path(), "rossy-day", Some(&req), None, false, "0.2.9").unwrap();
        // A plain install keeps the pin even though 1.5.0 exists.
        install(&s, proj.path(), "rossy-day", None, None, false, "0.2.9").unwrap();
        assert_eq!(CollectionLock::load(proj.path()).unwrap().libraries["rossy-day"].version, "1.4.0");
        // Explicit upgrade moves to 1.5.0 and remembers 1.4.0.
        install(&s, proj.path(), "rossy-day", None, None, true, "0.2.9").unwrap();
        let l = CollectionLock::load(proj.path()).unwrap();
        assert_eq!(l.libraries["rossy-day"].version, "1.5.0");
        assert_eq!(l.libraries["rossy-day"].history, vec!["1.4.0".to_string()]);
        // Rollback returns to 1.4.0; the 1.5.0 files are preserved.
        assert_eq!(rollback(&s, proj.path(), "rossy-day", "0.2.9").unwrap(), "1.4.0");
        assert_eq!(CollectionLock::load(proj.path()).unwrap().libraries["rossy-day"].version, "1.4.0");
        assert!(proj.path().join(INSTALL_DIR).join("rossy-day/1.5.0").is_dir());
    }

    #[test]
    fn beta_cli_satisfies_compat_range() {
        let (_sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        let proj = tempfile::tempdir().unwrap();
        install(&s, proj.path(), "rossy-day", None, None, false, "0.3.1-beta.1").unwrap();
    }

    #[test]
    fn compat_mismatch_is_refused() {
        let (_sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        let proj = tempfile::tempdir().unwrap();
        let err = install(&s, proj.path(), "rossy-day", None, None, false, "0.1.0").unwrap_err().to_string();
        assert!(err.contains("requires Newbaru"), "{err}");
        assert!(!proj.path().join(COLLECTION_LOCK).exists(), "failed install must not write a lock");
    }

    #[test]
    fn cross_library_resource_dependency_installs_only_what_is_needed() {
        let (_sd, s) = store();
        // base-ui: two resources.
        let base = tempfile::tempdir().unwrap();
        write(base.path(), "a.js", "a");
        write(base.path(), "b.js", "b");
        write(base.path(), LIBRARY_MANIFEST, &serde_json::json!({
            "name": "base-ui", "version": "1.2.0", "resources": [
              { "name": "btn", "kind": "component", "version": "1.0.0", "entry": "a.js" },
              { "name": "tooltip", "kind": "component", "version": "1.0.0", "entry": "b.js" } ]}).to_string());
        s.publish(base.path()).unwrap();
        let app = tempfile::tempdir().unwrap();
        write(app.path(), "x.js", "x");
        write(app.path(), LIBRARY_MANIFEST, &serde_json::json!({
            "name": "shop-ui", "version": "1.0.0", "dependencies": {"base-ui": "^1.0.0"}, "resources": [
              { "name": "buy", "kind": "component", "version": "1.0.0", "entry": "x.js", "depends": {"base-ui/btn": "^1"} } ]}).to_string());
        s.publish(app.path()).unwrap();
        let proj = tempfile::tempdir().unwrap();
        install(&s, proj.path(), "shop-ui", None, None, false, "0.2.9").unwrap();
        let l = CollectionLock::load(proj.path()).unwrap();
        assert_eq!(l.libraries["base-ui"].resources, vec!["btn".to_string()]);
        assert!(!l.libraries["base-ui"].direct);
        assert!(!proj.path().join(INSTALL_DIR).join("base-ui/1.2.0/tooltip").exists());
    }

    #[test]
    fn conflicting_ranges_give_a_named_diagnostic() {
        let (_sd, s) = store();
        for v in ["1.0.0", "2.0.0"] {
            let d = tempfile::tempdir().unwrap();
            write(d.path(), "a.js", "a");
            write(d.path(), LIBRARY_MANIFEST, &serde_json::json!({"name":"core","version":v,"resources":[{"name":"a","kind":"k","version":v,"entry":"a.js"}]}).to_string());
            s.publish(d.path()).unwrap();
        }
        for (n, r) in [("one", "^1"), ("two", "^2")] {
            let d = tempfile::tempdir().unwrap();
            write(d.path(), "a.js", n);
            write(d.path(), LIBRARY_MANIFEST, &serde_json::json!({"name":n,"version":"1.0.0","dependencies":{"core":r},"resources":[{"name":"a","kind":"k","version":"1.0.0","entry":"a.js"}]}).to_string());
            s.publish(d.path()).unwrap();
        }
        let proj = tempfile::tempdir().unwrap();
        install(&s, proj.path(), "one", None, None, false, "0.2.9").unwrap();
        let err = install(&s, proj.path(), "two", None, None, false, "0.2.9").unwrap_err().to_string();
        assert!(err.contains("core") && err.contains("one@1.0.0") && err.contains("two@1.0.0"), "{err}");
    }

    #[test]
    fn tampered_release_is_detected() {
        let (sd, s) = store();
        s.publish(rossy("1.4.0", "<nav/>", "1.2.0").path()).unwrap();
        let p = sd.path().join("releases/rossy-day/1.4.0.json");
        let t = fs::read_to_string(&p).unwrap().replace("\"1.2.0\"", "\"9.9.9\"");
        fs::write(&p, t).unwrap();
        assert!(s.release("rossy-day", "1.4.0").unwrap_err().to_string().contains("modified"));
    }
}

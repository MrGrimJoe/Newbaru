use anyhow::{bail, Context, Result};
use std::path::Path;

use crate::manifest::Manifest;
use crate::project_layout::ProjectLayout;
use crate::project_server;
use crate::project_state::ProjectState;

/// `nbaru run` — launches the current project's Newbaru server directly
/// (never via npm/npx), using the port baked into this project at
/// create/install time (see patch.rs + project_state.rs) rather than
/// negotiating a fresh one on every invocation — the port is patched into
/// this project's own node_modules/cdrca copy once, not per-run.
///
/// Two servers, chosen by the project:
///   * a project whose newbaru.json has `html` or `pages` owns its page — the
///     project server (project_server.rs) serves it, compiles `.rz` files
///     as the browser asks for them, and needs nothing but Node;
///   * any other project keeps the original preview server, unchanged.
pub fn run(project_root: &Path) -> Result<()> {
    let manifest = Manifest::load(&project_root.join("newbaru.json")).context("loading newbaru.json")?;
    if !manifest.entry_exists(project_root) {
        bail!(
            "manifest 'entry' field points to '{}' which does not exist in this project",
            manifest.entry
        );
    }

    let state = ProjectState::load_or_default(project_root)?;
    let port = state.port.context(
        "no port assigned to this project yet — run 'nbaru create app' or 'nbaru install newbaru' first",
    )?;

    // Stage the browser-side libraries the project's `load`/`@useLib` lines name.
    // This used to happen only at create/install time, so adding a `load` line to
    // an existing project and running it left the page without the library
    // (`NEWBARU is not defined`, with no message). Idempotent, so safe on every run.
    let (quark_frontend_outcome, generic_frontend_outcome, generic_frontend_results) =
        crate::plugin_frontend_patch::scan_and_patch_plugin_frontends(project_root)?;
    crate::quark_patch::report_quark_frontend_outcome(&quark_frontend_outcome);
    crate::commands::create::report_generic_frontend_results(&generic_frontend_outcome, &generic_frontend_results);

    let layout = ProjectLayout::load(project_root)?;
    if layout.owns_page() {
        layout.validate(project_root)?;
        let server = project_server::install(project_root)?;
        println!("NEWBARU_PORT={port}");
        for page in &layout.pages {
            println!("  {}  ->  {}", page.url, page.html);
        }
        // The project server reads its port from the environment directly, so
        // the per-project port patch (which only the preview server needs)
        // doesn't matter here.
        let status = std::process::Command::new("node")
            .arg(&server)
            .env("NEWBARU_PORT", port.to_string())
            .env("NEWBARU_PROJECT", project_root)
            .current_dir(project_root)
            .status();
        return match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => bail!("Newbaru process exited with status {s}"),
            Err(e) => bail!("failed to launch Newbaru server ({e})"),
        };
    }

    if !state.port_patch_applied {
        eprintln!(
            "warning: this project's local Newbaru copy was not successfully patched for \
             per-project ports (see the warning from when it was installed) — NEWBARU_PORT below \
             will likely be ignored and it will bind its hardcoded default (3000) instead."
        );
    }

    let newbaru_entry = project_root.join("node_modules/cdrca/index.js");
    if !newbaru_entry.is_file() {
        bail!(
            "Newbaru runtime not found at {} — run 'nbaru create app' or 'nbaru install newbaru' first",
            newbaru_entry.display()
        );
    }

    println!("NEWBARU_PORT={port}");

    let status = std::process::Command::new("node")
        .arg(&newbaru_entry)
        .env("NEWBARU_PORT", port.to_string())
        .current_dir(project_root)
        .status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => bail!("Newbaru process exited with status {s}"),
        Err(e) => bail!("failed to launch Newbaru server ({e})"),
    }
}

mod auth;
mod collection;
mod newbaru_bundle;
mod commands;
mod fulltranspiler_patch;
mod js_block_semicolon_patch;
mod library_stage;
mod lockfile;
mod manifest;
mod ba;
mod npm;
mod package_stage;
mod parser_spacing_patch;
mod patch;
mod plugin_frontend_patch;
mod plugin_stage;
mod project_layout;
mod project_server;
mod project_state;
mod quark_libscan;
mod quark_patch;
mod registry;
mod resolve;
mod store;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "nbaru", version, about = "CLI, package manager, and build tool for Newbaru")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Log in through the website (token is stored in Windows Credential Manager)
    Login,
    /// Log out and clear the stored token
    Logout,
    /// Search the registry
    Search { query: String },
    /// Show package details (permissions/uses prominently shown for plugins)
    Info { package: String },
    /// Install a package: nbaru install <name>[@version]
    Install { spec: String },
    /// Update one package, or all installed packages if none given
    Update { package: Option<String> },
    /// Remove an installed package
    Remove { package: String },
    /// List installed packages
    List {
        /// Print machine-readable JSON instead of plain text
        #[arg(long)]
        json: bool,
    },
    /// Show installed vs. latest available versions
    Outdated {
        /// Print machine-readable JSON instead of plain text
        #[arg(long)]
        json: bool,
    },
    /// Validate newbaru.json, pack the project and publish a new release
    Publish,
    /// Show or bump this project's version: nbaru version [patch|minor|major|x.y.z]
    Version { bump: Option<String> },
    /// Hide a published version from new installs: nbaru yank <name>@<version> [--undo]
    Yank {
        spec: String,
        #[arg(long)]
        undo: bool,
    },
    /// Warn people installing a version: nbaru deprecate <name>@<version> "message" ("" clears it)
    Deprecate { spec: String, message: String },
    /// Scaffold a new project
    Create {
        #[command(subcommand)]
        what: CreateTarget,
    },
    /// Build the current project into a distributable .exe (apps only)
    Build {
        #[command(subcommand)]
        what: BuildTarget,
    },
    /// Launch the current project's Newbaru server on an OS-assigned port
    Run,
    /// Diagnose your local Newbaru environment: toolchain, login, registry
    /// reachability, local package store health, and VS Code setup
    Doctor,
    /// Package the current project (or a named installed plugin/library/
    /// package) into a distributable .ba archive
    Pack {
        /// Output path (default: <name>-<version>.ba in the project root)
        #[arg(long)]
        out: Option<String>,
    },
    /// Export a plugin/library/package to .ba. With no name, exports
    /// everything this project has (its own package plus every staged
    /// plugin/library/package) automatically, into ./exports/
    Export {
        /// Name of the specific plugin/library/package to export. Omit to
        /// export everything.
        name: Option<String>,
        /// Output path: a directory for "everything", or the exact file
        /// path when a name is given (default: <name>-<version>.ba in
        /// the project root)
        #[arg(long)]
        out: Option<String>,
    },
    /// Library collections: validate, release, install, update, roll back
    /// (see docs/RESOURCE-SPEC.md)
    Library {
        #[command(subcommand)]
        what: LibraryCmd,
    },
    /// Compile a custom grammar-plugin workspace (see PLUGIN-DEVELOPMENT
    /// docs) into a shippable grammar package, or scaffold a new workspace
    Compile {
        #[command(subcommand)]
        what: CompileTarget,
    },
}

#[derive(Subcommand)]
enum LibraryCmd {
    /// Check newbaru-library.json and the files it names; reports every problem
    Validate,
    /// Publish the current directory as an immutable library release (local store)
    Release,
    /// Release locally, then upload this library to the registry
    Publish,
    /// Install a library, or only some of its resources: nbaru library install <n>[@range] [--resource r]...
    Install {
        spec: String,
        /// Install only this resource (and what it depends on). Repeatable.
        #[arg(long = "resource")]
        resources: Vec<String>,
    },
    /// Move an installed library to the newest release matching its range
    Update { name: String },
    /// Return an installed library to the version it had before its last change
    Rollback { name: String },
    /// List installed libraries and their resources
    List,
}

#[derive(Subcommand)]
enum CompileTarget {
    /// Validate and package everything added in a grammar workspace
    /// (default location: ./grammar-workspace) into dist/<name>.grammar.json
    Custom {
        /// Workspace directory (default: ./grammar-workspace)
        #[arg(long)]
        workspace: Option<String>,
        /// Scaffold a fresh workspace for a new plugin instead of compiling
        #[arg(long)]
        init: Option<String>,
    },
}

#[derive(Subcommand)]
enum CreateTarget {
    /// Scaffold a full Newbaru app project
    App { name: String },
    /// Scaffold a new transpiler plugin package
    Plugin {
        name: String,
        /// Also scaffold a stub opt-in library bundle under this name
        /// (e.g. --library icons scaffolds <name>-icons.js and a matching
        /// `libraries` manifest entry) — see docs/PLUGIN-LIBRARIES.md.
        #[arg(long)]
        library: Option<String>,
    },
}

#[derive(Subcommand)]
enum BuildTarget {
    /// Package the current project into a distributable Windows .exe via Tauri
    App,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        Command::Login => commands::login::run()?,
        Command::Logout => commands::login::logout()?,
        Command::Search { query } => commands::misc::search(&query).await?,
        Command::Info { package } => {
            if package.ends_with(".ba") {
                commands::pack::inspect(std::path::Path::new(&package))?
            } else {
                commands::misc::info(&package).await?
            }
        }
        Command::Install { spec } => commands::install::run(&spec, &cwd).await?,
        Command::Update { package } => commands::misc::update(&cwd, package.as_deref()).await?,
        Command::Remove { package } => commands::misc::remove(&cwd, &package)?,
        Command::List { json } => commands::misc::list(json)?,
        Command::Outdated { json } => commands::misc::outdated(&cwd, json).await?,
        Command::Publish => commands::publish::run(&cwd).await?,
        Command::Version { bump } => commands::release::version(&cwd, bump.as_deref())?,
        Command::Yank { spec, undo } => {
            commands::release::manage(&spec, serde_json::json!({ "yanked": !undo })).await?
        }
        Command::Deprecate { spec, message } => {
            commands::release::manage(&spec, serde_json::json!({ "deprecated": message })).await?
        }
        Command::Create { what } => match what {
            CreateTarget::App { name } => commands::create::run(&name)?,
            CreateTarget::Plugin { name, library } => {
                commands::create::run_plugin(&name, library.as_deref())?
            }
        },
        Command::Build { what } => match what {
            BuildTarget::App => commands::build::run(&cwd)?,
        },
        Command::Run => commands::run::run(&cwd)?,
        Command::Doctor => commands::doctor::run(&cwd).await?,
        Command::Pack { out } => commands::pack::run(&cwd, out.as_deref())?,
        Command::Export { name, out } => match name {
            Some(n) => commands::export::run_named(&cwd, &n, out.as_deref())?,
            None => commands::export::run_all(&cwd, out.as_deref())?,
        },
        Command::Library { what } => match what {
            LibraryCmd::Validate => commands::library::validate(&cwd)?,
            LibraryCmd::Release => commands::library::release(&cwd)?,
            LibraryCmd::Publish => commands::library::publish(&cwd).await?,
            LibraryCmd::Install { spec, resources } => commands::library::install(&cwd, &spec, &resources, false).await?,
            LibraryCmd::Update { name } => commands::library::install(&cwd, &name, &[], true).await?,
            LibraryCmd::Rollback { name } => commands::library::rollback(&cwd, &name)?,
            LibraryCmd::List => commands::library::list(&cwd)?,
        },
        Command::Compile { what } => match what {
            CompileTarget::Custom { workspace, init } => match init {
                Some(plugin_name) => {
                    commands::compile::init(&cwd, &plugin_name, workspace.as_deref())?
                }
                None => commands::compile::run(&cwd, workspace.as_deref())?,
            },
        },
    }

    Ok(())
}

# Newbaru (beta)

> **Beta.** Expect bugs and breaking changes.

A small declarative language for building web apps and interactive pages,
plus the tooling around it: a CLI (`nbaru`), a package manager, installers
for Windows and Linux, and a VS Code extension.

You write short, one-line statements in `.rz` files that decorate the HTML
you already have, instead of hand-writing the same boilerplate each time:

```
require quark, newbaru-reactive-state, ember

state count = 0
@inc    click => count += 1
@label  bind.text = count
@card   fx slide-up smooth duration=600ms
@topNav navbar glass sticky
```

> **Credit: what comes from CDRCA.** Newbaru grew out of **CDRCA**, an
> animation-scripting language by Muhammad Ayyan
> ([ISLAH-org/CDRCA](https://github.com/ISLAH-org/CDRCA)). The only thing
> Newbaru uses from the original is its **compiler** — the tokenizer, parser,
> transpiler and preview server, published on npm as `cdrca`. Each project
> installs that package (or, when the published one lacks the plugin-hook
> system Newbaru's plugins need, this repo's own bundled, patched copy under
> `cli/src/templates/newbaru-runtime/`) into its own `node_modules/cdrca`. Full
> credit for that starting point goes to Muhammad Ayyan. Everything else is
> new and maintained by MrMIB: the CLI and package manager, the v2 grammar,
> Quark, reactive state, Ember, Campfire, the installers and the VS Code
> extension. The two languages are not compatible or interchangeable, and the
> original CDRCA's docs do not describe Newbaru's syntax.

## What's in the box

Newbaru ships six plugins, all bundled into every project; a `.rz` file
turns on the ones it uses with `require`. They run in the compiler's plugin
sandbox and declare what they need in `newbaru.json` (see
[docs/PLUGIN-PERMISSIONS.md](./docs/PLUGIN-PERMISSIONS.md)).

| Plugin | Origin | What it does |
|---|---|---|
| **grammar** | MrMIB | The one statement grammar every other plugin speaks: `@id word [flags] [opt=value]`, `@id event => action`, `state x = 0`, `require`, `load`, `import`. Rewrites that one grammar for the other plugins, reports mistakes with a real line and column, and rejects old hand-written legacy syntax with a compile error. See [docs/SYNTAX.md](./docs/SYNTAX.md). |
| **quark** | MrMIB | Prebuilt UI components applied in one line instead of hand-written markup and CSS: navbar, sidebar, tabs, breadcrumb, pagination; card, badge, avatar, alert, callout; button, input, textarea, select, checkbox, radio, toggle, form; modal, dropdown, tooltip, popover, toast, accordion; progress, loader, skeleton. Design families (`quark.family = soft`) restyle everything at once. [Reference](./docs/guides/QUARK-SYNTAX.md). |
| **newbaru-reactive-state** | MrMIB | Reactive state and DOM binding with no virtual DOM and no framework: `state`, `computed`, watchers, collections, one- and two-way bindings (`bind.text`, `bind.*`), events, async state, `store` (state that survives reloads, `persist=local`) and `query` (a loading/data/error fetch wrapper with caching and refetch). [Docs](./docs/REACTIVE-STATE.md). |
| **ember** | MrMIB | Motion on ordinary page elements. Presets `bounce`, `shake`, `fadeIn`, `fadeOut`, `slideUp`, `slideDown`, `spin`, `pulse`; easings `linear`, `smooth`, `back`, `elastic`, `bounce`; `stagger` and `chain` sequences; installable preset packs. [Docs](./plugins/ember/README.md). |
| **campfire** | MrMIB | Branching dialogue and visual-novel-style scenes: `speaker`, typewriter-timed `say` lines, and `choice` blocks whose options send signals that branch the story. [Docs](./plugins/campfire/README.md). |
| **animations** | CDRCA (original) | The original CDRCA scene grammar — `object`, `action`, `prop`, `scene.background` — for 3D scenes drawn with three.js, plus `backdrop`, which puts an animated canvas behind the page or an element. This is Ayyan's feature, lifted into a plugin; the built-in props (`BouncingSphere`, `RotatingCube`, ...) are documented in his repo. [Syntax guide](./docs/guides/ANIMATIONS-SYNTAX.md). |

Outside the compiler there is one companion project:
**[pythonmaster](https://github.com/MrGrimJoe/pythonmaster)** adds a
`pythonapi` statement (a typed `fetch()` wrapper for your routes) and a
separate CLI that scaffolds, runs and deploys a real Python/FastAPI backend
next to your Newbaru app.

Package types: a `newbaru.json` manifest declares one of `app`, `plugin`,
`library` (an optional bundle for a plugin, opted into with `load`) or
`package` (a reusable `.rz` source library). `nbaru pack` turns any of them
into a single-file `.ba` ("Barusu's Authority") archive you can hand to someone
and install with `nbaru install ./thing.ba`, no registry required. See
[docs/PLUGIN-LIBRARIES.md](./docs/PLUGIN-LIBRARIES.md) and
[docs/MANIFEST-SPEC.md](./docs/MANIFEST-SPEC.md).

## What's in here

- **`cli/`** — the `nbaru` CLI: a fully custom, GitHub-backed package
  manager (search/install/publish/update packages, plugins, and apps),
  plus project scaffolding and a Tauri-based build pipeline that turns a
  Newbaru project into a distributable Windows `.exe`.
- **`plugins/`** — the source, tests and examples of the Ember, Campfire and
  `newbaru-reactive-state` plugins (Quark and the grammar plugin live in the
  CLI's bundled runtime).
- **`extension/`** — a VS Code extension: syntax highlighting, a
  "Create New Project" command, and a run button. Bundled into the
  installer below rather than published to the Marketplace separately —
  **don't look for this on the VS Code Marketplace, it isn't there.**
- **`installer/`** — two separate installers, built by two separate CI
  jobs: a Windows installer (Inno Setup, `newbaru-installer.iss`) that
  bundles the CLI, a silent Rust toolchain install (so `nbaru build
  app` works immediately, zero extra setup), the Newbaru branding/icons,
  and optionally the VS Code extension; and the Linux installers:
  native `.deb` and `.rpm` packages (`installer/linux/nfpm.yaml`) plus a
  per-user tarball with `installer/linux/install.sh`, all built by
  `.github/workflows/linux-installer.yml`. Every installer carries the
  Newbaru logo (see [Install](#install)), and
  `.github/workflows/installers.yml` builds them all in one run into a
  single `newbaru-installers-all` artifact. See
  [Platform support](#platform-support) below for what differs between
  the two.
- **`docs/`** — architecture, manifest spec, CLI reference, plugin
  security model, licensing notes, and contributor notes. See
  [Documentation](#documentation) below.

## Platform support

**Windows and Linux**, both built and released by CI (the Linux
packages by `.github/workflows/linux-installer.yml`, which installs and
removes every package in a clean container before publishing anything).
The CLI's own commands — `create`, `install`, `run`,
`publish`, `doctor` — work the same way on both. A few things genuinely
differ by platform, not as oversights but as real, documented scope
decisions:

- **`nbaru build app` (packaging a project into a distributable app via
  Tauri) is Windows-only.** This is the one deliberately Windows-only
  piece of functionality, not a build limitation — see
  [docs/ARCHITECTURE.md#building-on-linux-and-what-actually-ships-there](./docs/ARCHITECTURE.md#building-on-linux-and-what-actually-ships-there).
- **`nbaru login`'s token storage differs.** On Windows it's the real
  Windows Credential Manager (`cli/src/auth.rs`). On Linux — including
  the actual shipped release binary, not just local dev builds — it
  falls back to a plaintext file under your XDG config dir, since that
  fallback is compiled in for any non-Windows target. This only affects
  `nbaru login`/`nbaru publish`; every other command needs no token.
- **PATH setup differs by installer**, matching each platform's
  convention: the Windows installer writes the Windows-specific
  `HKCU\Environment` registry key; the Linux installer
  (`installer/linux/install.sh`) appends an `export PATH=...` line to
  your shell rc file (`.bashrc`/`.zshrc`/`.profile`) instead.
- **The Windows installer bundles a silent Rust toolchain install**
  (so `nbaru build app` works immediately with zero setup); the Linux
  installer doesn't, since there's nothing on Linux that currently
  needs a local Rust toolchain to work right away.

See [docs/CONTRIBUTING.md#building-locally](./docs/CONTRIBUTING.md#building-locally)
for building either installer from source, including on a platform
other than the one you're targeting.

## Install

**Option A — download an installer** (recommended): grab the latest
release for your platform from this repo's
[Releases](../../releases) page.

- **Windows:** `newbaru-installer.exe` — the installer itself wears the
  Newbaru logo (file icon and wizard banner). It installs the `nbaru` CLI to
  PATH, silently sets up a Rust toolchain, registers Newbaru's own icon
  for `.rz` files in Explorer, and — if VS Code is detected on your
  machine — offers to install the VS Code extension too (you can still
  opt in manually later if VS Code isn't installed yet).
- **Linux:** pick one from the Releases page.
  - **`.deb`** (Debian, Ubuntu): `sudo apt install ./newbaru_<version>-1_amd64.deb`
  - **`.rpm`** (Fedora): `sudo dnf install ./newbaru-<version>-1.x86_64.rpm`

    Both install `nbaru` to `/usr/bin` and are upgraded and removed by
    your package manager. They also install the Newbaru logo: a "Newbaru"
    entry in your applications menu and the icon for `.rz` files. They
    can't ask questions, so the VS Code extension is left at
    `/usr/share/newbaru/newbaru-extension.vsix`; install it with
    `code --install-extension` on that path.
  - **`newbaru-installer-linux.tar.gz`** — no root needed: extract it and
    run `./install.sh`. Puts `nbaru` on PATH (`~/.local/bin` by default,
    adding it to your shell rc file if it isn't there already), installs
    the same logo and menu entry under `~/.local/share`, and, if `code`
    is on PATH, offers to install the VS Code extension.

  All three need **glibc 2.35 or newer** (Ubuntu 22.04+, Debian 12+,
  Fedora 36+). RHEL/Rocky/Alma 9, Ubuntu 20.04 and Debian 11 are not
  supported; the packages refuse to install there rather than fail to
  start. `SHA256SUMS` on the release lists a checksum for every file
  (Windows and Linux together). The same files are also one download in
  the `newbaru-installers-all` artifact of the "All installers" workflow run.
  See [Platform support](#platform-support) above for what's different
  from the Windows installer.

**Option B — install via npm:** `npm install -g newbaru` works on both
platforms — it downloads the same prebuilt binary from the same
release. See [npm/README.md](./npm/README.md).

**Option C — build from source:** see
[docs/CONTRIBUTING.md](./docs/CONTRIBUTING.md#building-locally).

## Quick start

```
nbaru create app my-first-project
cd my-first-project
nbaru run              # launches it directly
nbaru build app         # packages it into a distributable .exe
```

Or from VS Code: `Ctrl+Shift+P` → **Newbaru: Create New Project** (folder
picker, then a name prompt — this path is independent of the terminal
one above), then use the ▶ run button in the editor toolbar on any
`.rz` file.

**New to this tooling?** [docs/guides/](./docs/guides/) is a tutorial
path — CLI walkthrough, the `animations` scene/prop/action syntax, the
`quark` `@directive` syntax and component reference, and how to build
your own plugin or library — kept separate from the internals docs linked
below.

## CLI commands, at a glance

Full details, flags, and examples for every command are in
[docs/CLI-COMMANDS.md](./docs/CLI-COMMANDS.md) — this is just a map so
you know what exists.

| Command | What it does |
|---|---|
| `nbaru login` / `nbaru logout` | GitHub OAuth login to the registry; clears the stored token. |
| `nbaru search <query>` | Searches the registry for packages/plugins/apps. |
| `nbaru info <package>` | Shows manifest details for a registry package. |
| `nbaru install <package>[@version]` | Installs a package, plugin, or library from the registry (or `nbaru` itself via npm — see [Install](#install) above). |
| `nbaru update [package]` | Updates one package, or everything in the lockfile. |
| `nbaru remove <package>` | Removes a package from the local store and lockfile. |
| `nbaru list` | Lists everything installed in the local package store. |
| `nbaru outdated` | Compares your lockfile against the registry's latest versions. |
| `nbaru publish` | Validates and publishes the current project's package to the registry. |
| `nbaru create app <name>` | Scaffolds a new Newbaru app project, end to end. |
| `nbaru create plugin <name> [--library <libraryName>]` | Scaffolds a new transpiler plugin package, optionally with a starter [`@useLib`](./docs/PLUGIN-LIBRARIES.md) bundle. |
| `nbaru run` | Runs the current project's Newbaru server directly. |
| `nbaru build app` | Packages the current project into a distributable Windows `.exe`. |
| `nbaru doctor` | Diagnoses your local toolchain, login, registry, and store setup. |

## VS Code extension, at a glance

Full details in [extension/README.md](./extension/README.md).

- **Syntax highlighting** for `.rz` files.
- **`Newbaru: Create New Project`** command (Command Palette) — folder
  picker, name prompt, scaffolds via the CLI, opens the result.
- **Run button** (▶) in the editor toolbar for any open `.rz` file —
  runs the project, health-checks the port, opens a live preview panel
  beside your editor. A stop button (■) tears it down.
- Requires the `nbaru` CLI already on PATH, and only activates inside an
  actual Newbaru project or when a `.rz` file is open.
- Optional **Newbaru Icons** file icon theme for branded `.rz` icons in
  the Explorer — opt-in via *Preferences: File Icon Theme*, since it
  replaces rather than layers onto your existing icon theme.
- Not on the VS Code Marketplace — install it via the main installer, or
  package it yourself from `extension/` (see its README).

## What to expect (project status)

This is a working but early-stage tooling project, with a few things
worth knowing before you dig in:

- **The registry OAuth contract is unconfirmed.** `nbaru login`'s exact
  callback param names/shape are documented as an assumption pending
  sign-off from whoever maintains the registry site — see
  `cli/OAUTH-CONTRACT-TODO.md`.
- **No server-ready signal from Newbaru itself yet.** `nbaru run`'s
  Tauri build config and the VS Code run button both currently poll the
  port until it accepts a connection, rather than waiting for a real
  "ready" event — see
  [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md#the-remaining-open-gap-server-ready-signaling).
- **`.rz` files get a real icon in Explorer, and now an optional
  branded one in VS Code too**, via the extension's opt-in **Newbaru
  Icons** file icon theme — see
  [extension/README.md#file-icons](./extension/README.md#file-icons)
  for why it's a separate theme you switch to rather than something
  blended into your existing one.
- **The manifest-level plugin permission model (`uses`) and Newbaru's
  in-DSL plugin syntax haven't been fully reconciled** — see
  [docs/PLUGIN-PERMISSIONS.md](./docs/PLUGIN-PERMISSIONS.md).
- **Quark (the built-in UI component directive layer) works out of the
  box** — `nbaru create app` / `nbaru install newbaru` automatically falls
  back to this CLI's own bundled, fixed copy of Newbaru whenever the
  published npm package is missing the plugin-hook system Quark depends
  on (verified directly: the published package doesn't have it yet).
  See [docs/QUARK.md](./docs/QUARK.md) and
  [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md#bundled-newbaru-runtime-fallback)
  for the full story, including one real bug this bundled copy also
  fixes in Newbaru itself (not just Quark).

None of these block normal use of `nbaru create app` / `run` / `build
app` day to day — they're the honest list of what's still settling. Run
`nbaru doctor` any time to check your own setup against the things that
can actually go wrong locally (toolchain, login, registry reachability,
local store health).

## Documentation

- **[docs/guides/](./docs/guides/) — tutorials and syntax references,
  start here.** CLI walkthrough, the `animations` and `quark` plugins'
  full syntax, and how to build your own plugin or library.
- [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) — how the CLI, registry
  API, local package store, and installer fit together; the GitHub-backed
  install model; the local port-patching mechanism and why it exists.
- [docs/MANIFEST-SPEC.md](./docs/MANIFEST-SPEC.md) — the full
  `newbaru.json` contract, every field explained.
- [docs/CLI-COMMANDS.md](./docs/CLI-COMMANDS.md) — every `nbaru`
  subcommand, with examples.
- [docs/PLUGIN-PERMISSIONS.md](./docs/PLUGIN-PERMISSIONS.md) — the
  permissions/`uses` model for plugin-type packages.
- [docs/QUARK.md](./docs/QUARK.md) — the built-in `@directive` UI component layer:
  the registry/token mechanics and how it's wired in (verified working
  end-to-end against a real Newbaru transpile — see its Status section).
  For the syntax itself and the full component reference, see
  [docs/guides/QUARK-SYNTAX.md](./docs/guides/QUARK-SYNTAX.md) instead.
- [docs/PLUGIN-LIBRARIES.md](./docs/PLUGIN-LIBRARIES.md) — the
  `@useLib` directive: how a `.rz` file opts into a plugin's optional
  library bundles, and how a `type: "library"` package can extend a
  plugin it wasn't published with.
- [docs/REACTIVE-STATE.md](./docs/REACTIVE-STATE.md) — the
  `newbaru-reactive-state` plugin's syntax and internals, plus the real
  bugs in Newbaru's own transpiler this repo found (and patched around)
  while building it.
- [docs/LICENSING.md](./docs/LICENSING.md) — this repo's license status,
  and a note on IOSLF, a broader license framework separately published
  by CDRCA's creator.
- [docs/CONTRIBUTING.md](./docs/CONTRIBUTING.md) — building from source,
  repo layout, open items.
- [extension/README.md](./extension/README.md) — what the VS Code
  extension does and its requirements.

## License

Licensed under the **MrMIB License v1.0** — see
[LICENSE.md](./LICENSE.md) for the full text. Short version: free to use
and run, including commercially, with credit to MrMIB; no forking or
derivative works without explicit permission; the software itself can't
be resold or repackaged. This covers the tooling in this repo only — the original CDRCA
compiler that Newbaru builds on is licensed separately, on its own terms, in
[Ayyan's repo](https://github.com/ISLAH-org/CDRCA). See also
[docs/LICENSING.md](./docs/LICENSING.md) for that distinction and a note
on IOSLF, a broader license framework separately published by CDRCA's
creator.

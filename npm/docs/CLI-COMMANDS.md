# CLI Command Reference

All commands are run as `newbaru <command> [args]`. Run `nbaru --version`
to confirm the CLI is installed and on PATH.

> **`newbaru docs [topic]`** (npm install only) isn't listed below — it's
> not a real subcommand of this binary, it's an `npm/bin/newbaru.js`
> wrapper convenience that prints a guide bundled inside the npm package
> (`npm/docs/`, synced from this folder by `tools/sync-npm-docs.js`),
> intercepted before the binary is ever spawned. It doesn't exist if you
> installed via the Windows installer or Linux installer script. See
> [npm/docs/README.md](../npm/docs/README.md).

## `nbaru login`

Logs in via GitHub OAuth. Opens your browser to the registry's login
flow, then a local ephemeral-port callback listener receives the token.
Protected against token injection with a per-attempt random `state` value
— the callback is rejected if `state` doesn't match exactly.

```
nbaru login
```

Token is stored via Windows Credential Manager, not a plaintext file. See
[ARCHITECTURE.md](./ARCHITECTURE.md#authentication) for the full flow.

## `nbaru logout`

Clears the stored token.

```
nbaru logout
```

## `nbaru search <query>`

Searches the registry.

```
nbaru search animation
```

## `nbaru info <package>`

Shows manifest details for a package. For `type: "plugin"` packages,
permissions and `uses` hooks are printed prominently.

```
nbaru info calculastic
```

Also accepts a local `.ba` file path directly, reading just its
manifest without extracting anything — useful for checking what's inside
a package someone sent you before installing it:

```
nbaru info ./mathcore-3.1.0.ba
```

## `nbaru install <package>[@version]`

Resolves via the registry, downloads the release asset directly from
GitHub (never via npm), verifies its checksum, extracts it into the
local package store, and updates the project's `newbaru-lock.json`. For
plugin packages, shows the permission confirmation prompt first — see
[PLUGIN-PERMISSIONS.md](./PLUGIN-PERMISSIONS.md). Then, depending on
`type`:

- **`"plugin"`** — stages the entry file into `Plugins/<name>/plugin.js`
  (plus any declared `libraries` bundles alongside it) and adds it to
  `plugins.json`, so its hooks are actually active immediately.
- **`"package"`** — stages its `.rz` source tree into
  `newbaru_packages/<name>/` in this project.
- **`"library"`** — stages its bundle and adds it to `libraries.json`,
  the index `@useLib`/`providesFor` resolution reads from.

Every install also re-scans this project's `.rz` source for `@useLib`
directives and re-patches `Front-end/index.html` accordingly — installing
a library package or a plugin with its own bundled libraries can resolve
a reference that was previously unresolved. See
[ARCHITECTURE.md](./ARCHITECTURE.md#making-any-plugin-actually-work-four-bugs-beyond-quark-itself)
and [PLUGIN-LIBRARIES.md](./PLUGIN-LIBRARIES.md) — this staging step
used to be missing entirely for every one of these three types.

```
nbaru install mathcore
nbaru install mathcore@3.1.0
```

**Special case:** `nbaru install newbaru` (i.e. the language runtime
itself, not an ecosystem package) doesn't go through the registry at
all — the runtime is a real npm package, so this installs/updates it via
npm directly into the current project, re-applies the port patch (see
[ARCHITECTURE.md](./ARCHITECTURE.md#port-patching)), re-stages Quark,
the built-in UI directive plugin (see
[ARCHITECTURE.md](./ARCHITECTURE.md#quark-ui-directive-patching) and
[QUARK.md](./QUARK.md)), and re-applies the three patches every plugin
(built-in or ecosystem) depends on (see
[ARCHITECTURE.md](./ARCHITECTURE.md#making-any-plugin-actually-work-four-bugs-beyond-quark-itself)).

```
nbaru install newbaru@latest
```

**Local files:** `nbaru install <path>.ba` (or a plain `<path>.tar.gz`)
installs directly from a file on disk instead of resolving through the
registry — no login, no network. Its manifest is read from inside the
archive, staged exactly like a registry install (same plugin/library/package
staging rules above), and recorded in `newbaru-lock.json` with `resolved` set
to `local:<path>` rather than a registry URL, so the lockfile still shows
honestly where it came from. This is the other half of `nbaru pack`/`newbaru
export`: what one project packages, another can install right away, with
no publish step in between.

```
nbaru install ./mathcore-3.1.0.ba
```

## `nbaru update [package]`

Updates one package, or every package in the current project's lockfile
if no name is given.

```
nbaru update
nbaru update mathcore
```

## `nbaru remove <package>`

Removes a package from the local store and the project's lockfile.

```
nbaru remove mathcore
```

## `nbaru list`

Lists every package installed in the local store (`%LOCALAPPDATA%\Newbaru\store\`).

```
nbaru list
```

Add `--json` for machine-readable output (e.g. for scripting or editor
integrations):

```
nbaru list --json
```

## `nbaru outdated`

Compares the current project's lockfile against the registry's latest
versions.

```
nbaru outdated
```

Add `--json` for machine-readable output:

```
nbaru outdated --json
```

## `nbaru publish`

Validates the current project's `newbaru.json` (required fields, valid
semver, `entry` file actually exists) and, if valid, POSTs a new release
to the registry using the stored login token. Requires `nbaru login`
first.

```
nbaru publish
```

Publishing only sends the manifest — the registry expects the actual
release asset (a `.ba`, see below) to already be attached to a GitHub
release at the URL the manifest points to. `nbaru publish` does not build
or upload that file for you; run `nbaru pack` first and attach its output
to the release yourself.

## `nbaru pack [--out <path>]`

Packages the current project into a single `.ba` archive — the file
`nbaru install <name>` downloads from a GitHub release, and also a
complete, self-contained package you can hand to someone directly without
touching the registry at all. Under the hood it's a gzip'd tar with one
extra entry at the front (`.ba-meta.json` — the manifest plus a
self-verifying checksum of everything after it), so `nbaru info` or a
registry crawler can identify what's inside without extracting the whole
thing, and `nbaru install` can catch a corrupted or tampered file before
it ever touches your project.

`nbaru pack` validates the manifest the same way `nbaru publish` does,
plus two checks `publish` doesn't need to make since it never touches the
files themselves: the manifest's `entry` file must actually exist, and so
must its `icon` if one is set. Both fail the pack rather than silently
shipping a package that's missing a file it claims to have — if you don't
have an icon yet, leave `icon` as `""` rather than pointing it at a file
that doesn't exist.

What gets included depends on `entry`'s location: if `entry` sits inside a
subdirectory (e.g. `src/main.rz`), that whole directory is walked and
packed — so a `.rz` project that `require`s sibling files under `src/`
brings them all along automatically. If `entry` is at the project root
(e.g. `plugin.js`, as most plugins are), only that file is packed — a
plugin's own `README.md`, `tests/`, or `bin/` scripts sit alongside it in
the repo but are never part of the shipped package. `icon` and every
`libraries` bundle are always included regardless of where `entry` lives.
`node_modules`, `.git`, `target`, `dist`, `build`, and any dotfile
directory are never packed even if they happen to live under `entry`'s
directory.

```
nbaru pack
nbaru pack --out dist/mathcore.ba
```

Default output filename is `<name>-<version>.ba` in the project root.

## `nbaru export [name] [--out <path>]`

Packages an *installed* plugin/library/package (or the current project
itself) into a `.ba`, by name — looking in whichever of this project's
staging locations actually has it (`node_modules/cdrca/Back-end/.../Plugins/<name>/`,
`node_modules/cdrca/Front-end/.../_libraries/<name>/`, or
`newbaru_packages/<name>/`), not the registry or the local package store.
That matters if you've since removed something from the store but a
project still has it staged — the staged copy is the one in active use,
and the one this exports.

```
nbaru export mathcore
```

With no name, exports *everything* this project has — its own package (if
it has a `newbaru.json`) plus every plugin, library, and package currently
staged here — automatically, no per-item confirmation, into `./exports/`
by default. One broken item (a manifest that no longer validates, say)
prints a warning and is skipped rather than stopping the rest.

```
nbaru export
nbaru export --out dist/
```

## `nbaru compile custom`

Compiles a custom grammar-plugin workspace — your own hand-edited copy of
Newbaru's grammar plugin, the one thing in this CLI with author tooling of
its own (see [guides/PLUGIN-DEVELOPMENT.md](./guides/PLUGIN-DEVELOPMENT.md)
for what a "grammar plugin" actually is and why it's different from an
ordinary `type: "plugin"` package). This command doesn't reimplement
anything — it's a thin wrapper around the grammar plugin's own
`workspace.js` tooling, so behavior can never drift between running it
by hand and running it through `nbaru`.

Compiling diffs your workspace against the real base grammar source and
enforces, line by line: no edits to shared/base code, only additive
top-level insertions, only additive registrations, no reaching into
base-internal names, and no name collisions. Every one of those is a hard
failure, not a warning — a custom grammar plugin that could edit shared
parsing behavior underneath every other plugin is exactly what this
diffing exists to prevent. On success, writes
`<workspace>/dist/<name>.grammar.json`, which `nbaru export` will pick up
alongside everything else this project has staged.

```
nbaru compile custom
```

Default workspace location is `./grammar-workspace`; override with
`--workspace <dir>`. Scaffold a fresh one first with:

```
nbaru compile custom --init my-grammar-plugin
```

Requires `node_modules/cdrca` to already be installed in this project
(`nbaru install newbaru`) — the workspace tooling lives inside the runtime
package, not inside this CLI binary.

## `nbaru create app <name>`

Scaffolds a full Newbaru app project in a new `<name>/` directory:
`newbaru.json`, a `.gitignore` (excludes `node_modules/`,
`.newbaru-state.json`, `.newbaru-build/`), the default Newbaru logo as its icon, a starter
`.rz` scene file, **a starter web page of its own (`public/index.html`, referenced by
`newbaru.json`'s `html` field)**, and — critically — actually installs the Newbaru
language runtime into the project via `npm install cdrca`, patches it so
the project gets its own stable port, and stages Quark, the built-in
UI component directive layer (see ARCHITECTURE.md and
[QUARK.md](./QUARK.md) — Quark is staged but may not be active yet
depending on your Newbaru copy's version, see the warning it prints). Name
is a required argument here; there's no interactive prompt in this
terminal path (the VS Code extension's Command Palette version of this
*does* prompt — see `extension/README.md`).

```
nbaru create app my-animation
```

## `nbaru create plugin <name> [--library <libraryName>]`

Scaffolds a new transpiler plugin package in a new `<name>/` directory:
`newbaru.json` (`type: "plugin"`, `permissions: []`, `uses:
[["syntax","customRule"]]`), the default Newbaru logo as its icon, and a
starter `plugin.js` with the correct
`module.exports = function (pluginAPI) { pluginAPI.register(...) }`
shape already right, a stub `("syntax","customRule")` hook, and a
comment listing every verified `(hookType, hookProcess)` pair Newbaru's
real transpiler actually supports (see
[PLUGIN-PERMISSIONS.md](./PLUGIN-PERMISSIONS.md)).

With `--library <libraryName>`, also scaffolds a stub opt-in browser-side
bundle (`<name>-<libraryName>.js`, following Quark's own library-bundle
pattern — IIFE, guard-checks its target namespace exists) and a matching
`libraries` manifest entry — see
[PLUGIN-LIBRARIES.md](./PLUGIN-LIBRARIES.md).

Unlike `nbaru create app`, this does NOT run `npm install cdrca`,
port-patch, or stage Quark — a plugin package has no runtime of its own
to launch. Test it against a real host project (`nbaru create app
<name>` elsewhere, `nbaru install <this-plugin>` once published, or by
pointing that project's local package store at this directory manually
during development) before `nbaru publish`.

```
nbaru create plugin mathcore
nbaru create plugin mathcore --library icons
```

## `nbaru run`

Launches the current project's Newbaru server directly (never via
npm/npx), using the port baked in at create/install time. Prints
`NEWBARU_PORT=<port>` on stdout so callers like the VS Code extension's run
button can read it back rather than guessing or hardcoding a port.

Which server starts depends on the project:

- A project whose `newbaru.json` has an **`html`** or **`pages`** field (every project
  `nbaru create app` makes) owns its page. The **project server** serves that page, adds Newbaru's
  scripts to it, compiles your `.rz` files whenever the browser asks for them (so a refresh
  always shows your latest files), and serves `public/` as static files. It needs nothing but Node.
  See [guides/PROJECT-LAYOUT.md](./guides/PROJECT-LAYOUT.md).
- Any other project keeps the original preview server, exactly as before.

```
nbaru run
```

## `nbaru build app`

Packages the current project into a distributable Windows `.exe` via
Tauri. Generates `tauri.conf.json` from `newbaru.json` automatically (title,
icon — falling back to the bundled default Newbaru logo if the project's own icon is missing or
unresolvable — and the project's baked-in port), so the user never
hand-writes Tauri config.

```
nbaru build app
```

Output lands under `target/release/bundle/` inside the project.

## `nbaru doctor`

Runs a read-only diagnostic sweep of your local environment: newbaru CLI
version, Rust toolchain, Tauri CLI (needed for `nbaru build app`),
whether you're logged in, whether the registry is reachable, local
package store health (including leftover `.tmp-*` dirs from an
interrupted install), and whether VS Code plus the Newbaru extension are
detected. If run inside a project directory, it also reports the
project's assigned port and whether the port patch was applied
successfully (see
[ARCHITECTURE.md](./ARCHITECTURE.md#port-patching)).

```
nbaru doctor
```

Every check is independent and best-effort — one failing check never
stops the rest from running. Nothing here modifies your environment;
it only reports on it. Exits with a summary count of items that may
need attention, or "Everything checks out." if there's nothing to flag.

## `nbaru library`

Manages **collection libraries** (a versioned set of resources described by `newbaru-library.json`). Not to be
confused with `type: "library"` script bundles. Full model and field reference: [RESOURCE-SPEC.md](./RESOURCE-SPEC.md).

```
nbaru library validate                      # check the manifest and files; every problem is listed
nbaru library release                       # publish this directory as an immutable release (local store)
nbaru library install <n>[@range]           # whole library
nbaru library install <n> --resource <r>    # only <r> and what it depends on (repeatable)
nbaru library update <n>                    # newest release matching its range
nbaru library rollback <n>                  # back to the version before the last change
nbaru library list                          # installed libraries and resources
```

Releases live in the library store (`NEWBARU_LIBRARY_STORE`, default `<data dir>/Newbaru/libraries`); installs go
to `newbaru_libraries/` and are recorded in `newbaru-libraries.lock.json`. Releasing changed content under an
existing version, or changed resource content under an unchanged resource version, is refused.

## Publishing and version management

The registry is the MIB Works site. Point the CLI elsewhere with `NEWBARU_REGISTRY=<site origin>`.

| Command | What it does |
|---|---|
| `nbaru login` | Authorize this terminal in the browser. |
| `nbaru version [patch\|minor\|major\|x.y.z]` | Show or bump the version in `newbaru.json` / `newbaru-library.json`. |
| `nbaru publish` | Pack the project and upload it. A published version can never be overwritten. |
| `nbaru library publish` | Upload a library collection. |
| `nbaru install name@^1.2` | Newest release in the range. Dependencies are installed too. |
| `nbaru yank name@1.2.0 [--undo]` | Hide a version from new installs; exact installs still work. |
| `nbaru deprecate name@1.2.0 "why"` | Warn on install; `""` clears it. |

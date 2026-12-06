# Ecosystem architecture: inventory, mapping, risks, roadmap

Written against this repo (after the CDRCA to Newbaru rename) and the PythonMaster repo. Everything under
"exists" was read in the code or run; everything under "missing" is genuinely absent. The target design is in
[RESOURCE-SPEC.md](../RESOURCE-SPEC.md).

## 1. Inventory of what exists

**Newbaru repo**

| Area | State |
|---|---|
| CLI (`cli/`, Rust) | Registry install/publish, lockfile, `.ba` packing, project scaffolding, plugin/package/library staging, port + plugin patching. Library staging today means `type: "library"` script bundles that fill a plugin slot. |
| Runtime (`newbaru-runtime`) | Parser/transpiler with a plugin-hook system; project server; front-end renderer. Bundled into the CLI with `include_str!`. |
| Quark | 27 components, tokens, design families, template scaffolding. `Quark.components.register/mount/unmount`, `Quark.css.scope`. Optional bundles via `load quark.<lib>`. Third parties can add components through `register` or a `providesFor` library. No extraction, no per-component versions. |
| Animations | Back-end: the scene/prop/action grammar over Three.js. Front-end: only the `background` backdrop runtime. **There is no distributable animation resource system, no animation metadata, no property ownership.** |
| Ember | **Merged into Animations** (Dec 2026): `fx`, the preset and easing registries and `stagger`/`chain` now live in the `animations` plugin, browser object `Animations`. |
| Campfire | **Removed** (Dec 2026). |
| Reactive State | `NEWBARU.reactive`: define/get/set/update, computed (with circular-dependency detection), watch, bind, bindList, `subscribeAll`, persistence (`store`), async queries. Synchronous notification; no batching. |
| Grammar plugin | Lets plugins define syntax declaratively and packages workspaces into `.grammar.json`. |
| Tests | `tools/verify-all.sh` runs Rust tests, every plugin suite, DOM tests in jsdom, doc-example checks and a legacy-corpus diff. All green on the base used here. |

**PythonMaster repo**

`plugin.js` adds a `pythonapi` statement that compiles to a `fetch` wrapper. `bin/pythonmaster.js` is a Node CLI with
`new`, `run`, `add`, `deploy`. Tests: unit, CLI, deploy and an integration test against a real Newbaru checkout, all passing.
Its rename commit is already in that repo. **Missing:** persistent multi-app server registry, health checks, log
management, hot reload supervision, port management, database connection config, rollback.

**PythonMaster, audited by running it (Dec 2026).** `new` scaffolds a FastAPI + SQLite app; `run` builds a venv, installs
dependencies and serves with hot reload (create/read calls and a live code edit checked); `deploy setup` + `deploy`
upload by rsync over SSH, install dependencies and start the app (checked end to end against a local sshd, including
a redeploy that kept its port). The systemd path and the tar fallback were not exercised. Gaps beyond the list above:
a page served by `nbaru run` fetches relative URLs on the wrong origin, so frontend and backend only meet when FastAPI
serves the page; `db.py` builds SQL from dict keys. Fixed in the same pass: a deploy refuses to mirror into a home
directory, `/`, or a top-level system directory, remote paths are shell-quoted, and the SSH user prompt no longer
defaults to `root`.

## 2. Mapping to the brief

| Brief section | Status |
|---|---|
| 2 Plugins/libraries/resources | **Done (model, validation, CLI):** `newbaru-library.json`, `collection.rs`. Plugin side unchanged. |
| 3 Universal extraction | **Not started.** No importer exists. Needs an extraction tool with an adapter per framework. |
| 4 Collection packaging/versioning | **Done locally:** immutable deduplicated releases, resource-level install, pinning, rollback, conflict diagnostics. **Not done:** registry publish/fetch. |
| 5 Shared runtime contract | **Done (core):** `newbaru-contract.js`. **Not done:** adapters for Quark and Animations/motion, auto-loading installed resources into pages. |
| 6 Quark | Components exist and scoped CSS helper exists. Extraction, previews, adapters, asset management: not started. |
| 7 Animations | **Done:** Ember merged in; scene-less pages no longer load three.js or the renderer (backdrop and scene pages still load them eagerly). **Not started:** metadata, ownership/priority, reduced-motion, lazy loading for backdrops. |
| 8 Reactive State | Exists and works. Batching, loop guard across watchers, memory-leak guarantees: the contract guarantees subscription release; batching not started. |
| 9 PythonMaster | Scaffolding, run, deploy exist. Persistent management not started. |
| 10 Ember / Campfire | **Done:** Ember folded into Animations, Campfire removed. |
| 11 Language integration | Hook system and grammar plugin exist. Rust/JS/Python interop surface not audited. |
| 12 Failure handling | Covered for packaging (coded diagnostics) and for the runtime contract (reported, never swallowed). Extraction/animation/Python cases pending their features. |

## 3. Architecture

```
 author's existing project            library author                       application
 (HTML/React/Vue/GSAP...)
        |  extraction tool [Phase 3]       |
        v                                  v
  resource files + metadata  ->  newbaru-library.json  --nbaru library release-->  library store
                                                                                    (blobs by sha256,
                                                                                     immutable releases)
                                                                                        |
                                      nbaru library install [--resource r] / update / rollback
                                                                                        v
                                                          newbaru_libraries/<lib>/<ver>/...  + lock
                                                                                        |
   plugins ------ provide capabilities ------>  NEWBARU.resources  <---- resources require capabilities
   Quark (element) | Ember/Animations (animation)       |  registry, lifecycle, events,
   Reactive State (state) | PythonMaster (data)         |  per-instance cleanup, diagnostics
```

Plugins register capabilities; resources name capabilities, not plugins. That is the whole decoupling rule.

## 4. Required changes still ahead (by area)

1. **Loading installed resources into pages** - the project patcher (`plugin_frontend_patch.rs`) knows `load`
   directives; it needs to learn `newbaru_libraries/` and register resources with the contract.
2. **Registry** - publish/fetch of collection releases; needs the registry maintainers.
3. **Quark/Animations adapters** - implement `provide("element")`/`provide("animation")` over the existing registries.
4. **Reactive State** - batching and per-flush cycle guard.
5. **Extraction tool** - see Phase 3.
6. **PythonMaster** - server registry and supervisor.

## 5. Compatibility risks

* **Three.js (status: scene-less pages no longer load it; scene and backdrop pages still do).** It used to be loaded on every page (`Front-end/index.html` includes the ~1.1 MB `three.js`, and the project
  server's runtime script list requires it before `Renderer.js`). The brief requires it optional and lazy. Making it
  lazy touches the renderer and the backdrop end-to-end tests. Migration path: load it from the scene path only
  (when a scene/`background` is compiled), keep the current behaviour behind the existing list until tests cover
  the lazy path. Not changed in this step.
* **Two meanings of "library".** `type: "library"` (plugin script bundle) vs collection library. Kept apart by file
  name and docs; the CLI command group is `nbaru library`, which operates only on collections.
* **`newbaru.json` is a fixed registry contract.** Nothing was added to it.
* **The runtime is bundled by an explicit file list** (`newbaru_bundle.rs`). Every new runtime file must be added
  there or scaffolded projects will not receive it. The contract was added.
* **Scaffolded projects patch their own `index.html`.** The contract tag is in the bundled copy; a project created
  before this change does not have it until its runtime is re-staged.
* **Ember and Animations overlapped.** Resolved: Ember is now part of the `animations` plugin (section 6).

## 6. Decisions on Ember and Campfire

* **Ember:** merged into `animations`. The engine, registries and `fx` syntax are unchanged; the plugin name is now
  `animations` (`require animations`, `load animations.core|easings|presets|sequences`) and the browser object is
  `Animations`. See `docs/guides/MOTION.md`. Ownership, reduced-motion and cancellation are still to build on top.
* **Campfire:** removed. Nothing depended on it. There are no users yet, so no compatibility shims were added for
  either change.

## 7. Phased roadmap

| Phase | Scope | State |
|---|---|---|
| 1 Foundation | Resource spec, identity, versioning, dependency model, runtime contract | **Done in this step** |
| 2 Distribution | Immutable releases, resource-level install, resolution, CLI | **Done locally**; registry transport and page loading remain |
| 3 Resource creation | Extraction, dependency discovery, props, isolated previews | Not started |
| 4 Runtime integration | Reactive batching, animation lifecycle/ownership, Quark/Animations adapters, lazy Three.js for backdrops | Not started |
| 5 PythonMaster | Persistent server management, backend integration, deployment workflow | Not started |
| 6 Ecosystem expansion | Framework adapters, plugin tooling, docs, more runtimes | Not started |

## 8. What was tested in this step

Rust unit tests for the collection model (11) and a run of the real `nbaru library` binary from clean
directories; JS tests for the contract (9, one against the real Reactive State runtime); the existing
`verify-all.sh` suite. Not tested: real-browser execution of the contract (it is DOM-free and tested in Node), other
operating systems, registry transport.

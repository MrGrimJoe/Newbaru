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
| Ember | A real rAF-driven engine with preset and easing registries that third-party packs register into. Already the closest thing to an animation runtime. |
| Campfire | Branching-dialogue plugin with its own tests. Independent. |
| Reactive State | `NEWBARU.reactive`: define/get/set/update, computed (with circular-dependency detection), watch, bind, bindList, `subscribeAll`, persistence (`store`), async queries. Synchronous notification; no batching. |
| Grammar plugin | Lets plugins define syntax declaratively and packages workspaces into `.grammar.json`. |
| Tests | `tools/verify-all.sh` runs Rust tests, every plugin suite, DOM tests in jsdom, doc-example checks and a legacy-corpus diff. All green on the base used here. |

**PythonMaster repo**

`plugin.js` adds a `pythonapi` statement that compiles to a `fetch` wrapper. `bin/pythonmaster.js` is a Node CLI with
`new`, `run`, `add`, `deploy`. Tests: unit, CLI, deploy and an integration test against a real Newbaru checkout, all passing.
Its rename commit is already in that repo. **Missing:** persistent multi-app server registry, health checks, log
management, hot reload supervision, port management, database connection config, rollback.

## 2. Mapping to the brief

| Brief section | Status |
|---|---|
| 2 Plugins/libraries/resources | **Done (model, validation, CLI):** `newbaru-library.json`, `collection.rs`. Plugin side unchanged. |
| 3 Universal extraction | **Not started.** No importer exists. Needs an extraction tool with an adapter per framework. |
| 4 Collection packaging/versioning | **Done locally:** immutable deduplicated releases, resource-level install, pinning, rollback, conflict diagnostics. **Not done:** registry publish/fetch. |
| 5 Shared runtime contract | **Done (core):** `newbaru-contract.js`. **Not done:** adapters for Quark and Ember, auto-loading installed resources into pages. |
| 6 Quark | Components exist and scoped CSS helper exists. Extraction, previews, adapters, asset management: not started. |
| 7 Animations | Metadata, ownership/priority, reduced-motion, lazy Three.js: not started (see risks). |
| 8 Reactive State | Exists and works. Batching, loop guard across watchers, memory-leak guarantees: the contract guarantees subscription release; batching not started. |
| 9 PythonMaster | Scaffolding, run, deploy exist. Persistent management not started. |
| 10 Ember / Campfire | Recommendation below. |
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
3. **Quark/Ember adapters** - implement `provide("element")`/`provide("animation")` over the existing registries.
4. **Reactive State** - batching and per-flush cycle guard.
5. **Extraction tool** - see Phase 3.
6. **PythonMaster** - server registry and supervisor.

## 5. Compatibility risks

* **Three.js is loaded on every page today** (`Front-end/index.html` includes the ~1.1 MB `three.js`, and the project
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
* **Ember and a future Animations engine could overlap.** Avoid by making Ember the engine (below).

## 6. Recommendations on Ember and Campfire

* **Ember:** keep its engine and registries and make them the implementation behind the `animation` capability,
  rather than writing a second engine. Animations then adds metadata, triggers, ownership and composition on top.
  Nothing existing is removed.
* **Campfire:** leave it as an optional, independent plugin. It is not part of the core and nothing depends on it.
  No change.

## 7. Phased roadmap

| Phase | Scope | State |
|---|---|---|
| 1 Foundation | Resource spec, identity, versioning, dependency model, runtime contract | **Done in this step** |
| 2 Distribution | Immutable releases, resource-level install, resolution, CLI | **Done locally**; registry transport and page loading remain |
| 3 Resource creation | Extraction, dependency discovery, props, isolated previews | Not started |
| 4 Runtime integration | Reactive batching, animation lifecycle/ownership, Quark/Ember adapters, lazy Three.js | Not started |
| 5 PythonMaster | Persistent server management, backend integration, deployment workflow | Not started |
| 6 Ecosystem expansion | Framework adapters, plugin tooling, docs, more runtimes | Not started |

## 8. What was tested in this step

Rust unit tests for the collection model (11) and a run of the real `nbaru library` binary from clean
directories; JS tests for the contract (9, one against the real Reactive State runtime); the existing
`verify-all.sh` suite. Not tested: real-browser execution of the contract (it is DOM-free and tested in Node), other
operating systems, registry transport.

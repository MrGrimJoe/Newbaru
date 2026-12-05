# Libraries, resources and the shared runtime contract

Newbaru separates three things that were previously easy to blur together.

| Concept | What it is | Unit of | Defined by |
|---|---|---|---|
| **Plugin** | A capability that extends Newbaru (Quark, Animations, Reactive State, PythonMaster). Has its own identity, version, permissions, lifecycle and docs. | Extending the language/runtime | `newbaru.json`, `type: "plugin"` (unchanged) |
| **Library** | A maintained, versioned collection of related resources, possibly of several kinds. | Publishing and maintenance | `newbaru-library.json` (new) |
| **Resource** | An independently addressable, independently versioned item inside a library: a UI component, an animation, an effect, a reusable HTML structure. | Use | an entry in the library's `resources` |

The principle: **plugins provide capabilities, libraries organize and distribute resources, resources provide
reusable functionality, and the shared runtime lets them work together.**

> **Naming note.** `type: "library"` in `newbaru.json` (see [MANIFEST-SPEC.md](./MANIFEST-SPEC.md) and
> [PLUGIN-LIBRARIES.md](./PLUGIN-LIBRARIES.md)) is an older, narrower mechanism: a script bundle that fills a
> slot of someone's plugin (`providesFor`). It still works exactly as before and is not changed. The
> collection libraries described here live in a separate file, `newbaru-library.json`, so `newbaru.json` -
> a fixed contract with the registry - is untouched. A later step can let a collection library be published
> through the registry; that needs coordination with the registry and is not done here.

## `newbaru-library.json`

```json
{
  "name": "rossy-day",
  "version": "1.4.0",
  "description": "Storefront UI and transitions",
  "license": "IOSL",
  "repository": "",
  "compat": { "newbaru": ">=0.2.0", "plugins": { "quark": "^1" } },
  "dependencies": { "base-ui": "^1.0.0" },
  "assets": { "logo": "shared/logo.svg" },
  "resources": [
    { "name": "navbar", "kind": "component", "version": "1.2.0",
      "entry": "navbar/navbar.html", "files": ["navbar/navbar.css"], "assets": ["logo"],
      "props": [{ "name": "title", "type": "string", "default": "Shop" }],
      "globals": ["--brand-color"] },
    { "name": "checkout-modal", "kind": "component", "version": "2.0.0",
      "entry": "modal/modal.html",
      "depends": { "navbar": "^1", "base-ui/btn": "^1" },
      "external": { "gsap": "^3.12.0" },
      "requires": { "state": "*" },
      "portability": "portable-with-dependencies" },
    { "name": "checkout-transition", "kind": "animation", "version": "1.0.0",
      "entry": "fx/checkout.js", "requires": { "animation": "*" } }
  ]
}
```

### Library fields

| Field | Notes |
|---|---|
| `name` | Registered identity. Lowercase letters, digits, `-`, `_`. |
| `version` | Semver. The library version identifies a release. |
| `compat.newbaru` | Range of Newbaru CLI versions supported. Install refuses outside it. |
| `compat.plugins` | Plugin version ranges the library was written against. Recorded in the release and validated as ranges, but **not yet enforced** at install or at runtime. |
| `dependencies` | Other libraries and the range required. Resolved to one version per library. |
| `assets` | Shared asset table, `id -> path`. Stored once per release however many resources use it. |
| `resources` | The resources. |

### Resource fields

| Field | Notes |
|---|---|
| `name`, `kind`, `version`, `entry` | Identity, free-form kind, semver, main file. A resource id is `<library>/<name>@<version>`. |
| `files` | Extra files of this resource only. |
| `assets` | Ids from the library's `assets` table. |
| `depends` | Other resources. `"navbar"` = same library; `"base-ui/btn"` = another library (which must be in `dependencies`). |
| `external` | External packages (e.g. npm) needed at runtime. |
| `requires` | Plugins/capabilities needed at runtime (`state`, `animation`, `quark`...). |
| `props` | Exposed, configurable properties. |
| `globals` | Global styles, CSS variables or window globals the resource relies on or defines. Listed on purpose so they are never silently dropped. |
| `portability` | `portable`, `portable-with-dependencies`, `needs-adapter`, `unsafe`. |
| `adapter` | Required when `needs-adapter`: which framework adapter makes it work. |

### What `nbaru library validate` / `release` reject

Every problem is reported at once, each with a code: bad names or versions, duplicate resources, missing or
out-of-tree files and assets, unknown assets, dependencies on resources that do not exist, cross-library
dependencies on a library not declared in `dependencies`, dependency cycles, `portable` resources that declare
external/`requires` dependencies, `needs-adapter` without an adapter, and `unsafe` resources (which can never
be released - nothing is claimed extracted that could not be).

## Releases

`nbaru library release` snapshots the library into the local library store
(`NEWBARU_LIBRARY_STORE`, default `<data dir>/Newbaru/libraries`).

* **Immutable.** A release is `releases/<library>/<version>.json` plus content-addressed blobs. Releasing the same
  content again is a no-op; releasing different content under an existing version is refused.
* **Resource versions mean something.** If a resource's content changed since an earlier release but its
  `version` did not, the release is refused ("bump the resource version").
* **Deduplicated.** Every file is stored once, keyed by sha256, so identical files shared between resources
  or between releases cost nothing extra.
* **Tamper-evident.** The release records a hash over its manifest, resource hashes and assets; reading a
  modified release fails.
* **Preserved.** Old releases are never deleted or rewritten.

## Installing, pinning, updating, rolling back

```
nbaru library install rossy-day                       # whole library
nbaru library install rossy-day --resource modal      # only modal + what it depends on
nbaru library install rossy-day@^1.2.0                # a range; the lock records the exact version
nbaru library update rossy-day                        # move to the newest matching release
nbaru library rollback rossy-day                      # back to the version before the last change
nbaru library list
```

* A selective install writes only the selected resources, the resources they depend on (inside the library and
  in other libraries), and only the shared assets those need. Nothing else is written, so an application is not
  forced to carry every resource of a collection.
* `newbaru-libraries.lock.json` records, per library, the exact version, release hash, installed resources,
  earlier versions (for rollback) and whether it was requested directly or pulled in as a dependency.
* A library already in the lock stays at its locked version until `update` or an explicit `@range`.
* One version per library is chosen to satisfy every constraint; a conflict names the library and who required
  each range.
* Files land in `newbaru_libraries/<library>/<version>/<resource>/...` and `.../_assets/<id>`. Older version
  folders are kept, which is what makes rollback instant.
* A failed install (for example a `compat` mismatch) writes no lock.

Not yet done: publishing/fetching collection libraries through the registry, and loading installed resources
into pages automatically (see the roadmap).

## The shared runtime contract

`Front-end/Transpiler-Plugins/runtime/newbaru-contract.js` exposes `NEWBARU.resources`. Plugins never depend on
each other's internals; they meet here.

```js
const rt = NEWBARU.resources;

// A plugin provides a capability.
rt.provide("state", { read(name), subscribe(name, fn) /* -> unsubscribe */ });
rt.provide("animation", { play(spec, target) /* -> handle */, cancel(handle) });

// A resource declares what it needs and implements mount/destroy.
rt.register({
  id: "shop/checkout-modal", version: "2.0.0", requires: ["state"], props: { title: "Checkout" },
  mount(ctx)   { ctx.state.subscribe("checkoutOpen", open => /* show or hide */); },
  destroy(ctx) { /* optional extra teardown */ },
});

const handle = rt.mount("shop/checkout-modal", element, { title: "Pay" }, "^2.0.0");
handle.destroy();
```

These are the concrete forms of the conceptual `element.mount/destroy`, `state.read/subscribe` and
`animation.play/cancel` interfaces.

**Behaviour that is tested**

* A state change can drive a UI resource and an animation resource that never reference each other
  (verified against the real Reactive State runtime through `bindReactive`).
* Everything a resource subscribes to (state, events, animations) is tracked per instance and released on
  `destroy()`. A cleanup that throws is reported as `cleanup-failed` and the remaining cleanups still run.
* A mount that throws leaves nothing behind (no subscriptions, listeners or scope attribute) and is reported.
* A resource can use only the capabilities it declared in `requires`; a missing provider is a
  `missing-capability` error, not a silent no-op.
* Several versions of a resource can be registered; `mount` resolves the highest one matching the range.
* Each instance has its own `scopeId`, set on the target as `data-nb-scope`, to anchor scoped CSS.
* Events are public topics; listener errors are isolated and an emit loop is cut at depth 32 and reported.
* `stats()` and `diagnostics()` expose live instances, subscriptions, listeners and every reported problem.

**Not yet in the contract:** change batching and cycle detection inside Reactive State itself, animation
property ownership and composition, reduced-motion handling, and a Quark/Animations adapter (all Phase 4 in
the roadmap).

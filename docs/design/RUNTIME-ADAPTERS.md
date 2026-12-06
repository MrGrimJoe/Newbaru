# Runtime adapters: fitting Quark, Motion and Reactive State to `NEWBARU.resources`

`newbaru-contract.js` (see [RESOURCE-SPEC.md](../RESOURCE-SPEC.md)) provides `provide(capability, impl)`,
`register(resource)`, `mount`/`destroy`, tracked subscriptions, events and diagnostics. This note records what the three
real front-end runtimes already do, so the adapters (roadmap phase 4) wrap the existing behaviour instead of replacing it.
It was written by reading `quark-core.js`, `motion-core.js` and the Reactive State `runtime.js`.

## What each runtime does today

| | Quark (`Quark.components`) | Motion (`Animations`) | Reactive State (`NEWBARU.reactive`) |
|---|---|---|---|
| Keyed by | element id | element id | element id (bindings), state name |
| Attach | `mount(elementId, name, modifiers, value)` returns an instance or `null` (logs, never throws) | `play(elementId, preset, modifiers, params)` returns a Promise | `bind(elementId, kind, fn, writableName)` |
| Detach | `unmount(elementId)` runs the component's own teardown, its `addCleanup` functions and removes that element's scoped CSS | none: no handle, no cancel | `dispose()` per binding; a MutationObserver disposes bindings of removed elements |
| Repeat safety | re-mount unmounts first | each call starts a new animation | rebinding disposes the old binding |
| Subscribe | n/a | n/a | `watch(name, fn)` and `subscribeAll(fn)` return an unsubscribe function |
| Errors | `console.error`, returns `null` | thrown inside the Promise | throws for an undeclared name |

## What the adapters need to do

1. **`provide("element")` over Quark.** Map a resource's `mount(ctx)` to `Quark.components.mount(id, name, modifiers, value)` and
   its teardown to `unmount(id)`. Quark's own `addCleanup` functions stay inside Quark; the contract's per-instance tracking
   covers what the resource itself subscribed to. Quark returns `null` on failure, so the adapter must turn that into a
   reported `mount-failed` diagnostic instead of treating it as success.
2. **`provide("state")` over Reactive State.** `read` is `val`, `subscribe` is `watch`, and `watch` already returns the
   unsubscribe function the contract tracks. Undeclared names throw, so the adapter reports them as diagnostics.
3. **`provide("animation")` over Motion.** This is the real gap. `play` returns a Promise and nothing can be cancelled, so
   `cancel(handle)` has nothing to call. Motion needs a handle (a running-animation record with `cancel()`, and the list of
   CSS properties it touches) before ownership, conflict handling and reduced-motion can exist.
4. **Element-level cleanup.** The three runtimes each clean up differently (`unmount`, `dispose`, an unsubscribe function).
   The contract's `destroy()` should be the single entry point, with a hook for "this element left the page" that
   Reactive State's MutationObserver already provides for its own bindings.

## Decided by this reading

- No second engine: the contract wraps Quark, Motion and Reactive State rather than reimplementing them.
- Motion gains a handle first, then adapters, then ownership and reduced-motion.
- The checkout example (a state flag opens a Quark modal and plays an entrance animation) is the first adapter
  integration test, and it must run in a real browser, not only jsdom.

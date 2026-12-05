// Tests for the shared resource/runtime contract, including one run against the
// real Reactive State runtime. No DOM needed: targets are plain objects.
const assert = require("assert");
const path = require("path");
const { createRuntime, bindReactive } = require("../newbaru-contract.js");

let pass = 0, fail = 0;
function test(name, fn) {
  try { fn(); pass++; console.log("  ok   " + name); }
  catch (e) { fail++; console.log("  FAIL " + name + "\n       " + (e && e.stack || e)); }
}
const fakeEl = () => { const a = {}; return { setAttribute: (k, v) => (a[k] = v), removeAttribute: (k) => delete a[k], attrs: a }; };

console.log("contract");

test("state changes drive two plugins that never reference each other", () => {
  const rt = createRuntime();
  const R = require(path.resolve(__dirname, "../../../../Back-end/Transpiler/Plugins/newbaru-reactive-state/runtime.js"));
  R.__resetForTests();
  bindReactive(rt, R);
  R.define("checkoutOpen", false);
  const log = [];
  rt.provide("animation", { play: (spec, el) => { log.push("play:" + spec.name); return { spec }; }, cancel: (h) => log.push("cancel:" + h.spec.name) });
  rt.register({ id: "shop/checkout-modal", version: "2.0.0", requires: ["state"], mount(ctx) {
    ctx.state.subscribe("checkoutOpen", (open) => log.push("modal:" + (open ? "open" : "close")));
  } });
  rt.register({ id: "shop/checkout-transition", version: "1.0.0", requires: ["state", "animation"], mount(ctx) {
    ctx.state.subscribe("checkoutOpen", (open) => { if (open) ctx.animation.play({ name: "enter" }); });
  } });
  rt.mount("shop/checkout-modal", fakeEl());
  rt.mount("shop/checkout-transition", fakeEl());
  R.set("checkoutOpen", true);
  assert.deepStrictEqual(log, ["modal:open", "play:enter"]);
});

test("destroy releases subscriptions, listeners and animations, even when a cleanup throws", () => {
  const rt = createRuntime();
  const subs = new Set();
  rt.provide("state", { read: () => 1, subscribe: (n, fn) => { subs.add(fn); return () => subs.delete(fn); } });
  const cancelled = [];
  rt.provide("animation", { play: () => ({}), cancel: (h) => cancelled.push(h) });
  rt.register({ id: "x/leaky", version: "1.0.0", requires: ["state", "animation"], mount(ctx) {
    ctx.state.subscribe("a", () => {});
    ctx.events.on("t", () => {});
    ctx.animation.play({});
    ctx.onCleanup(() => { throw new Error("boom"); });
  } });
  const h = rt.mount("x/leaky", fakeEl());
  assert.deepStrictEqual(rt.stats(), { live: 1, subscriptions: 1, animations: 1, listeners: 1, resourceListeners: 1 });
  h.destroy();
  assert.deepStrictEqual(rt.stats(), { live: 0, subscriptions: 0, animations: 0, listeners: 0, resourceListeners: 0 });
  assert.strictEqual(subs.size, 0);
  assert.strictEqual(cancelled.length, 1);
  assert.ok(rt.diagnostics().some((d) => d.code === "cleanup-failed"), "failed cleanup must be reported, not swallowed");
  h.destroy(); // second destroy is a no-op
  assert.strictEqual(h.status, "destroyed");
});

test("a failed mount leaves nothing behind and says why", () => {
  const rt = createRuntime();
  rt.provide("state", { read: () => 1, subscribe: () => () => {} });
  rt.register({ id: "x/bad", version: "1.0.0", requires: ["state"], mount(ctx) {
    ctx.state.subscribe("a", () => {});
    ctx.events.on("t", () => {});
    throw new Error("nope");
  } });
  const el = fakeEl();
  assert.throws(() => rt.mount("x/bad", el), (e) => e.code === "mount-failed");
  assert.strictEqual(rt.stats().live, 0);
  assert.strictEqual(rt.stats().listeners, 0);
  assert.strictEqual(rt.stats().subscriptions, 0);
  assert.deepStrictEqual(el.attrs, {}, "scope attribute removed");
  assert.ok(rt.diagnostics().some((d) => d.code === "mount-failed"));
});

test("missing capability, unknown resource and version mismatch give distinct errors", () => {
  const rt = createRuntime();
  rt.register({ id: "x/needs", version: "1.2.0", requires: ["animation"], mount() {} });
  assert.throws(() => rt.mount("x/needs", fakeEl()), (e) => e.code === "missing-capability");
  assert.throws(() => rt.mount("x/nope", fakeEl()), (e) => e.code === "unknown-resource");
  assert.throws(() => rt.mount("x/needs", fakeEl(), {}, "^2.0.0"), (e) => e.code === "incompatible-version");
  assert.throws(() => rt.register({ id: "x/needs", version: "1.2.0", mount() {} }), (e) => e.code === "duplicate-resource");
});

test("a resource cannot use a capability it did not declare", () => {
  const rt = createRuntime();
  rt.provide("state", { read: () => 1, subscribe: () => () => {} });
  let seen;
  rt.register({ id: "x/plain", version: "1.0.0", mount(ctx) { seen = ctx; } });
  rt.mount("x/plain", fakeEl());
  assert.strictEqual(seen.state, undefined);
  assert.strictEqual(seen.animation, undefined);
});

test("several versions coexist and resolution picks the highest match", () => {
  const rt = createRuntime();
  let mounted = [];
  for (const v of ["1.0.0", "1.4.0", "2.0.0"]) rt.register({ id: "x/nav", version: v, mount() { mounted.push(v); } });
  rt.mount("x/nav", fakeEl(), {}, "^1.0.0");
  rt.mount("x/nav", fakeEl());
  assert.deepStrictEqual(mounted, ["1.4.0", "2.0.0"]);
});

test("config merges defaults, each instance gets its own scope id", () => {
  const rt = createRuntime();
  const seen = [];
  rt.register({ id: "x/card", version: "1.0.0", props: { title: "Hi", tone: "light" }, mount(ctx) { seen.push([ctx.config, ctx.scopeId]); } });
  const a = fakeEl(), b = fakeEl();
  rt.mount("x/card", a, { title: "A" });
  rt.mount("x/card", b);
  assert.deepStrictEqual(seen[0][0], { title: "A", tone: "light" });
  assert.deepStrictEqual(seen[1][0], { title: "Hi", tone: "light" });
  assert.notStrictEqual(seen[0][1], seen[1][1]);
  assert.strictEqual(a.attrs["data-nb-scope"], seen[0][1]);
});

test("an event loop is cut off and reported; a throwing listener does not stop others", () => {
  const rt = createRuntime();
  let n = 0, other = 0;
  rt.events.on("ping", () => { n++; rt.events.emit("ping"); });
  rt.events.emit("ping");
  assert.ok(n <= 32 && n > 1);
  assert.ok(rt.diagnostics().some((d) => d.code === "event-loop"));
  const rt2 = createRuntime();
  rt2.events.on("t", () => { throw new Error("x"); });
  rt2.events.on("t", () => other++);
  rt2.events.emit("t");
  assert.strictEqual(other, 1);
  assert.ok(rt2.diagnostics().some((d) => d.code === "listener-failed"));
});

test("provider conflicts are explicit", () => {
  const rt = createRuntime();
  rt.provide("state", { read() {}, subscribe() {} });
  assert.throws(() => rt.provide("state", { read() {}, subscribe() {} }), (e) => e.code === "duplicate-provider");
  rt.provide("state", { read() {}, subscribe() {} }, { replace: true });
});

console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);

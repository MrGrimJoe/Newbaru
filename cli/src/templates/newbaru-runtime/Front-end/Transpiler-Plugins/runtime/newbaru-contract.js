// newbaru-contract.js - the shared resource/runtime contract.
//
// Plugins (Quark, Animations, Reactive State, ...) do not call each other. A
// resource declares the CAPABILITIES it needs ("state", "animation", ...);
// whichever plugin provides a capability registers it here. Everything a
// resource touches during its life is tracked per instance and released when
// it is destroyed, whether or not its own cleanup code behaves.
//
// Isolation is hybrid: one shared runtime, but each mounted resource gets its
// own scope (id, config, subscriptions, listeners, cleanups). A resource never
// receives another resource's internals; it talks to others through
// `events` and through capabilities.
//
//   const rt = NEWBARU.resources;
//   rt.provide("state", { read(name), subscribe(name, fn) -> off });
//   rt.provide("animation", { play(spec, target) -> handle, cancel(handle) });
//   rt.register({ id: "shop/checkout-modal", version: "2.0.0",
//                 requires: ["state"], props: { title: "Checkout" },
//                 mount(ctx) { ... }, destroy(ctx) { ... } });
//   const h = rt.mount("shop/checkout-modal", element, { title: "Pay" });
//   h.destroy();
//
// ctx (what a resource receives): id, version, instanceId, target, config,
// scopeId, state.read/subscribe (if required), animation.play/cancel (if
// required), events.on/emit, onCleanup(fn), report(err).

(function (root) {
  "use strict";

  const MAX_EVENT_DEPTH = 32;

  class ResourceError extends Error {
    constructor(code, message, resource) {
      super(message);
      this.name = "ResourceError";
      this.code = code;
      this.resource = resource || null;
    }
  }

  // Minimal semver range matching: exact, ^, ~, >=, *. Enough for resource
  // resolution; the CLI does full semver resolution at install time.
  function parseVer(v) {
    const m = /^(\d+)\.(\d+)\.(\d+)/.exec(String(v));
    return m ? [+m[1], +m[2], +m[3]] : null;
  }
  function cmp(a, b) {
    for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    return 0;
  }
  function satisfies(version, range) {
    const v = parseVer(version);
    if (!v) return false;
    if (!range || range === "*") return true;
    const m = /^(\^|~|>=|=)?\s*(\d+\.\d+\.\d+)/.exec(range);
    if (!m) return false;
    const base = parseVer(m[2]);
    switch (m[1] || "=") {
      case ">=": return cmp(v, base) >= 0;
      case "~": return v[0] === base[0] && v[1] === base[1] && cmp(v, base) >= 0;
      case "^":
        if (base[0] > 0) return v[0] === base[0] && cmp(v, base) >= 0;
        if (base[1] > 0) return v[0] === 0 && v[1] === base[1] && cmp(v, base) >= 0;
        return cmp(v, base) === 0;
      default: return cmp(v, base) === 0;
    }
  }

  function createRuntime() {
    const registry = new Map(); // id -> Map(version -> definition)
    const providers = new Map(); // capability -> impl
    const instances = new Map(); // instanceId -> record
    const listeners = new Map(); // topic -> Set(fn)
    const errorHandlers = new Set();
    const diag = [];
    let nextInstance = 1;
    let eventDepth = 0;

    function report(code, message, resource, cause) {
      const entry = { code, message, resource: resource || null, cause: cause || null };
      diag.push(entry);
      for (const h of Array.from(errorHandlers)) {
        try { h(entry); } catch (_) { /* a broken error handler must not break the runtime */ }
      }
      return entry;
    }

    // ---- events ---------------------------------------------------------
    function on(topic, fn) {
      if (typeof fn !== "function") throw new ResourceError("bad-listener", "events.on needs a function");
      if (!listeners.has(topic)) listeners.set(topic, new Set());
      listeners.get(topic).add(fn);
      return () => {
        const s = listeners.get(topic);
        if (s) { s.delete(fn); if (!s.size) listeners.delete(topic); }
      };
    }
    function emit(topic, payload) {
      if (eventDepth >= MAX_EVENT_DEPTH) {
        report("event-loop", `emit("${topic}") nested ${MAX_EVENT_DEPTH} deep; stopped to break a likely loop`);
        return;
      }
      eventDepth++;
      try {
        for (const fn of Array.from(listeners.get(topic) || [])) {
          try { fn(payload); } catch (e) { report("listener-failed", `a listener for "${topic}" threw: ${e && e.message}`, null, e); }
        }
      } finally { eventDepth--; }
    }

    // ---- registration ---------------------------------------------------
    function provide(capability, impl, opts) {
      if (!capability || !impl) throw new ResourceError("bad-provider", "provide(capability, impl) needs both");
      if (providers.has(capability) && !(opts && opts.replace)) {
        throw new ResourceError("duplicate-provider", `capability "${capability}" already has a provider (pass {replace:true} to swap it)`);
      }
      providers.set(capability, impl);
      emit("runtime:capability", { capability });
    }
    function has(capability) { return providers.has(capability); }

    function register(def) {
      if (!def || !def.id || !def.version || typeof def.mount !== "function") {
        throw new ResourceError("bad-definition", "register() needs id, version and mount(ctx)", def && def.id);
      }
      if (!parseVer(def.version)) throw new ResourceError("bad-definition", `"${def.version}" is not a valid version`, def.id);
      const byVer = registry.get(def.id) || new Map();
      if (byVer.has(def.version)) {
        throw new ResourceError("duplicate-resource", `${def.id}@${def.version} is already registered`, def.id);
      }
      byVer.set(def.version, def);
      registry.set(def.id, byVer);
    }

    function resolve(id, range) {
      const byVer = registry.get(id);
      if (!byVer) throw new ResourceError("unknown-resource", `no resource "${id}" is registered`, id);
      const ok = Array.from(byVer.keys()).filter((v) => satisfies(v, range)).sort((a, b) => cmp(parseVer(b), parseVer(a)));
      if (!ok.length) {
        throw new ResourceError("incompatible-version", `"${id}" has versions [${Array.from(byVer.keys()).join(", ")}], none match "${range}"`, id);
      }
      return byVer.get(ok[0]);
    }

    // ---- lifecycle ------------------------------------------------------
    function buildCtx(def, rec, target, config) {
      const required = new Set(def.requires || []);
      const ctx = {
        id: def.id,
        version: def.version,
        instanceId: rec.instanceId,
        target,
        config,
        scopeId: rec.scopeId,
        events: {
          on(topic, fn) { const off = on(topic, fn); rec.cleanups.push(off); rec.counts.listeners++; return off; },
          emit,
        },
        onCleanup(fn) { if (typeof fn === "function") rec.cleanups.push(fn); },
        report(err) { report("resource-reported", (err && err.message) || String(err), def.id, err); },
      };
      const need = (cap) => {
        if (!required.has(cap)) throw new ResourceError("undeclared-capability", `${def.id} used "${cap}" without listing it in requires`, def.id);
        return providers.get(cap);
      };
      if (required.has("state")) {
        ctx.state = {
          read(name) { return need("state").read(name); },
          subscribe(name, fn) {
            const off = need("state").subscribe(name, fn);
            let done = false;
            const release = () => { if (!done) { done = true; rec.counts.subscriptions--; try { off(); } catch (_) {} } };
            rec.counts.subscriptions++;
            rec.cleanups.push(release);
            return release;
          },
        };
      }
      if (required.has("animation")) {
        ctx.animation = {
          play(spec, el) {
            const h = need("animation").play(spec, el || target);
            rec.animations.add(h);
            return h;
          },
          cancel(h) { rec.animations.delete(h); return need("animation").cancel(h); },
        };
      }
      return ctx;
    }

    function mount(id, target, config, range) {
      const def = resolve(id, range);
      for (const cap of def.requires || []) {
        if (!providers.has(cap)) {
          const err = new ResourceError("missing-capability", `${id}@${def.version} needs "${cap}" but no plugin provides it`, id);
          report(err.code, err.message, id);
          throw err;
        }
      }
      const instanceId = nextInstance++;
      const rec = {
        instanceId, def, status: "mounting", cleanups: [], animations: new Set(),
        counts: { subscriptions: 0, listeners: 0 },
        scopeId: "nb-" + String(def.id).replace(/[^a-z0-9]+/gi, "-") + "-" + instanceId,
      };
      const cfg = Object.assign({}, def.props || {}, config || {});
      const ctx = buildCtx(def, rec, target, cfg);
      instances.set(instanceId, rec);
      if (target && typeof target.setAttribute === "function") target.setAttribute("data-nb-scope", rec.scopeId);
      try {
        def.mount(ctx);
      } catch (e) {
        report("mount-failed", `${id}@${def.version} failed to mount: ${e && e.message}`, id, e);
        teardown(rec, target);
        throw new ResourceError("mount-failed", `${id}@${def.version} failed to mount: ${e && e.message}`, id);
      }
      rec.status = "mounted";
      const handle = {
        id, version: def.version, instanceId,
        get status() { return rec.status; },
        destroy() { teardown(rec, target, ctx); },
      };
      return handle;
    }

    function teardown(rec, target, ctx) {
      if (rec.status === "destroyed") return;
      const def = rec.def;
      if (ctx && typeof def.destroy === "function") {
        try { def.destroy(ctx); } catch (e) { report("cleanup-failed", `${def.id} destroy() threw: ${e && e.message}`, def.id, e); }
      }
      const provider = providers.get("animation");
      for (const h of Array.from(rec.animations)) {
        try { if (provider) provider.cancel(h); } catch (e) { report("cleanup-failed", `${def.id}: cancelling an animation threw: ${e && e.message}`, def.id, e); }
      }
      rec.animations.clear();
      for (const fn of rec.cleanups.splice(0).reverse()) {
        try { fn(); } catch (e) { report("cleanup-failed", `${def.id}: a cleanup threw: ${e && e.message}`, def.id, e); }
      }
      if (target && typeof target.removeAttribute === "function") target.removeAttribute("data-nb-scope");
      rec.status = "destroyed";
      instances.delete(rec.instanceId);
    }

    function stats() {
      let subscriptions = 0, eventListeners = 0, animations = 0;
      for (const r of instances.values()) { subscriptions += r.counts.subscriptions; eventListeners += r.counts.listeners; animations += r.animations.size; }
      let totalListeners = 0;
      for (const s of listeners.values()) totalListeners += s.size;
      return { live: instances.size, subscriptions, animations, listeners: totalListeners, resourceListeners: eventListeners };
    }

    return {
      ResourceError,
      provide, has, register, resolve, mount,
      events: { on, emit },
      onError(fn) { errorHandlers.add(fn); return () => errorHandlers.delete(fn); },
      diagnostics() { return diag.slice(); },
      stats,
      destroyAll() { for (const r of Array.from(instances.values())) teardown(r, null, null); },
      satisfies,
    };
  }

  // ---- adapters for the plugins that already exist ----------------------

  // Reactive State: NEWBARU.reactive provides the "state" capability.
  function bindReactive(rt, R) {
    rt.provide("state", {
      read: (name) => R.get(name),
      subscribe: (name, fn) => R.watch(name, fn),
    }, { replace: true });
  }

  const api = createRuntime();
  api.createRuntime = createRuntime;
  api.bindReactive = bindReactive;

  root.NEWBARU = root.NEWBARU || {};
  root.NEWBARU.resources = api;
  if (typeof module !== "undefined" && module.exports) module.exports = api;
})(typeof window !== "undefined" ? window : globalThis);

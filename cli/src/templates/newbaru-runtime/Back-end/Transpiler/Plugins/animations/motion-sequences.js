// motion-sequences.js — orchestration across elements/presets
// (`@useLib animations.sequences`), built entirely on motion-core.js's own
// public `play()`/`wait()` — nothing here reaches into core's internals,
// same "real example of what a third party could also build" spirit as
// motion-sequences.js was for motion-core.js. Two combinators:
//
//   Animations.stagger(["a","b","c"], "fadeIn", [], { delay: 80 })
//     -> plays the same preset on each element, delay*index apart.
//
//   Animations.chain("hero", [
//     { preset: "slideUp" },
//     { preset: "pulse", modifiers: ["strong"] },
//   ])
//     -> plays each step on one element in order, waiting for each to
//        finish before starting the next.
//
// Both return a Promise that resolves once everything's done, so they
// compose with each other and with a plain Animations.play() call the same
// way any Promise does.

(function (global) {
  "use strict";

  const Animations = global.Animations;
  if (!Animations) {
    console.error("motion-sequences.js: motion-core.js must be loaded first (add @useLib animations.core).");
    return;
  }

  function stagger(elementIds, presetName, modifiers, opts) {
    const delay = (opts && typeof opts.delay === "number") ? opts.delay : 80;
    return Promise.all(
      elementIds.map((id, i) => Animations.wait(delay * i).then(() => Animations.play(id, presetName, modifiers || [], opts)))
    );
  }

  async function chain(elementId, steps) {
    for (const step of steps) {
      await Animations.play(elementId, step.preset, step.modifiers || [], step.params);
    }
  }

  Animations.stagger = stagger;
  Animations.chain = chain;
})(typeof window !== "undefined" ? window : typeof global !== "undefined" ? global : this);

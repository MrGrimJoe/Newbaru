# Motion: `fx` (part of the `animations` plugin)

Motion animates ordinary page elements: bounce a card, slide a heading in, stagger a list.
It is part of the `animations` plugin, next to the 3D scene grammar and `backdrop`.

```
require animations
load animations.core
load animations.easings
load animations.presets

@heroCard fx slide-up smooth distance=40px duration=600ms
@title    fx shake strong duration=400ms
```

## Syntax

```
@<elementId> fx <preset> [<modifier>...] [distance=<n>px] [duration=<n>ms|s]
```

- `<elementId>`: the `id` of a real element on the page.
- `<preset>`: always the first word after `fx`.
- Modifiers: the first one that names a registered easing picks the curve; anything else is
  passed to the preset (most presets understand `subtle` and `strong`, `spin` understands
  `double`).
- `distance` and `duration` are optional. `duration` defaults to 500 ms and is handled by the
  engine, not by individual presets.

## What is built in

| Kind | Names |
|---|---|
| Presets | `bounce`, `shake`, `fade-in`, `fade-out`, `slide-up`, `slide-down`, `spin`, `pulse` |
| Easings | `linear`, `smooth` (ease-in-out cubic), `back` (overshoots), `elastic`, `bounce` |
| Sequences | `Animations.stagger(ids, preset, modifiers, { delay })` and `Animations.chain(id, steps)`; both return a Promise |

Every preset is a small pure function of `(easedProgress, modifiers, params)`, so reading
`motion-presets.js` is the quickest way to write your own.

## Libraries

Motion's browser code is split so a page only loads what it uses:

```
load animations.core        # the engine (needed by everything below)
load animations.easings     # the curves
load animations.presets     # the preset catalog
load animations.sequences   # stagger() and chain()
```

`load animations.presets` on its own also stages `core`, because presets refuse to run without it.

## JavaScript

`fx` compiles to a call you can also make yourself:

```js
Animations.play("heroCard", "slideUp", ["smooth"], { distance: 40, duration: 600 });
Animations.registerPreset("wiggle", (t, modifiers, params) => ({ /* ... */ }));
Animations.registerEasing("snap", (t) => t < 0.5 ? 0 : 1);
await Animations.wait(300);
```

## Not done yet

Motion does not yet honour `prefers-reduced-motion`, cancel a running animation, or arbitrate
two animations that touch the same CSS property; see
[the ecosystem roadmap](../design/ECOSYSTEM-ROADMAP.md), phase 4.

# Lantern Jetty

A night breakwater on the pixelcore engine. The keeper walks the jetty, trims the three lamp wicks on the way, and
lights the beacon at the far end. Nothing in the frame is painted light: the key, the fill, the four lamps, the haze and
the bloom are computed by the renderer, then snapped to the plan's 55-colour palette.

- **Frame**: 480x270 internal, shown at whole-number scale. **Level**: 960x270 (two screens), camera follows.
- **Engine**: pixelcore 0.2.0, vendored at `pixel/vendor/pixelcore` (MIT, see `pixel/VENDOR.md`).
- **Level data**: `plan.json` — planes, shapes, forms, materials, lights and motion. The play plane's slabs are also
  the collision grid, so what looks solid is solid.

## Run it

```powershell
just pixel-serve        # prints a URL; open /games/lantern-jetty/
# or, through the arcade (bun + web/node_modules):
just web-serve           # then http://127.0.0.1:11258/pixel/games/lantern-jetty/
just pixel-verify        # the gate: boot, tour, win marker, screenshots, selfTest
```

Query parameters: `?autoplay=1` hands the keeper to the tour, `?verify=1` stops the page's own loop (the gate's mode),
`?seed=n` reseeds the world, `?view=light|albedo|normal|depth` shows a debug view.

## The rule

The beacon lights only when every wick is trimmed **and** the keeper is at the door. `winRule()` in `main.js` is that
rule as a pure function; `selfTest()` checks four cases (no wicks, all wicks but away from the door, two of three at the
door, all three at the door). The gate asserts each wick checkpoint during the tour, not just the final position.

## What falls short (measured by `round.mjs`, not guessed)

The art is at blockout level, and these are open:

- **Flat sky**: one colour holds ~44% of the frame (the engine's ceiling for a "plain" region is 2.5%). It needs 2-4
  large value steps or a form for the key to model.
- **Flat planes**: the sea and the town band carry no normals (`0%` of their px), so every lamp pool and the key wash
  over them as one value. They need `formPlane`/`formRelief` and a pattern that survives the level of detail.
- **Lamps read as discs**: the lamp bodies sit at emissive 110 but bloom wider than a small lamp should; the bodies
  need to be smaller and the bloom tighter.
- **Figure**: the keeper's face does not read at 1x (hair, skin and eye on one value under this light), and body/head
  lose contrast against the stone behind them.
- **Motion**: ~8% of the screen changes at a still camera (the engine asks for 45%+); the sea flow is below the
  threshold and the sky has nothing moving.

To work on these: `node ../../vendor/pixelcore/scripts/round.mjs` from this folder (it reads the clock in
`.t0`, shows crops and prints one `NEXT` block), then `shot.mjs --strict` for the error check and `record.mjs --check`
once there is motion worth measuring.

## Files

```
game.json      slug, title, category (Pixel art), family (pixelcore), win marker, thumb checkpoint, step budget
plan.json      the level: size, scene, palette, planes, shapes, light, motion, regions
main.js        the game: plan -> blockout -> grid -> hero -> sim -> contract (window.__gamecraft)
index.html     the canvas; no fonts, no external files
shots/         one screenshot per checkpoint, written by the gate
verify.json    the last gate result (same shape as the three.js family)
thumb.png      the beacon checkpoint, used by the arcade card
```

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

The art is at blockout level. Latest round: **open items 7 → 5**, flat area **44.4 % → 28.8 %** of the frame.

- **Sky**: one colour still holds 28.8 % (a 480x84 band at the top; the engine's ceiling for a "plain" region is
  2.5 %). The fix that worked was a *plain* box on the `sky` plane — no `edge`, flat form, `pattern: none` — which the
  engine paints in seven bands (`isSkyBox` in `blockout.js`). Anything with an edge, an ellipse or a pattern stops
  being a sky box and renders as a mass: that is why two earlier cloud attempts read as holes/slabs. A custom
  `paint/backdrop.js` stage (`cloudBank`, `puffMass`, `fogBank`) is the next lever.
- **Sea and town are one tone**: 100 % of their normals point one way, so each is a single lit value. `form.ridged`
  and `form.facet` in the plan were measured as no-ops here (identical numbers before and after); the plan path leaves
  their normal strength at the default. The fix is `formRidged`/`formRelief` with an explicit `tilt`/`depth` over them
  in code, or a second surface for thickness.
- **Beacon tower**: a bright 1 px outline traces its whole silhouette, and the door reads as a black rectangle.
- **Lamps**: bodies at emissive 110 bloom wider than a small lamp should.
- **Motion**: ~8 % of the screen changes at a still camera (the engine asks for 45 %+).

To work on these: start the server at the track root (the games import `../../vendor`, so the game folder cannot be
its own root), then run the engine's look loop from this folder:

```powershell
cd pixel; node vendor/pixelcore/scripts/serve.mjs --port 0 --detach
cd games/lantern-jetty; $env:PX_PORT="<the port>"
node ../../vendor/pixelcore/scripts/round.mjs "http://127.0.0.1:<port>/games/lantern-jetty/index.html" --gpu swiftshader
```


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

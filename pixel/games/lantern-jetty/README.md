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

The art is at blockout level. Latest round: **open items 7 → 5**, largest single-colour region **44.4 % → 12.7 %**
of the frame, flat 9×9 area **94 % → 70 %**.

- **Sky**: the largest plain region is now 12.7 % (a 480x44 band at the centre, down from 44.4 %). Three things work
  together: a *plain* box on the `sky` plane — no `edge`, flat form, `pattern: none` — which the engine paints in seven
  bands (`isSkyBox` in `blockout.js`); a second, darker sky box over the top 30 % so the upper bands step too; and a
  `clouds` bake stage on the same layer using `Plate` + `cloudBank` from `paint/backdrop.js` (lit cap, body, underside,
  painted as tone indices so haze and the snap keep them). Anything with an edge or an ellipse on the sky plane stops
  being a sky box and renders as a mass — that is why two earlier cloud attempts read as a hole and a slab.
- **Sea and town are one tone**: the plan's `ridged` period was under the 3 px floor at pitch 72° (8 px foreshortens to
  2.5 px, so the ridges were silently dropped). Widening it to 0.065 moved the *mid plane* to 86 % normals / 1.58 stops
  and the *far plane* to 70 % / 1.34 — but the `normal` view still shows the sea band as one normal, so that gain is the
  breakwater and the posts, not the water. `form.ridged` on the sea itself is still not reaching the frame; the next
  attempt should paint the sea in code with `formRidged(formPlane(...), { period: >= 3 / cos(pitch), tilt, depth })` and
  check `--view normal`, not the summary line.
- **Beacon tower**: a bright 1 px outline traces its whole silhouette, and the door reads as a black rectangle.
- **Lamps**: bodies at emissive 110 bloom wider than a small lamp should.
- **Motion**: ~8 % of the screen changes at a still camera (the engine asks for 45 %+). Three routes were measured:
  the plan's `motion` rows are inert on this page (raising sea flow 0.004 → 0.012 changed **0.00 % of px** between two
  rounds); `createWaterSurface` was tried and **reverted** — added to the play-plane life it draws over the jetty and
  the keeper (at `depth` 4 it reads as a warm rail; at 24 % of the frame it swallows the lower third); and
  `createAmbience` + `createParticles` spray works but at 1–2 px marks it barely moves the cover metric. What is in
  the game now: one spray type, seven point emitters along the breakwater, drawn through `ps.drawInto`. The real fix is
  a water or mist treatment behind the play plane (parallax/plane anchored, not in `sim.life`'s foreground pass), which
  is a session of its own.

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
main.js        the game: plan -> blockout -> grid -> hero -> sim -> contract (window.__gamecraft); the `clouds` stage
               paints the sky bank with Plate + cloudBank on the plan's own banded sky box
index.html     the canvas; no fonts, no external files
shots/         one screenshot per checkpoint, written by the gate
verify.json    the last gate result (same shape as the three.js family)
thumb.png      the beacon checkpoint, used by the arcade card
```

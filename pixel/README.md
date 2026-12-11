# Pixel track (`pixel/`)

Pixel-art games on the [pixelcore](https://github.com/xikhar/pixelcore) engine: a zero-dependency WebGL2 renderer
that computes light (key, fill, lamps, cast and contact shadow, haze, bloom) and snaps the lit frame to a deliberate
palette. The engine is vendored, not installed from npm, so a clone builds and gates with nothing but Node and Chrome.

This is a **runtime of its own**, not a corner of the three.js family: `GameKind::Pixel` in the catalog, its own folder,
its own gate, its own label (`pixelcore`) and its own sidebar group (`Pixel art`).

## Layout

```
pixel/
  vendor/pixelcore/     upstream engine + scripts (see VENDOR.md; do not hand-edit)
    engine/             146 ES modules, entry `pixelcore.js`
    scripts/            harness.mjs (CDP driver), serve.mjs (static server), round/shot/record/refkit/node-run
    pages/              the engine's first page per deliverable (still, loop, game, character, ui)
  games/<slug>/         one game: index.html, main.js, plan.json, game.json, CHEATSHEET.md, README.md
  scripts/verify.mjs    the gate (writes games/<slug>/verify.json, thumb.png, shots/)
```

The arcade (`web/serve.ts`) also serves this tree at `/pixel/...`, so `gamecraft-play` / the desktop Play button open
`http://127.0.0.1:11258/pixel/games/<slug>/`. The modules are ES imports, so a game cannot be opened from `file://`.

## The page contract (shared with the web family)

Every game exports `window.__gamecraft`:

| member | does |
|---|---|
| `ready` | true after the first settled frame |
| `state()` | `{ ready, steps, won, failed, checkpoints, log, autoplay, win_marker, ...scene.inspect() }` |
| `autoplay()` | hands control to the game's own tour (a pilot, a solver, a scripted route) |
| `step(n)` | runs `n` fixed ticks, stopping early at a new checkpoint; returns `state()` |
| `render()` | draws the current state |
| `selfTest()` | optional pure check of the game's rules, no browser needed |

`?verify=1` must stop the page's own loop (no rAF, no audio, no saves) so the gate owns time. `?autoplay=1` starts the
tour for a human watching. The win marker is printed to the console (`GameCraft: ...`) and named in `game.json`.

That is exactly the contract `web/scripts/verify.ts` enforces, which is why the Rust catalog reads both families with
one parser: `pixel/scripts/verify.mjs` writes `verify.json` in the same shape.

## Gate

```powershell
just pixel-verify                       # every pixel game
just pixel-verify-one lantern-jetty     # one game (node pixel/scripts/verify.mjs lantern-jetty)
```

What it proves: the page boots in headless Chrome with zero console errors and zero page exceptions; the tour wins
inside `step_budget` from `game.json`; the named win marker was printed; `selfTest()` passes when present; a thumbnail
and one screenshot per checkpoint land in the game folder. It fails the run when any of those is false.

Defaults: SwiftShader (`PX_GPU=auto` tries the GPU first). On this machine the hardware ANGLE/D3D11 path fails to link
the engine's `composite` program (`link failed for composite:` with an empty log) while SwiftShader compiles it, so
`auto` would be slower and less deterministic for no gain. Set `PX_GPU=hardware` to insist.

## Adding a game

1. Scaffold in a scratch folder, not in `pixel/games/`: `node vendor/pixelcore/scripts/new-project.mjs <slug> --kind game --size 480x270`
   copies its own `engine/`; you want the shared one. Copy `index.html`, `main.js`, `plan.json` and `DECISIONS.md` out
   and delete the copy.
2. Plan first: `node vendor/pixelcore/scripts/refkit.mjs plan --template --size WxH --kind game > brief.json`, fill it in,
   then `plan --brief brief.json --out plan.json`. `PLAN:` lines in that output are the frame's first faults; fix them
   before writing code.
3. `main.js` starts as the engine's `assets/pages/game.js` (a plan-driven platformer: collision from the plan's slabs,
   hero, camera, pilot) and keeps the contract block at the bottom. Add the game's own rule as a pure function so
   `selfTest()` can prove it. Point its import at the shared copy:
   `../../vendor/pixelcore/assets/engine/pixelcore.js` (upstream's scripts resolve the engine at
   `vendor/pixelcore/assets/engine`, which is why that folder keeps the `assets/` level).
4. `game.json`: `slug`, `title`, `category`, `family: "pixelcore"`, `entry`, `experiment`, `win_marker`,
   `thumb_checkpoint`, `step_budget`.
5. Look, then gate: `node vendor/pixelcore/scripts/round.mjs` is the engine's own look loop (crops, measures, one `NEXT`
   block). It is the fastest way to see what is wrong; `shot.mjs --strict` is the error check.

## Honest state

- The pipeline is real and gated: vendored engine, harness, server, gate, contract, catalog kind, CLI/desktop/MCP
  wiring, arcade route.
- The art is **not** at the level of pixelcore's gallery. `lantern-jetty` renders as a blockout: the sky is one flat
  band, the sea and town planes carry no normals, lamps bloom into discs, and the hero's face does not read. Its
  README lists the open look items; `round.mjs` names the same ones with numbers.

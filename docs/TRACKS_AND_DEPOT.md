# GameCraft - Game Tracks, Depot & Verification

Back to [README.md](../README.md).

## What you get

`new` writes a minimal but complete Godot project:

```text
depot/games/snowy-mountain-pass/
  project.godot      # open this in Godot 4.4
  main.tscn          # the generated scene
  spec.json          # the model's description, the input to the compiler
  scripts/           # player, camera, runtime
  icon.svg
```

The hand-built depot games additionally carry `lint.json`, `trace.json`,
`commands.jsonl`, `thumb.png`, `play.gif` and a `README.md`. The prompt path does
**not** produce those yet - no thumbnail, no recorded replay, no per-game lint
dump. That gap is real and not hidden here.

## Is the output actually any good?

Checked, not assumed. `just verify-depot` boots every Godot depot game in Godot
and requires its win line:

```text
11 of the long-standing 15 games win
4 unproven: breakout, flappy, topdown-shooter, tower-place
sokoban-vault (added 2026-11-07): not gated yet
```

All 15 boot with zero engine errors. The four that do not win are documented with
their specific cause in the Depot section below - they are broken designs, not
unverified guesses, and the gate stays red to say so.

## The demo games

`depot/games/` (16 Godot projects), `web/games/` (19 browser games) and
`bevy/games/` (maze, murmuration, toy-railway) are the proof, not the product -
examples of what the pipelines emit, each with a trace recording or a verify
proof and something playable. The interesting use is generating your own.

## Depot

`depot/games/` holds 15 standalone Godot 4.4 projects. Each carries `project.godot`,
`main.tscn`, `scripts/`, `lint.json`, `trace.json`, `commands.jsonl`, `thumb.png`,
`play.gif` and a `README.md`; the two produced from a spec also carry `spec.json`.

Three gates per game, enforced by the forge:

1. `scene_lint` reports 0 findings (collision shapes, signal targets, resource ids, camera).
2. The Rust trace replay reaches the goal within 600 frames, using the same constants the GDScript exports.
3. `godot --headless --path depot/games/<slug> --quit-after 240` prints no ERROR/WARNING.

Plus a byte-identical re-export: the forge builds each game twice and refuses a
non-identical scene. **Never hand-edit `depot/`** - regenerate it with `just forge`.

### Win verification, and why it is red

Booting is not winning. `just verify-depot` replays each game in Godot and requires
the win line its runtime prints (`goal reached`, `puzzle solved`, `door opened, win`,
or `all hostiles down`).

The catalog shows this engine run and nothing else: `gamecraft-cli verify godot/<slug>` writes
`verify.json`, with a fingerprint of the scene and scripts, so the pass expires when they change.
A game with only a Rust replay (`trace.json`) shows as "simulation only", not as a pass.

16 of 20 win (2026-12-22): driving, flight, night-forest, platformer, runner,
snowy-mountain-pass, maze, pong, sokoban, chessboard-move and the six 2D jump-and-runs.

The four that do not are unproven, not broken - all boot with zero errors:

| Game | What is missing |
|---|---|
| `breakout` | The paddle tracks the ball, so every return is dead straight; the ball clears its own column then loops. Bricks are destructible, but 20 is unreachable. |
| `flappy` | Closed-loop altitude hold added; the bird still dies on pipes before x=55. |
| `topdown-shooter` | Bullet pool fixed (it was empty - the runtime filtered on invisibility), enemies die, but it stalls at 5 of 9. |
| `tower-place` | No placement policy; enemies never enter tower range. |

## Browser games (three.js family)

`web/` is another, deliberately different track. The depot's rule is "the model
writes a spec, never code". The web family breaks it: the model writes the whole
game as a static three.js page, the way recent frontier models do well. What can
still be asserted is asserted:

```powershell
cd web; bun install
just web-serve     # http://127.0.0.1:11258/
just web-verify    # headless boot, zero console errors, self-play must win
```

Eighteen games across six categories (descriptions live in each game's
`game.json`; the full playable list is the arcade index itself):
**Calm puzzles** (bento, gassi, kintsugi, organ-builder,
shadow-sculpture), **Puzzle** (minesweeper, sudoku classic/color/letters),
**Board classics** (hnefatafl), **Seek and find** (hoshi, spot-the-difference,
tidy-the-room, where-is-benny), **Worlds and sims** (kaffeehaus,
lantern-river, mossbrook), **Detective** (detective-case). Every game ships
`game.json` plus a headless `verify.json` proof (all `won: true`);
detective-case is metadata-only for now - it has no playable page yet.

Player cheat sheets: `web/games/mossbrook/CHEATSHEET.md` (with walkthrough),
`web/games/kaffeehaus/CHEATSHEET.md` (every number in the sim). Developer cheat
sheet: `web/CHEATSHEET.md`.

The gate proves a game loads, its systems behave along a scripted tour, and it can
be finished. It does not prove it is fun. See `web/README.md`.

## Pixel art (pixelcore family)

`pixel/` is a fourth track: pixel-art games on the vendored
[pixelcore](https://github.com/xikhar/pixelcore) engine (MIT). It is a different
engine and a different discipline from the three.js family - the frame is composed
from depth planes, surfaces (shape, form, material) and light operators, and the
renderer computes the light rather than accepting painted shade - so it is its own
catalog kind (`pixel`, label `pixelcore`, group `Pixel art`), not a corner of `web/`.

```powershell
just pixel-serve    # prints a URL for pixel/games/<slug>/
just pixel-verify   # headless boot, self-play win, screenshots, selfTest (Node 22+, no npm packages)
```

One game so far: **Lantern Jetty** (`pixel/games/lantern-jetty/`) - the keeper
trims three wicks and lights the beacon; 480x270, two screens, four computed lamps.
Its art is blockout level and its README lists exactly what is open. Provenance,
upstream commit and the Windows findings are in `pixel/VENDOR.md`; the track's
contract and how to add a game are in `pixel/README.md`.

## Claymation (`clay/` family)

`clay/` is a fifth track: 12fps stop-motion clay games on the vendored
[fournarin/claymation](https://github.com/fournarin/claymation) kit (v1.7.0, MIT)
and local Three.js (`web/node_modules/three`). It is its own catalog kind
(`clay`, label `claymation`, group `Claymation`) served by the local arcade under
`/clay/games/<slug>/` and verified headlessly with Chrome + SwiftShader:

```powershell
just clay-verify    # headless boot, self-play win, screenshots, selfTest (Node 22+, vendored claymation)
```

Three verified games (`3/3` passing `verify.json`):
- **Clay Meadow** (`clay/games/clay-meadow/`): sculpted clay fox hopping across pond stepping stones to light 3 terracotta lanterns at dusk.
- **Slow-Rise Harmony** (`clay/games/slow-rise-harmony/`): Japanese squishy (*teihanpatsu*) viscoelastic timing puzzle - stagger 4 pastries of different rebound speeds so they finish rising on the exact same beat.
- **Mochi Tower** (`clay/games/mochi-tower/`): delayed-compression squishy stacking where lower pastries slowly compress and tilt under weight.

Provenance and upstream commit are in `clay/VENDOR.md`; track contract in `clay/README.md`.

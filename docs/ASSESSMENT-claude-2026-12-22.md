# GameCraft assessment, 2026-12-22

- Author tag: Claude (Claude Opus 5.6, Claude Code harness, claude.ai remote session linked to Goliath)
- Repo state: `main` at `ee82961`, tree clean except the untracked local `board.json`
- Previous: `ASSESSMENT-claude-2026-11-07.md`

## Method and its limits

Ran the headless Godot gate on all 14 forge games and captured 13 Godot games in a window without autoplay,
75 frames each. Looked at one stored picture per web and Bevy game. The web, Bevy and 2D jump-and-run gates were
not rerun today; their status is the recorded one. Nobody has played any game by hand for this: feel, difficulty
and controllers are still unjudged. The start screens of Uhrwerk, Kodama and Nachtzug without autoplay were not
captured either.

## Verdict

GameCraft holds two collections of very different quality. The Bevy games, most three.js games and the 2D
jump-and-runs look and behave like games. The older Godot forge games are engine tests with a win condition. The
catalog shows both with the same green "pass", and for the forge games that pass does not come from the engine.

## 1. False green (fix first)

The catalog's Godot status is read from `trace.json`, the Rust replay. In real Godot today, 9 of 14 forge games win:

| Game | Catalog | Engine today | Why |
|---|---|---|---|
| flight | pass | does not start | `textures/barn_pbr.png` was committed on 2026-11-07 without its `.import` file; the scene fails to load |
| breakout | pass | no win | no in-engine autopilot reaches the win |
| flappy | pass | no win | same |
| topdown-shooter | pass | no win | same |
| tower-place | pass | no win | same |

- Flight: in a scratch copy one `godot --headless --import` created the missing file and the game then won with no
  errors. Section 2.5 of the November assessment warned about this texture.
- The other four were already listed as missing autopilots in October. A trace pass is a claim about the Rust sim,
  so the catalog should say "sim only" until the engine agrees.
- `gamecraft-cli verify maze` silently picks the Bevy maze; the Godot one with the same slug cannot be named. The
  Godot maze does win when run directly.
- `detective-case` is listed as a game but has only two JSON files and no page. `jenga`, `rubiks` and `trichess` are
  plan files.

## 2. The games as a player sees them

- **Strong:** Uhrwerk, Kodama, Nachtzug, Toy Railway (Bevy); Mossbrook, Kaffeehaus, Rosette, Kintsugi, Lantern
  River (three.js); Lantern Jetty (pixelcore).
- **Good, needs polish:** the six 2D jump-and-runs, Murmuration, Hnefatafl, Hoshi, Spot the Difference, Tidy the
  Room, Orgelbauer, Kage-e, Gassi, Where is Benny, Sokoban (Godot, ten levels).
- **Works, plain:** Bento (small box on an empty green field), the three Sudokus and Minesweeper (small board in a
  large dark page), Bevy Maze.
- **Placeholder look:** breakout, pong, flappy, driving, topdown-shooter, tower-place, chessboard-move, maze, runner,
  platformer, night-forest, snowy-mountain-pass. Flat boxes, no title or controls on the start screen. The shooter's
  opening view is a dark square with one dot.
- **Thumbnails:** most forge thumbnails are nearly black, because the rasterizer's view box misses the scene.

## 3. Missing across the good games

- **Sound.** Uhrwerk, Kodama, Nachtzug, Toy Railway and all 2D jump-and-runs are silent. `synth.rs` and `audio.rs`
  already exist and only Maze and Murmuration use them. A clocktower game without a tick is the clearest gap.
- **Human play.** Every gate is a bot. The stairs bug of 2026-12-13 passed every gate and was found by Sandra.
- **Level map** for Rosette and Sokoban, as Uhrwerk, Kodama and Nachtzug have.

## 4. Repository

Two old branches are left: `agent/opencode-trellis2` (1 unmerged commit) and `reconcile/trellis-onto-main` (2 unmerged
patches), both from early November. They need a look and then deletion, by the single-trunk rule. Not touched.

## 5. Games inside Overte, Resonite and VRChat

No Bevy or Godot game can run inside these platforms: each is its own engine and process. What does work is keeping
the rules in our process and letting the world be the display. `gamecraft-sim` has no dependencies and no renderer,
so the rules of Uhrwerk, Kodama, Nachtzug, Toy Railway and Murmuration already run without Bevy.

| Platform | three.js games | Bevy games | What limits it |
|---|---|---|---|
| Overte | Web entity in the world | GLB models placed and moved through the XRCraft bridge, clicks sent back by an entity script | 20 web entities per domain |
| Resonite | desktop stream only (no in-world browser found) | meshes and slots over ResoniteLink | host only, no GLB files, importer drops UVs and vertex colours; XRCraft's driver has never run live |
| VRChat | video only | separate Unity world with Udon scripts | nothing can be pushed in from outside; our tooling does not build worlds |

Fit per game:

- **Best:** Uhrwerk (moves on a tick, a modest number of parts) with the visitor standing on the tower; Nachtzug
  and Toy Railway as a table or a walk-in layout; Sokoban, Hnefatafl and Rosette as boards.
- **Jump-and-runs:** export the level as solid geometry and let the visitor's own avatar run it.
- **Poor:** Kodama and Murmuration live, with hundreds to 20,000 creatures. Better as particles or a baked loop.

Missing pieces: a GLB exporter for the Bevy games' procedural meshes (`gamecraft-cli gltf` reads Godot scenes only), a
small host that steps a sim and sends changes to XRCraft, and a click path back. Multiplayer comes free in the sense
that all visitors see the same world, but the rules then need a turn order or a shared player.

Pilot: Uhrwerk floor 1 in the local Overte sandbox.

## 6. Proposed order

Points 1 and 2 were done the same day; see the changelog.

1. Honest status: add the barn `.import`, read the engine result in the catalog, accept `godot/maze`, drop
   `detective-case` from the list until it exists.
2. Sound for the four silent Bevy games and the jump-and-runs.
3. Decide on the twelve placeholder games: rebuild a few properly, move the rest to an "engine tests" shelf.
4. Overte pilot with Uhrwerk floor 1.
5. A wandering playtest bot that presses keys like a careless person and reports where it gets stuck.

# GameCraft — Architecture, Spatial Compiler & Crates

Back to [README.md](../README.md).

## Why "spatial compiler"

The name describes the plumbing, not the pitch.

A language model asked to "write a game" will invent function names that do not
exist and produce GDScript that fails on line 3. So the model here never writes
code. It writes data. GameCraft then:

1. **Validates** the data (supported archetype, positive sizes, reachable goal).
2. **Compiles** it deterministically into Godot scene text - same spec, same bytes,
   every run.
3. **Verifies** the result: lint the scene, replay the level in Rust, then boot
   Godot and require the win line to print.

A hallucinating model can therefore produce a *rejected spec*. It cannot produce a
broken scene, because the compiler is the only thing that writes scenes.

## What the AI actually controls

| Dial | Effect |
|---|---|
| `theme` | six colours: sky, horizon, ground, platforms, player, coins |
| `physics` | run speed, jump impulse, gravity - this is the "game feel" |
| `level` | ground slabs, floating platforms, coin positions, goal distance |
| `maze` | size (odd 7-25) and seed - a deterministic perfect maze |
| `title` / `slug` | name and folder |

A full example is committed at `depot/games/snowy-mountain-pass/spec.json`.

## Building blocks

| Crate | Role |
|---|---|
| `gamecraft-core` | Node graph, transforms, AABB, collision matrix. No graphics deps; compiles to `wasm32-unknown-unknown`. |
| `gamecraft-commands` | Undoable command stack for every scene mutation. |
| `gamecraft-godot` | Deterministic `.tscn`/`.tres` parser **and serializer**, UID hashing, lint rules. |
| `gamecraft-sim` | Deterministic gameplay sims: kinematic stepper, BFS maze and crate solvers, and the seeded multi-threaded flock sim behind Murmuration. |
| `gamecraft-replay` | `.gcraft` replay documents: game, config (seed and level), input log, recorded result. `verify` re-simulates from scratch and compares status, ticks and a state hash, so edited inputs, a swapped seed or changed rules are caught. Maze and murmuration. Examples in `docs/replays`, gate `just replays-check`. |
| `gamecraft-forge` | Game builders, `GameSpec` validation and compilation, the LLM front end, thumbnail rasterizer, economy and Steam asset generators. |
| `gamecraft-gltf` | Deterministic glTF 2.0 export (`.glb` or embedded `.gltf`): hierarchy, primitive meshes shared by geometry, PBR colours, lights, camera. Also owns the primitive tessellation the desktop viewport draws. Gate: `just gltf-gate` (Khronos validator + three.js render). |
| `gamecraft-trellis` | Image-to-3D prop pipe (TRELLIS.2 sidecar, plan-only without a Linux/CUDA box): L1 types + driver, CLI `trellis plan \| assets \| execute`, MCP `asset.trellis`. See `docs/TRELLIS2.md`. |
| `gamecraft-bevy` | GameCraft games on Bevy 0.20 on top of `gamecraft-sim`: headless logic plugin plus an optional windowed renderer (`render` feature). Games: a 29x29 maze that plays itself, Murmuration (20 000 starlings, hawks, pillars, a flare), and the Toy Railway (two-level timetabled model railway; `just railway-gate`), all with procedural sound (`audio` feature, clips synthesised in `synth.rs`, `--mute` or `GAMECRAFT_MUTE=1` to silence; gate runs are muted). Catalog entries live in `bevy/games/<slug>/`. The Nekomimi VRM viewer (phase 1: orbit, ground, path plumbing) lives here too, behind the `vrm` feature. `just sounds` renders every effect to `docs/sounds/` (WAV, spectrogram PNG, loudness table) and `just sounds-check` fails if those files are stale. Gates: `just bevy-gate`, `just murmuration-gate`. |
| `gamecraft-mcp` | MCP stdio server, dual-era (stateless `2026-07-28` with `server/discover`, plus the `initialize` handshake for `2025-11-25` back to `2026-07-28`): scene tools `scene_lint`, `spatial_query`, `scene_inspect`, `export_scene`; catalog tools `game_list`, `game_report`, `game_verify`, `game_create`; opt-in `scene_verify`. Every result is a one-sentence summary plus `structuredContent`; failures are `isError` results that say what to do next. Also hosts `catalog`, the game catalog shared with CLI and desktop. See `docs/MCP_CLIENTS.md`. Also the command registry (`commands [--json]`, `describe <id>`, `run --cmd 'id={json}'`; `id=@file.json` reads params from a file) and MCP tools `list_commands`, `describe_command`, `run_command`, `replay_record`, `replay_verify`, `replay_info`, `board_show`, `board_move`, `board_add_idea`, `board_remove_idea` (17 commands in all). No arguments or `mcp` still means stdio. Status against the Craft app contract: `docs/CRAFT_CONTRACT.md`. |
| `gamecraft-cli` | `lint`, `query`, `uid`, `forge`, `new`, `export`, `gltf <scene> [--out]` / `gltf --depot-out <dir>`, plus catalog parity `list [--filter] [--json]`, `report <slug> [--json]`, `verify <slug> [--timeout] [--json]`. Also `commands`, `describe`, `run --cmd` (the same registry as the MCP server). |
| `gamecraft-desktop` | `egui`/`wgpu` app. **Library** mode (default): card grid of all Godot, three.js and Bevy games by category, detail card with description, last gate result, cheat sheet, Play / Watch demo / Run tests / Open folder; `/` filter, arrows, Enter. **Editor** mode: scene tree, shaded viewport, inspector, lint, trace scrubber, undo/redo; the side panels and the depot/scene and inspector/findings splits are draggable (View > Reset layout). Light/dark toggle, Ctrl+wheel UI zoom, golden-PNG tests (`egui_kittest`). |

Games are **compiled from a spec, never hand-written in GDScript** - that is what
makes the byte-identical depot gate possible.

## Monetisation (Phase 8)

`gamecraft-forge::economy` models monetisation as a deterministic state machine and
synthesises a store asset bundle. Both are library APIs today; exposing them as CLI
subcommands and MCP tools is the next step, not a claim of this release.

- `economy_lint(&EconomySpec)` flags faucet-dominant economies, missing or late
  scarcity (target is day 4), undecoupled currency tiers, inverted or late pity
  (past 90 pulls), and a missing $0.99 starter anchor.
- `simulate(&EconomySpec, seed)` - seeded, reproducible day-by-day balances with
  pity-ramped pulls.
- `write_steam_bundle(slug, title, out)` - 20 files: trading cards, emoticons,
  profile backgrounds, 4K wallpapers, badge definition, Supporter Edition manifest,
  cloud-save JSON Schema, soundtrack.

**Honest scope note:** the soundtrack is `soundtrack.wav` (mono PCM generated in
process). Real FLAC needs an encoder this crate does not carry, so the manifest names
the file that exists. Wallpapers are generated gradients - placeholder-grade.

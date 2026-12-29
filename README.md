# GameCraft

![Rust](https://img.shields.io/badge/rust-workspace-orange?logo=rust)
![Godot 4.4](https://img.shields.io/badge/Godot-4.4-478cbf?logo=godotengine&logoColor=white)
![Bevy 0.20](https://img.shields.io/badge/Bevy-0.20-232326)
![MCP stdio](https://img.shields.io/badge/MCP-stdio-purple)

**Describe a game in a sentence. Get a Godot 4 project you can open, play, and edit.**

```powershell
gamecraft-cli new --prompt "a snowy mountain pass at dusk, hard jumps" --provider local
```

That runs a language model (a local Ollama model by default) which writes a small
JSON description of a game: sky colours, jump strength, where the platforms and
coins go, how far the goal is. GameCraft validates that description, compiles it
into a real Godot scene, boots Godot headless, and checks the game can actually be
finished. If it can't, you get a failure, not a broken level.

The output is a normal Godot project folder. Open `project.godot` in the editor,
press F5, or hit Start Game in the desktop viewer.

Godot is one of five tracks in the same library: **Godot** (`depot/games/`,
compiled from specs and booted headless), **three.js browser games**
(`web/games/`, served locally and verified headless), **Bevy sims**
(`bevy/games/`, native executables), **pixelcore games** (`pixel/games/`,
pixel art rendered by a vendored WebGL2 engine that computes light instead of
painting it), and **Claymation games** (`clay/games/`, 12fps stop-motion clay
rendered with vendored `fournarin/claymation` + local Three.js). 22 + 19 + 6 + 1 + 3 and counting. The prompt path (`new`) targets Godot only.

## The desktop app

Library (`F2`): card grid of every game with detail card, gate result, and cheat sheet.
Board (`F4`): kanban (`Backlog` to `Approved`, one lane per runtime; also via `gamecraft-cli board` and MCP `board.*`).
Editor (`F3`): scene tree, `wgpu` viewport, inspector, and live lint.

![GameCraft library](docs/screenshots/desktop-library.png)
![GameCraft board](docs/screenshots/desktop-board.png)
![GameCraft editor](docs/screenshots/desktop-editor.png)

Rendered offscreen from the real shell with `cargo test -p gamecraft-desktop docshots -- --ignored` (Vulkan; DX12 skipped due to WARP device loss on Goliath).

## Install

> **Operator Guide & Crate Docs:** See [`HELP.md`](HELP.md) for the full operator guide and links to all 12 crate/app sub-READMEs (`crates/*/README.md` and `apps/*/README.md`).

Tell Claude, Cursor, Antigravity, or OpenCode: **Install gamecraft from github sandraschi.**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install-craft.ps1
```

Installs the Windows app and CLI (Start Menu shortcut + user `PATH`). `-RegisterClients` registers the MCP exe with installed IDEs (`-Clients cursor,claude-desktop` limits the list; `-Mcpb` installs the Claude Desktop extension bundle).

## Quickstart

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# gates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo check -p gamecraft-core --target wasm32-unknown-unknown

# make a game from a prompt (local Ollama by default) or from a spec
cargo run -p gamecraft-cli -- new --prompt "night forest, hard jumps"
cargo run -p gamecraft-cli -- new --from-spec depot/games/snowy-mountain-pass/spec.json

# verify depot, launch desktop viewer, web arcade, or MCP server
just depot-godot && just verify-depot
cargo run -p gamecraft-desktop
cd web; bun install; bun run serve   # http://127.0.0.1:11258/
cargo run -p gamecraft-mcp           # stdio
```

`new` needs neither Godot nor a GPU (compiles, lints, and replays in Rust). You need **Godot 4.4** on `PATH` (or `GAMECRAFT_GODOT`) to play or run depot gates, and **Ollama** for `--provider local`.

## What it cannot do yet

- **Eight archetypes on the prompt path** (`platformer`, `runner`, `pong`, `maze`, `flight`, `driving`, `chess`, `talk`); unsupported genres are rejected explicitly rather than silently falling back. The remaining depot genres (`breakout`, `flappy`, `sokoban`, `sokoban-vault`, `shooter`, `tower-place`) are hand-built; `flappy` stays unwired until it proves an in-engine win.
- **No auto-generated thumbnails/replays on `new`:** hand-built depot games carry `lint.json`, `trace.json`, `commands.jsonl`, `thumb.png`, `play.gif`, and `README.md`; the prompt path does not emit those yet.
- **Model caveats:** `gemma4:12b` works locally; `qwen3.8:27b` crashes Ollama (socket reset, 420 s timeout - do not use). Cloud providers are wired but only tested against a stub.

## Documentation & Sub-READMEs

| Guide | What it covers |
|---|---|
| [docs/ARCHITECTURE_AND_CRATES.md](docs/ARCHITECTURE_AND_CRATES.md) | Why "spatial compiler", AI dials, all 12 workspace crates, Monetisation (Phase 8) |
| [docs/TRACKS_AND_DEPOT.md](docs/TRACKS_AND_DEPOT.md) | Output layout, Godot depot & win verification (11/15 green, 4 unproven), three.js web arcade, pixelcore track |
| [docs/KLABAUTERMANN.md](docs/KLABAUTERMANN.md) | The clumsy playtester: plays the Bevy campaigns badly on purpose and reports what breaks |
| [docs/CONTROLS_AND_SETTINGS.md](docs/CONTROLS_AND_SETTINGS.md) | Keyboard/gamepad/viewer controls, `~/.gamecraft/config.json`, per-game `settings.json` |
| [docs/NEW_GAME.md](docs/NEW_GAME.md) | Spec format, providers, measured model limits |
| [docs/MCP_CLIENTS.md](docs/MCP_CLIENTS.md) | Wiring `gamecraft-mcp` into Claude, Cursor, Antigravity, OpenCode |
| [docs/PRD.md](docs/PRD.md) & [docs/CRAFT_CONTRACT.md](docs/CRAFT_CONTRACT.md) | Product requirements & Craft app contract status |
| [docs/LLM_AS_GAME_DESIGNER.md](docs/LLM_AS_GAME_DESIGNER.md) | Model-as-game-designer methods, asset libs, social VR, licensing |
| [web/README.md](web/README.md) & [web/CHEATSHEET.md](web/CHEATSHEET.md) | three.js browser arcade and adding a web game |
| [pixel/README.md](pixel/README.md) & [pixel/VENDOR.md](pixel/VENDOR.md) | Vendored `pixelcore` track and Windows findings |
| [clay/README.md](clay/README.md) & [clay/VENDOR.md](clay/VENDOR.md) | Vendored `fournarin/claymation` v1.7.0 stop-motion track and `just clay-verify` gate |
| [HELP.md](HELP.md), [AGENTS.md](AGENTS.md), [CHANGELOG.md](CHANGELOG.md) | Operator guide, repo rules/gates, release history, `KIBITZ.md` audit trail |

## Status - does today / next week / non-goals

- **Does today:** v0.14.0, 10 crates + CLI + desktop + web arcade; 246+ test fns; 17+ docs files; 22 Godot + 19 web + 6 Bevy + 1 pixelcore + 3 claymation games (`clay-meadow`, `slow-rise-harmony`, `mochi-tower`); sentence -> verified playable Godot (`new` -> `verify` -> `report`/`export`).
- **Next week:** `serve` decision (persistent session + snapshot polling); canonical-engine note (Godot-first?); 3 recipes stay green.
- **Non-goals:** not Bevy-and-Godot forever - canonical note pending; no LLM in the verify path.

## Lineage - the Storytold craft-app pattern

Storytold ArtCraft ([storytold/artcraft](https://github.com/storytold/artcraft) - "the IDE for artists") was the starting point. The 16 craft apps in the Storytold stable each ship one binary that is both the human CLI and the agent MCP server (stdio), headless-first, with `run.json` + report artifacts. That modus operandi and harness is what this repo implements; the code here is independent, the pattern is shared.

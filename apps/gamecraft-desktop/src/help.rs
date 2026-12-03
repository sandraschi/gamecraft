//! The Help menu's windows: the `GameCraft` guide (a manual for making games, not
//! just playing them), keyboard shortcuts, project files and docs, licenses and
//! notices, and About.
//!
//! The guide only describes commands that exist; `tests` check the commands and
//! files it names against the CLI, the registry and the repo.

use crate::state::DesktopState;
use std::path::{Path, PathBuf};

/// Guide topic: first walkthrough.
pub(crate) const TOPIC_WALKTHROUGH: usize = 1;
/// Guide topic: making a new game (overview of the three paths).
pub(crate) const TOPIC_MAKE: usize = 2;

/// One guide page.
pub(crate) struct Topic {
    /// Title in the topic list.
    pub(crate) title: &'static str,
    /// Body in a tiny markup: `## ` heading, four-space indent = command or code,
    /// `- ` bullet, blank line = paragraph break.
    pub(crate) body: &'static str,
}

/// The guide, in reading order.
pub(crate) const TOPICS: [Topic; 11] = [
    Topic {
        title: "What GameCraft is",
        body: GUIDE_WHAT,
    },
    Topic {
        title: "First walkthrough",
        body: GUIDE_WALK,
    },
    Topic {
        title: "Making a new game",
        body: GUIDE_MAKE,
    },
    Topic {
        title: "Godot game from a prompt",
        body: GUIDE_GODOT,
    },
    Topic {
        title: "three.js web game",
        body: GUIDE_WEB,
    },
    Topic {
        title: "Bevy game",
        body: GUIDE_BEVY,
    },
    Topic {
        title: "Demo runs, gates, replays",
        body: GUIDE_GATES,
    },
    Topic {
        title: "The scene editor",
        body: GUIDE_EDITOR,
    },
    Topic {
        title: "Agents: CLI and MCP",
        body: GUIDE_AGENTS,
    },
    Topic {
        title: "Board and skins",
        body: GUIDE_BOARD,
    },
    Topic {
        title: "Where things live",
        body: GUIDE_FILES,
    },
];

const GUIDE_WHAT: &str = "GameCraft is a workbench for making games and proving they work. The library you see is the output of that work, not a store: every game in it was made here, by the forge, by a model writing a spec, or by a model writing a whole browser game, and every one carries a gate result that says whether it was last proven to boot and to be winnable.

## Three runtimes, one catalog
- Godot 4 games live in depot/games/<slug>/. They are generated from a spec by the forge; never hand-edit them, regenerate them.
- three.js games live in web/games/<slug>/. A model writes the whole game; the gate drives it in a headless browser.
- Bevy games live in bevy/games/<slug>/ with their code in crates/gamecraft-bevy.

## What a gate proves
A gate is a scripted run without a human: the game must boot with no errors and reach its own win marker inside a step budget. Many games also run a self-test that compares a good bot, a random bot and an idle bot, which proves that decisions matter. A gate does not prove that a game is fun. Play it.

## The same commands everywhere
The desktop app, the command line (gamecraft-cli) and the MCP server share one command registry. Anything in Commands or the command palette (Ctrl+Shift+P) is the same call an agent makes over MCP.";

const GUIDE_WALK: &str = "Ten minutes from opening the app to changing a scene.

## 1. Pick a game
The games sidebar on the left lists every game by category. Click a category title to fold it; View > Collapse All Categories folds them all. Ctrl+B hides the sidebar and a thin strip stays to bring it back. Type in the filter (or press /) to search titles, slugs and categories.

## 2. Read its card
In Library mode (F2) the right panel shows the selected game: description, last gate result, when it ran, and the player cheat sheet with goal and controls.

## 3. Play, then watch it play itself
- Play (Enter, or double-click) starts it: web games open in your browser through the local arcade server, Godot and Bevy games in their own window.
- Watch Demo runs the same game with its built-in autoplay. This is the scripted tour the gate uses, played visibly at real speed.
- Game > Stop Game closes a native game this window started. Games also close when GameCraft closes.

## 4. Prove it
Game > Run Tests runs the gate in the background and records the result in the game's verify.json. The card updates when it finishes.

## 5. Open the scene
Switch to Editor mode (F3). Selecting a Godot game loads its main.tscn: scene tree on the left, the 3D viewport in the middle, the inspector and the live lint findings on the right. Drag to orbit, scroll to zoom, click a finding to select its node.

## 6. Change something
Insert > a node type adds it under the selection; the inspector edits position and scale; Ctrl+Z and Ctrl+Y undo and redo. Lint findings update after every edit. File > Save As writes a new scene (generated depot scenes are not overwritten), File > Export glTF writes .glb or .gltf.

## 7. Make your own
Read Making a new game next.";

const GUIDE_MAKE: &str = "There are three ways to make a game, and they trade freedom against what can be proven.

## Godot from a spec (most proven)
A model, or you, writes a small JSON GameSpec: theme, physics and level layout. GameCraft compiles it into a Godot project and refuses it unless the level lints clean and its own autopilot can finish it. Today the only parameterised archetype is the platformer, so a new game here means a new level, look and feel, not a new mechanic. See Godot game from a prompt.

## three.js in the browser (most freedom)
A model writes the whole game as an HTML page with ES modules. Anything goes, and what can be asserted is narrower: it boots without errors, it wins its own scripted tour, and its self-test passes. See three.js web game.

## Bevy in Rust (native, deterministic)
A Rust binary on Bevy with a deterministic simulation and an autopilot. The most code to write, the strongest replay story. See Bevy game.

## From this app
- File > New Game > From spec file picks a GameSpec JSON and opens the game.create command with it in the palette; press Run there.
- Commands > Library > Create Game with no spec returns the spec format guide.
- The prompt path (a model designing the spec) is the command line: gamecraft-cli new --prompt.

When a new game exists, View > Rescan Games picks it up, and Run Tests proves it.";

const GUIDE_GODOT: &str = "## From a prompt
    gamecraft-cli new --prompt \"night forest, tricky jumps\"
--provider auto (the default) tries a local Ollama, then LM Studio. With an API key you can choose --provider openai or --provider anthropic; --model and --endpoint override the defaults.

## From a spec, no model
    gamecraft-cli new --from-spec tests/fixtures/night_forest_spec.json
The same compile, the same checks; this is also how the model path is tested.

## What the model may decide
Only the spec: slug, title, archetype (platformer), theme colours, physics (speed, jump, gravity) and the level (ground slabs, platforms, coins, goal). It never writes GDScript; GameCraft builds the nodes, scripts and autoplay itself.

## What is enforced
- slug is lowercase letters, digits and dashes (it becomes a folder name)
- ground slabs have a positive width; platforms sit high enough for the player to land
- the level must be completable: the gap-detecting autopilot runs in Rust first, and a failure goes back to the model with the reason and the furthest point reached, once

The result lands in depot/games/<slug>/ with lint.json, trace.json, thumb.png and play.gif. Full notes: docs/NEW_GAME.md.";

const GUIDE_WEB: &str = "## Make the folder
1. web/games/<slug>/index.html with an import map that maps three to /vendor/three/three.module.js.
2. game.json with slug, title, win_marker, thumb_checkpoint and step_budget (and a category so the sidebar can file it).
3. Expose window.__gamecraft with ready, state(), autoplay(), step(n), render() and optionally selfTest(). The shared helper games/_shared/gc.js implements this contract, the fixed-step loop and the verify mode for you.
4. Print the win marker when the scripted tour wins.

## Run the gate
    cd web
    bun install
    node scripts/verify.ts <slug>
Node 24, not Bun: Playwright hangs under Bun. The gate needs zero console errors, the win marker inside the step budget, and selfTest().pass when present. It writes verify.json, thumb.png and one screenshot per checkpoint to shots/.

## Then look
Open shots/ and look at every picture. Two harness bugs were only ever found that way. Add a CHEATSHEET.md for players with numbers taken from the code, and when a tour passes first time, add a negative self-test that proves the mechanic it avoids actually bites.

## Play it
    bun run serve
serves the arcade on http://127.0.0.1:11258/. Add ?autoplay=1 to a game URL to watch its tour. Developer reference: web/CHEATSHEET.md.";

const GUIDE_BEVY: &str = "Bevy games are Rust binaries in crates/gamecraft-bevy (for example src/bin/maze.rs, built as gamecraft-bevy-maze with the render feature). The catalog entry is bevy/games/<slug>/game.json:
    { \"title\": \"Bevy Maze\", \"category\": \"Puzzles\", \"bin\": \"gamecraft-bevy-maze\", \"profile\": \"dev\", \"win_marker\": \"goal reached\" }

## Rules
- Game rules tick at a fixed rate, so a run is reproducible.
- The binary accepts --autoplay: Watch Demo and the gate run it that way, and it must print the win_marker.
- Play starts an already built binary; an unbuilt game reports the exact cargo build command instead of compiling inside the app.

Logic tests run without a renderer: cargo test -p gamecraft-bevy.";

const GUIDE_GATES: &str = "## Demo runs
Watch Demo is the game's own scripted tour or autopilot, played visibly. Web games open with ?autoplay=1, Godot games start with GAMECRAFT_AUTOPLAY=1, Bevy games with --autoplay.

## Gates
Run Tests (or gamecraft-cli verify <slug>) runs the same tour headless and records pass or fail in verify.json. Web gates also keep screenshots per checkpoint; Godot gates boot the engine headless to a win marker.

## Replays
A replay (.gcraft) keeps a game's seed, config and every input, plus a hash of the result. Commands > Replay > Record runs a built-in autoplay and saves it; Replay > Verify re-simulates it and must reach the same result; Replay > Info reads the header without simulating. The palette prefills each command's parameters.

## Health check
    gamecraft-cli doctor
checks every catalog entry and the tools (bun, node, cargo, godot) and reports what is missing.";

const GUIDE_EDITOR: &str = "Editor mode (F3) is for Godot scenes.

- Scene tree (left): every node; a red [n] badge counts lint findings on it.
- Viewport (centre): drag to orbit, scroll to zoom. View toggles shaded meshes, AABB boxes, collision colours, the frustum and ground axes.
- Inspector (right): position and scale are editable; every edit is a command, so Ctrl+Z and Ctrl+Y undo and redo it.
- Findings (right, below): the live scene lint. Click one to select its node.
- Trace (bottom): the last 60 frames of camera and selection; scrub back with the arrows.

File > Save refuses generated depot scenes because they are rebuilt by the forge; use Save As for your own copy. Saving also refuses a scene that would not lint clean, so a working file is never replaced by a broken one.";

const GUIDE_AGENTS: &str = "Everything here is also scriptable.

## Command line
    gamecraft-cli help
    gamecraft-cli list
    gamecraft-cli describe <slug>
    gamecraft-cli play <slug>
    gamecraft-cli demo <slug>
    gamecraft-cli verify <slug>
    gamecraft-cli new --prompt \"...\"
    gamecraft-cli commands
gamecraft-cli run --cmd 'id={json}' runs any registry command, exactly as the palette does.

## MCP server
gamecraft-mcp speaks MCP over stdio to any client (Claude, OpenCode, Cursor). It serves the registry as tools plus each game's cheat sheet as a resource. Starting games over MCP is off unless GAMECRAFT_MCP_ALLOW_LAUNCH=1 is set. Client setup: docs/MCP_CLIENTS.md.";

const GUIDE_BOARD: &str = "Board mode (F4, or the Board button in the top bar) shows every game as a kanban card, one swimlane per runtime: Godot, three.js and Bevy.

## Columns
- Backlog: ideas, and games you parked.
- Building: made, never gated.
- Testing: the last gate failed; the card shows why.
- Verified: the last gate passed.
- Approved: you played it by hand and signed it off.

A game sits in its gate column until you drag it elsewhere. The rules keep a placement honest: nothing goes to Verified or Approved without a passing gate, and an approved game drops back to Testing as soon as its gate fails. Dragging a game back to its gate column clears the hand placement. Ctrl+Z on the board undoes a move.

## Ideas
Type a title in the new idea box and press Enter (or Add idea): an idea card lands in Backlog. Ideas can move between Backlog and Building and between lanes; they cannot be tested until the game exists. Click an idea to delete it from the header. Double-click a game card to open it in the Library.

Placements and ideas are saved in board.json at the repo root, so they travel with the repo and agents can read the plan.

## Making an idea
Select a Godot idea and press Make game: its title goes to the model as the prompt, the forge builds the GameSpec it writes and replays the level to the goal, exactly as gamecraft-cli new --prompt does. When the game exists the idea leaves the board and the new game's card is selected. The model comes from Edit > Preferences. three.js and Bevy ideas are made by hand or by an agent (see their guide pages); an agent that builds a game with game.create can pass the idea's id, and the idea leaves the board when the game is written.

## Agents and the command line
The same board, with the same rules, is in the CLI and the registry (so MCP and the palette too):
    gamecraft-cli board
    gamecraft-cli board move godot/maze approved
    gamecraft-cli board idea a lighthouse keeper in a storm
    gamecraft-cli board drop idea:3
The registry commands are board.show, board.move, board.add_idea and board.remove_idea.

## Skins
View > Skin picks one of nine skins; Skin Settings sets the card frame, the backdrop, its intensity and whether it animates. The default is Baroque Velvet & Gold with the damask backdrop and ornate double-border frames. View > Interface Theme > Light switches to Daylight Studio, Dark back to your last dark skin. The choice is saved per user in %LOCALAPPDATA%\\gamecraft\\skin.json.";
const GUIDE_FILES: &str = "- depot/games/<slug>/: generated Godot projects (project.godot, main.tscn, lint.json, trace.json, thumb.png, play.gif)
- web/games/<slug>/: three.js games (index.html, game.json, CHEATSHEET.md, verify.json, shots/)
- bevy/games/<slug>/game.json and crates/gamecraft-bevy: Bevy games
- docs/: design notes, NEW_GAME.md, MCP_CLIENTS.md, PRD.md, TIERED_PLAN.md
- AGENTS.md: rules for anyone (human or agent) changing the repo

Help > Project Files & Docs lists and opens them.";

/// Help window visibility and the guide's current page.
#[derive(Debug, Default)]
// One independent open flag per Help window (the standard's five plus the guide);
// not a state machine, which is what this lint looks for.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Help {
    /// Guide window open.
    pub(crate) guide_open: bool,
    /// Current guide page (index into [`TOPICS`]).
    pub(crate) topic: usize,
    /// Keyboard shortcuts window open.
    pub(crate) shortcuts_open: bool,
    /// Project files and docs window open.
    pub(crate) docs_open: bool,
    /// Licenses and notices window open.
    pub(crate) licenses_open: bool,
    /// About window open.
    pub(crate) about_open: bool,
}

impl Help {
    /// Open the guide, optionally on a given page.
    pub(crate) fn open_guide(&mut self, topic: Option<usize>) {
        self.guide_open = true;
        if let Some(t) = topic {
            self.topic = t.min(TOPICS.len() - 1);
        }
    }
}

/// Draw whichever help windows are open.
pub(crate) fn windows(state: &mut DesktopState, ctx: &egui::Context) {
    guide_window(&mut state.help, ctx);
    shortcuts_window(&mut state.help.shortcuts_open, ctx);
    docs_window(state, ctx);
    licenses_window(&mut state.help.licenses_open, ctx);
    about_window(state, ctx);
}

/// Render one guide body in the tiny markup.
pub(crate) fn render_body(ui: &mut egui::Ui, body: &str) {
    for line in body.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(head).strong().size(16.0));
        } else if let Some(code) = line.strip_prefix("    ") {
            ui.label(egui::RichText::new(code).monospace());
        } else if let Some(item) = line.strip_prefix("- ") {
            ui.horizontal_wrapped(|row| {
                row.label("  -");
                row.label(item);
            });
        } else if line.trim().is_empty() {
            ui.add_space(4.0);
        } else {
            ui.label(line);
        }
    }
}

fn guide_window(help: &mut Help, ctx: &egui::Context) {
    if !help.guide_open {
        return;
    }
    let mut open = true;
    egui::Window::new("GameCraft Guide")
        .open(&mut open)
        .default_size([760.0, 520.0])
        .show(ctx, |ui| {
            egui::containers::Panel::left("guide_topics")
                .resizable(false)
                .default_size(200.0)
                .show(ui, |list| {
                    for (i, topic) in TOPICS.iter().enumerate() {
                        if list
                            .selectable_label(help.topic == i, topic.title)
                            .clicked()
                        {
                            help.topic = i;
                        }
                    }
                });
            let topic = TOPICS.get(help.topic).unwrap_or(&TOPICS[0]);
            egui::ScrollArea::vertical()
                .id_salt(("guide_body", help.topic))
                .auto_shrink([false, false])
                .show(ui, |body| {
                    body.heading(topic.title);
                    body.separator();
                    render_body(body, topic.body);
                    body.add_space(8.0);
                    body.horizontal(|row| {
                        if help.topic > 0 && row.button("Previous").clicked() {
                            help.topic -= 1;
                        }
                        if help.topic + 1 < TOPICS.len() && row.button("Next").clicked() {
                            help.topic += 1;
                        }
                    });
                });
        });
    help.guide_open = open;
}

fn shortcuts_window(open: &mut bool, ctx: &egui::Context) {
    if !*open {
        return;
    }
    egui::Window::new("Keyboard Shortcuts")
        .open(open)
        .default_size([520.0, 520.0])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Menu shortcuts");
                egui::Grid::new("shortcut_grid")
                    .striped(true)
                    .num_columns(2)
                    .show(ui, |grid| {
                        for s in crate::shortcuts::SHORTCUTS {
                            grid.monospace(s.text);
                            grid.label(action_label(s.action));
                            grid.end_row();
                        }
                    });
                ui.add_space(8.0);
                ui.strong("Registry commands (open the palette on that command)");
                egui::Grid::new("registry_grid")
                    .striped(true)
                    .num_columns(2)
                    .show(ui, |grid| {
                        for spec in gamecraft_mcp::registry::COMMANDS {
                            if let Some(keys) = spec.shortcut {
                                grid.monospace(keys);
                                grid.label(spec.label);
                                grid.end_row();
                            }
                        }
                    });
                ui.add_space(8.0);
                ui.strong("Other keys");
                egui::Grid::new("other_grid")
                    .striped(true)
                    .num_columns(2)
                    .show(ui, |grid| {
                        for (keys, what) in crate::shortcuts::OTHER_KEYS {
                            grid.monospace(keys);
                            grid.label(what);
                            grid.end_row();
                        }
                    });
            });
        });
}

/// Human label of a shortcut's action.
fn action_label(action: crate::menu::Action) -> &'static str {
    use crate::menu::Action as A;
    match action {
        A::OpenScene => "Open scene",
        A::Save => "Save",
        A::SaveAs => "Save as",
        A::ExportGltf => "Export glTF",
        A::Quit => "Quit",
        A::Undo => "Undo",
        A::Redo => "Redo",
        A::Preferences => "Preferences",
        A::ToggleSidebar => "Show / hide the games sidebar",
        A::ShowLibrary => "Library mode",
        A::ShowEditor => "Editor mode",
        A::ShowBoard => "Board mode (kanban)",
        A::Guide => "GameCraft guide",
        A::Shortcuts => "This window",
        A::StopGame => "Stop the game started from here",
        _ => "",
    }
}

/// Repo docs worth opening, in reading order, that exist under `root`.
pub(crate) fn doc_files(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [
        "README.md",
        "HELP.md",
        "AGENTS.md",
        "CHANGELOG.md",
        "web/README.md",
        "web/CHEATSHEET.md",
    ]
    .iter()
    .map(|rel| root.join(rel))
    .filter(|p| p.is_file())
    .collect();
    if let Ok(entries) = std::fs::read_dir(root.join("docs")) {
        let mut docs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        docs.sort();
        out.extend(docs);
    }
    out
}

/// Open a file or folder with the system's default handler.
fn open_path(path: &Path) -> Result<(), String> {
    let opener = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open {}: {e}", path.display()))
}

fn docs_window(state: &mut DesktopState, ctx: &egui::Context) {
    if !state.help.docs_open {
        return;
    }
    let mut open = true;
    let mut message: Option<String> = None;
    egui::Window::new("Project Files & Docs")
        .open(&mut open)
        .default_size([560.0, 480.0])
        .show(ctx, |ui| {
            let Some(root) = gamecraft_mcp::catalog::find_root(None) else {
                ui.label("No GameCraft repository found next to this program. Run it inside the repo or set GAMECRAFT_ROOT.");
                return;
            };
            ui.horizontal(|row| {
                row.label("Repository:");
                row.monospace(root.display().to_string());
                if row.small_button("Open folder").clicked() {
                    message = open_path(&root).err();
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for path in doc_files(&root) {
                    let rel = path
                        .strip_prefix(&root)
                        .map_or_else(|_| path.display().to_string(), |p| p.display().to_string());
                    ui.horizontal(|row| {
                        if row.button("Open").clicked() {
                            message = open_path(&path).err();
                        }
                        row.label(rel.replace('\\', "/"));
                    });
                }
            });
        });
    if let Some(m) = message {
        state.status = m;
    }
    state.help.docs_open = open;
}

/// Main components and their licences. Not a full dependency audit:
/// `cargo tree` lists every crate.
const NOTICES: [(&str, &str, &str); 11] = [
    (
        "egui / eframe",
        "MIT OR Apache-2.0",
        "this window and every widget",
    ),
    ("wgpu", "MIT OR Apache-2.0", "GPU rendering of the viewport"),
    ("glam", "MIT OR Apache-2.0", "vector and matrix maths"),
    (
        "serde / serde_json",
        "MIT OR Apache-2.0",
        "JSON for specs, gates and MCP",
    ),
    ("image", "MIT OR Apache-2.0", "thumbnails"),
    ("rfd", "MIT", "native open and save dialogs"),
    ("gilrs", "MIT OR Apache-2.0", "gamepad input"),
    ("Bevy", "MIT OR Apache-2.0", "native Bevy games"),
    (
        "Godot Engine",
        "MIT",
        "runs depot games; installed separately, not bundled",
    ),
    (
        "three.js",
        "MIT",
        "web games; from web/node_modules, not bundled here",
    ),
    (
        "Playwright",
        "Apache-2.0",
        "the web gate's headless browser (developer tool)",
    ),
];

fn licenses_window(open: &mut bool, ctx: &egui::Context) {
    if !*open {
        return;
    }
    egui::Window::new("Licenses & Notices")
        .open(open)
        .default_size([600.0, 460.0])
        .show(ctx, |ui| {
            ui.label(format!(
                "GameCraft {} is licensed {}.",
                env!("CARGO_PKG_VERSION"),
                env!("CARGO_PKG_LICENSE")
            ));
            ui.label("Safe Rust only: the workspace lints forbid unsafe code in every GameCraft crate (unsafe_code = \"forbid\").");
            ui.add_space(6.0);
            ui.strong("Main third-party components");
            egui::Grid::new("notices")
                .striped(true)
                .num_columns(3)
                .show(ui, |grid| {
                    for (name, licence, role) in NOTICES {
                        grid.label(name);
                        grid.monospace(licence);
                        grid.label(role);
                        grid.end_row();
                    }
                });
            ui.add_space(6.0);
            ui.label("This names the main components, not every transitive crate. For the full list run: cargo tree -p gamecraft-desktop");
            ui.label("Game assets generated by the forge, and the web games' code, are part of this repository and share its licence unless a game folder says otherwise.");
        });
}

fn about_window(state: &mut DesktopState, ctx: &egui::Context) {
    if !state.help.about_open {
        return;
    }
    let mut open = true;
    let counts = gamecraft_mcp::catalog::GameKind::ALL.map(|k| {
        (
            k.label(),
            state.depot_games.iter().filter(|g| g.kind == k).count(),
        )
    });
    egui::Window::new("About GameCraft")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading(format!("GameCraft {}", env!("CARGO_PKG_VERSION")));
            ui.label("A workbench for making games and proving they work: Godot 4, three.js and Bevy, one catalog, one command registry shared by this app, the CLI and the MCP server.");
            ui.separator();
            ui.monospace(format!(
                "commit   {} ({})",
                option_env!("GAMECRAFT_GIT_SHA").unwrap_or("unknown"),
                option_env!("GAMECRAFT_GIT_DATE").unwrap_or("unknown date")
            ));
            ui.monospace(format!("licence  {}", env!("CARGO_PKG_LICENSE")));
            ui.monospace(format!("renderer {}", state.adapter_label));
            let games: Vec<String> = counts.iter().map(|(l, n)| format!("{n} {l}")).collect();
            ui.monospace(format!("games    {}", games.join(", ")));
            ui.separator();
            ui.label("100% safe Rust (unsafe code is forbidden by the workspace lints).");
        });
    state.help.about_open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `gamecraft-cli <word>` the guide names is a real subcommand.
    #[test]
    fn guide_names_only_real_cli_commands() {
        let real = [
            "lint",
            "query",
            "uid",
            "forge",
            "new",
            "list",
            "report",
            "verify",
            "gltf",
            "trellis",
            "trellis-setup",
            "commands",
            "describe",
            "help",
            "search",
            "random",
            "start",
            "play",
            "demo",
            "running",
            "stop",
            "doctor",
            "run",
            "export",
            "board",
        ];
        for topic in TOPICS {
            for (i, _) in topic.body.match_indices("gamecraft-cli ") {
                let word: String = topic.body[i + 14..]
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect();
                assert!(
                    real.contains(&word.as_str()),
                    "{}: gamecraft-cli {word} is not a command",
                    topic.title
                );
            }
        }
    }

    /// Registry commands the guide points at exist.
    #[test]
    fn guide_names_only_real_registry_commands() {
        for id in [
            "game.create",
            "replay.record",
            "replay.verify",
            "replay.info",
        ] {
            assert!(gamecraft_mcp::registry::find(id).is_some(), "{id} missing");
        }
        let menus: Vec<&str> = gamecraft_mcp::registry::COMMANDS
            .iter()
            .map(|c| c.menu)
            .collect();
        for menu in [
            "Library/Create Game",
            "Replay/Record",
            "Replay/Verify",
            "Replay/Info",
        ] {
            assert!(menus.contains(&menu), "registry menu {menu} missing");
        }
    }

    /// Repo paths the guide names exist (checked from the crate's own location).
    #[test]
    fn guide_names_only_real_paths() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for rel in [
            "docs/NEW_GAME.md",
            "docs/MCP_CLIENTS.md",
            "web/CHEATSHEET.md",
            "web/scripts/verify.ts",
            "web/games/_shared/gc.js",
            "tests/fixtures/night_forest_spec.json",
            "crates/gamecraft-bevy/src/bin/maze.rs",
            "bevy/games/maze/game.json",
            "depot/games",
            "AGENTS.md",
        ] {
            assert!(
                root.join(rel).exists(),
                "guide names {rel}, which does not exist"
            );
        }
        assert_ne!(doc_files(&root).len(), 0, "no docs found");
    }

    #[test]
    fn every_menu_shortcut_has_a_label_in_the_shortcuts_window() {
        for s in crate::shortcuts::SHORTCUTS {
            assert!(
                !action_label(s.action).is_empty(),
                "{} has no label",
                s.text
            );
        }
    }

    #[test]
    fn guide_has_no_em_dash() {
        for topic in TOPICS {
            assert!(!topic.body.contains('\u{2014}'), "{}", topic.title);
        }
    }
}

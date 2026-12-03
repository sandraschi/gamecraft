# gamecraft-desktop: craft standard conformance

Audit of `apps/gamecraft-desktop` against
`mcp-central-docs/standards/rust-artcraft/CRAFT_MENU_BAR_STANDARD.md`, the GameCraft
`PRD.md` section 3 and `TIERED_PLAN.md` tier 4. Audited and fixed 2026-12-02 (Claude).

## Before (2026-11-14 audit) and after

| Requirement | Before | After |
|---|---|---|
| File, Edit, View lead; Window, Help close the bar | File, Edit, View, Commands, Settings, Security, Help. No Window | File, Edit, View, Insert, Game, Commands, Window, Help |
| Domain menus in the middle | Commands only (one item) | Insert (add node), Game (play, demo, run tests, next/previous, settings, stop, open folder), Commands (palette plus every registry command) |
| Help: the five standard items | "About / controls" only | Command Palette, Keyboard Shortcuts, Project Files & Docs, Licenses & Notices, About GameCraft, plus the GameCraft Guide |
| Hovering switches between open menus | not checked | egui 0.37 `MenuBar` does it; `menu::tests::hovering_another_title_switches_the_open_menu` proves it |
| Shortcuts printed in menus | palette only | every bound item, from one table (`shortcuts.rs`) that also drives the keys and the shortcuts window |
| File: New, Open, Open Recent, Save, Save As, Export, Quit | Open, Reload, Save as, Export glTF, Quit | New Game (guide, or build from a spec file through `game.create`), Open Scene, Open Recent (persisted, 8), Reload, Save, Save As, Export glTF, Quit |
| Edit: Undo, Redo, Preferences | Undo, Redo, Add node, Reset camera; settings in their own menu | Undo, Redo, Select Scene Root, Preferences (Ctrl+,) |
| View: zoom items, theme submenu | overlays and Reset layout; zoom only by wheel or the % button; theme on a top-bar button | Library/Editor (F2/F3), Games Sidebar (Ctrl+B), Collapse/Expand All Categories, Rescan Games, Zoom In/Out/Reset, viewport overlays, Interface Theme submenu |
| Window: layout and panels | missing | Reset Panel Layout, Reset Camera, Games Sidebar, Command Palette, trace record/follow |
| No fake features | a "Security > Basic Auth Login" that accepted any non-empty name and password and protected nothing | removed |
| Help explains making games | three lines of editor tips | a ten-page guide: what GameCraft is, first walkthrough, making a new game, Godot from a prompt, three.js, Bevy, demo runs/gates/replays, the editor, CLI and MCP, where things live. Tests check every CLI command, registry command and repo path it names |
| Sidebar | two tiers (runtime, then group) with thumbnails, editor mode only, scene tree squeezed under it, not retractable | one narrow column (150-320 px), one tier of categories merged across runtimes, each foldable, folded ones also hidden in the grid and skipped by the arrow keys, retracts to a 26 px strip (Ctrl+B), in both modes, state persisted |

## Deliberate deviations

- Middle menus are `Insert`, `Game`, `Commands`, not `Insert`, `Modify`, `Commands`. The
  editor's only modification (transform) lives in the inspector; a `Modify` menu would
  hold nothing real. `Game` carries the domain's own verbs.
- File > Save refuses scenes under `depot/`: AGENTS.md says depot scenes are generated and
  never hand-edited. Save As writes a copy.

## Open gaps (not stubbed)

- Cut, Copy, Paste, Select All: the editor has no node clipboard. Menu entries that do
  nothing would be stubs, so they are absent until there is a clipboard.
- Headless `--smoke` (tier 4): not built.
- Tofu guard (`glyph_source_scan`): not built. The new UI uses ASCII arrows (`<`, `>`)
  for the sidebar buttons to stay inside the default font.
- Golden PNG refresh: the four wgpu snapshot tests (`library_*_matches_snapshot`,
  `viewport::*`) could not run on 2026-12-02: wgpu reports `Device(Lost)` when the tests
  request a device, on unchanged `main` as well. The library fixture renders with the
  sidebar closed, which keeps the existing goldens valid; they still need a run on a
  machine where the GPU test device comes up.
  Update 2026-12-02 (skins): the library cards now draw the skin's frame and backdrop, so the
  two `library_*` goldens are stale until that run happens.

## Skins and board (2026-12-02)

| Requirement | State |
|---|---|
| Skin choice under View, persisted per user | View > Skin (nine skins) and Skin Settings; `%LOCALAPPDATA%\gamecraft\skin.json` |
| Light and dark | Interface Theme Light = Daylight Studio, Dark = last dark skin |
| High contrast | skin text colours, weak text forced to the skin's secondary text colour |
| Kanban in the shell | Board mode F4, top-bar Board button, View > Board |
| Board drives the domain | columns follow the gate; Verified and Approved refuse without a passing gate |
| Board state shared with agents | `board.json` at the repo root |

Update 2026-12-03: all four wgpu snapshot tests pass with `WGPU_BACKEND=vulkan` (DX12 still
loses the test device); the two library goldens were regenerated with the skins.

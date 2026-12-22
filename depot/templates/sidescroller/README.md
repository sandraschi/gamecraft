# Sidescroller template

The source of GameCraft's hand-built 2D jump-and-runs (`depot/games/meadow-run`, `desert-dash`,
`moonwood-run`, `frost-ridge`, `castle-keep`). Unlike the rest of the depot these are not forge output:
copy this folder to `depot/games/<slug>`, edit `level.json`, and the level is generated at start.

`level.json`: `title`, `theme` (grass, sand, forest, snow, castle), `hero` (p1, p2, p3), `seed`, `acts`,
`act_length` (tiles per act), `difficulty` (1 to 3), `autorun`, and `verify_frames` (the headless gate's
frame budget; the game prints `goal reached` at the exit door).

The generator (`scripts/gen.gd`) lays out runs, steps, gaps, floating hops, spike beds, springs to high
ledges, moving platforms over wide pits, water with jumping fish, bridges, stairs and box stacks, with
slimes, snails and flies; checkpoints between acts. `scripts/player.gd` has coyote time, jump buffering
and variable jump height; `scripts/main.gd` builds the scene, parallax backdrop, HUD, pause and the
autoplay bot the gate uses. Keyboard, mouse-free, and any joypad (stick or d-pad, A jumps, Start pauses).

Sound: `scripts/sfx.gd` computes every effect and a tune (from the theme and seed) when the level starts, about
half a second of work; there are no audio files. M switches it off and on; headless runs and `GAMECRAFT_MUTE=1`
are silent.

Debug: `GAMECRAFT_AUTOPLAY=1` runs the bot; `GAMECRAFT_SHOT=<png>` with `GAMECRAFT_SHOT_AT=<seconds>` saves a
frame and quits; `GAMECRAFT_DUMP` and `GAMECRAFT_TRACE` (`"lo,hi"` columns) print the layout or a bot trace.

Art: Kenney Platformer Art Complete Pack, CC0 (`art/LICENSE.txt`).
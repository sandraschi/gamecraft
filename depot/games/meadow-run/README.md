# Meadow Run

A green meadow at noon: slimes, snails and bees, springboards, moving platforms over the creek and wooden bridges. The gentlest of the five runs.

A hand-built GameCraft 2D jump-and-run (Godot 4.4) made from `depot/templates/sidescroller`, not a forge
game: the level is generated at start from `level.json` (theme `grass`, seed 7, difficulty 1), three acts
of about 170 tiles with checkpoint flags between them and an exit door at the end. Art is the Kenney
Platformer Art Complete Pack (CC0, see `art/LICENSE.txt`).

Gate: headless Godot with `GAMECRAFT_AUTOPLAY=1`; a bot runs the level and prints `goal reached`.
`verify_frames` in `level.json` sets the frame budget; the result goes to `verify.json`.

# Moonwood Run

A forest at dusk under a blue moonlight tint: longer gaps, more flies and fish leaping from the ponds.

A hand-built GameCraft 2D jump-and-run (Godot 4.4) made from `depot/templates/sidescroller`, not a forge
game: the level is generated at start from `level.json` (theme `forest`, seed 3, difficulty 2), three acts
of about 170 tiles with checkpoint flags between them and an exit door at the end. Art is the Kenney
Platformer Art Complete Pack (CC0, see `art/LICENSE.txt`).

Gate: headless Godot with `GAMECRAFT_AUTOPLAY=1`; a bot runs the level and prints `goal reached`.
`verify_frames` in `level.json` sets the frame budget; the result goes to `verify.json`.

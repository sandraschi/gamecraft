# Castle Keep

Through a castle's stone halls: the longest run, with box towers, springs up to high ledges and every kind of enemy.

A hand-built GameCraft 2D jump-and-run (Godot 4.4) made from `depot/templates/sidescroller`, not a forge
game: the level is generated at start from `level.json` (theme `castle`, seed 21, difficulty 3), three acts
of about 170 tiles with checkpoint flags between them and an exit door at the end. Art is the Kenney
Platformer Art Complete Pack (CC0, see `art/LICENSE.txt`).

Gate: headless Godot with `GAMECRAFT_AUTOPLAY=1`; a bot runs the level and prints `goal reached`.
`verify_frames` in `level.json` sets the frame budget; the result goes to `verify.json`.

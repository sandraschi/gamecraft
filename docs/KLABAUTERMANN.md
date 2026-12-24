# Klabautermann, the clumsy playtester

Back to [README.md](../README.md).

The gates play every level perfectly. That proves a perfect player can win, and nothing about the rest of us: the
stairs that could not be walked up passed every gate and were found by hand. Klabautermann plays badly on purpose.

```powershell
just klabautermann                       # every level, all four ways of playing, one seed
just klabautermann --seeds 5             # more mistakes
just klabautermann --game uhrwerk --level 7 --persona leaner --seed 9
```

The report goes to `target/bevy/klabautermann.md`. The exit code is 1 when something is wrong.

## What he does

He presses keys for a minute per run, through Bevy's keyboard state and with the repeats Windows sends for a held
key. The map and the controls are therefore tested with the rules.

| Persona | Habit |
|---|---|
| `masher` | Hits any key, fast, often two at once |
| `leaner` | Leans on one direction and walks into every corner |
| `impatient` | Hammers the action keys, sometimes without letting go |
| `dreamer` | Presses something, opens the map, forgets about it for seconds |

Then a sober player takes over the game as it was left and has to finish the level. In Uhrwerk and Nachtzug he uses
the keyboard and the solver's answer; in Kodama the scripted spirit gives its orders directly.

## What he reports

- **Trouble:** a crash, a rule broken (standing on nothing, more loops than the budget), a level that can no longer be
  finished, a win that would not survive quitting, the map flickering, the game running on behind the map.
- **Dead ends** (Uhrwerk): how far the clock must be wound back before the floor can be won again. Not an error, and none has turned up so far.
- **Quiet keys:** how often a key that the help line offers changed nothing. Not an error, but a player who sees
  nothing happen thinks the game is broken.

## Watching a run

Level, persona, seed and length decide everything, so the seed is the replay. Every finding comes with its command:

```powershell
target\play\gamecraft-bevy-uhrwerk.exe --floor 1 --clumsy leaner:9 --clumsy-seconds 60
```

Keep your hands off the keyboard while it runs: your keys count too. The last line it prints ends in a fingerprint
in square brackets; the same run always has the same one. Neither he nor the sober player touches your saved progress.

## His own tests

`cargo test --workspace` leaves the renderer out and with it these tests. Run them with:

```powershell
cargo test --profile play -p gamecraft-bevy --features render --lib
```

## What he cannot tell

He sees state, not pictures, so an ugly or unreadable screen passes. Mouse, gamepad and sound are not tested, nor
are the Godot and three.js games, Murmuration or the toy railway. He has no idea whether a game is fun.

# Lantern Jetty — player cheat sheet

Numbers below come from `main.js` and `plan.json`, not from memory. Update this sheet when they change.

## Goal

Light the beacon at the far end of the jetty. The beacon only lights when **all three wicks are trimmed** and the
keeper stands at the door. Trimming happens by walking past a lamp post — there is no separate button.

## Controls

| key | does |
|---|---|
| Left / Right (or A / D) | walk |
| Up / Space (or W) | jump |
| Down (or S) | drop through a low ledge |
| `?autoplay=1` in the URL | the tour walks the level and trims every wick |

## The level

| thing | number |
|---|---|
| Internal frame | 480 x 270 px, whole-number scale, letterboxed |
| Level (scene) | 960 x 270 px, camera follows the keeper |
| Keeper height | 20 px (26 scaled units at a 360 px short side, raised to the face minimum) |
| Wicks | 3, at x = 168, 408 and 600 px of the level |
| Trim radius | 9 px either side of the post |
| Beacon door | x = 758 px; the win needs x >= 752 |
| Lamp colour | #ffb45a (path), #ffd9a0 (beacon), radius 15% / 20% of the short side |
| Palette | 55 planned colours; the page uses 121 of its 256 slots once lit ramps are mixed |
| Tour length on the gate | 360 ticks = 6.0 s of play (limit before it counts as failed: 5400 ticks = 90 s) |

## Gate checkpoints

1. `wick-1` — the keeper passes the first post
2. `wick-2` — the second
3. `wick-3` — the third
4. `beacon` — the door, and every wick trimmed

`selfTest()` proves the rule itself: no wicks, wicks but away from the door, two of three at the door (all lose), all
three at the door (win).

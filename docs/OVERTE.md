# Uhrwerk in Overte

`crates/gamecraft-overte` opens a floor of the clock tower as a place in
[Overte](https://overte.org): an octagonal shaft with a balcony, the landings hanging in it, the
gears turning below. Visitors stand on the balcony or walk out onto the landings, and point at a
landing to send the apprentice there. Everybody in the place plays the same game.

## Start

```
cargo run --release -p gamecraft-overte
```

Then, in Overte, go to `http://127.0.0.1:14122/world.json`. That opens the tower without a domain,
for yourself alone.

To put it into a domain, where several people meet, import the same file with XRCraft
(`D` is where the tower should stand):

```
xrcraft-mcp run overte.scene_import --args '{"url": "http://127.0.0.1:14122/world.json", "offset": [400, 60, 400]}'
```

The addresses inside the file are the ones it was fetched with, so for visitors on other machines
start the host with `--bind 0.0.0.0:14122` and import it by a name they can reach. There is no login:
whoever reaches the port can play, and can do nothing else.

| Option | Meaning |
|---|---|
| `--floor N` | Floor 1 to 4. The later floors need clutches, which have no control in the world yet |
| `--pace S` | Seconds per tick while the clock runs (default 1.5) |
| `--climb` | Go on to the next floor after a finished one. The landings change with it, so only the balcony is solid |
| `--export DIR` | Write the models as `.glb` files and exit |

## Playing

| What | How |
|---|---|
| Step | Point at a landing or bridge: the apprentice takes one step that way. A lamp or rail in the line of sight does not matter |
| Wait a tick | Point at the apprentice |
| Clock | The first button on the balcony lets the clock run by itself; steps then happen on the next tick |
| Wind back | Takes one tick back |
| Restart | The floor from the beginning |
| Falling | Whoever falls into the shaft is put back on the balcony |

## How it works

No Bevy runs in Overte. The rules (`gamecraft_sim::clockwork`) and the clock run in our process, and
Overte is the display:

- `scene.rs` builds the floor from boxes, cylinders and spheres, `glb.rs` writes them as binary glTF.
- `server.rs` serves models, sounds, sky and script over HTTP and the game over one WebSocket. After
  every tick it sends the poses of all moving parts before and after.
- `assets/world.js` is an entity script that each visitor's client runs. It draws the moving parts as
  local entities and blends from one pose to the next, so motion is smooth, nothing goes through the
  entity server, and visitors need no edit rights.
- The shaft and the landings are real entities of the world, because Overte collides avatars with
  those only.

A visitor can send a cell or the name of a button and nothing else.

## What has been tried

Overte 2026.10.1 on Windows, desktop client, world opened without a domain, 2026-12-24: the scene loads;
floor 1 was played to the end in par by scripted presses with the same filter as Overte's mouse, and a
second connection to the host confirmed every tick; the avatar stands on balcony, gangway and landing;
a fall is caught. XRCraft imported `world.json` into a local domain and the entities read back right.

Not tried: a hand on the mouse, a headset, two real visitors, the sounds (the test client was muted),
visiting the tower inside a domain. The bridges are drawn but not solid: the apprentice crosses them,
visitors cannot.

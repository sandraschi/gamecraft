# Rosette

Light puzzle in a dark cathedral. Sunlight comes in through lancet windows; mirrors, stained glass,
half-silvered glass and prisms bring it to the rose-window petals set into the walls, each in exactly
its colour (light adds: red and blue make violet). The big rose above the nave lights petal by petal
and blooms when the chapel is done.

Twenty chapels in five wings: the Nave (mirrors), the Glass Transept (stained glass), the Crypt
(half-silvered glass), the Bell Tower (prisms) and the Clock Chapel, where the sun moves and one layout
has to light the window at morning and at evening. Dark petals must stay dark; some wings hand out a
piece you do not need.

How the levels are made and proven:

- `optics.js` is the pure model (beam tracer, win check) and a beam-guided solver. A piece only matters
  where light reaches it, so the solver only tries cells a beam passes through; that search is complete.
- `tools/gen.mjs` builds each chapel by setting pieces into the light of an empty nave and turning the
  walls the light reaches into petals wanting that colour, so every chapel has an answer. The solver
  then proves its par (no layout with fewer pieces works) and counts its answers; a chapel that is too
  easy or has too many answers is redrawn. `node tools/gen.mjs --check` re-proves `levels.js`.
- The self-test in the gate runs the same proof for all twenty chapels in the browser.

Tour: plays every chapel through the screen from the stored answers (picks the piece in the tray,
clicks the floor, clicks to turn), sets the first mirror the wrong way round once to show the window
stays dark, and shows both hours of the first Clock Chapel. Checkpoints: dark-nave, wrong-way,
first-light, nave, glass, crypt, tower, both-hours, rose (all twenty at par).

`tools/show.mjs [id]` prints chapels as text.

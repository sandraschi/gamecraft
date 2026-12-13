// Rosette optics: the pure model. No three.js, no DOM, so the level tools (node)
// and the self-test (browser) run exactly the code the game runs.
//
// The board is a grid of cells: '#' stone (blocks light), '.' floor (a piece may
// stand there). Sources are lancet windows that send a beam of light in one
// direction; targets are rose-window petals that take the light they are hit
// by. Light is three bits, red 1, green 2, blue 4, so colours add like light:
// red and blue arriving at one petal make magenta.
//
// Pieces the player sets on the floor:
//   mirror    two orientations, '/' and '\', silvered on both sides
//   filter    stained glass of one colour (mask): passes only that light
//   splitter  half-silvered glass, '/' or '\': light goes straight on AND turns
//   prism     splits light into its colours: red turns left, green goes
//             straight, blue turns right (relative to the travel direction)
//
// A level may have several hours (the sun moves): one layout of pieces must
// make every petal show its colour at every hour. A petal that needs 0 at an
// hour must stay dark then.

export const RED = 1, GREEN = 2, BLUE = 4, WHITE = 7;
export const COLOR_NAMES = { 0: 'dark', 1: 'red', 2: 'green', 3: 'gold', 4: 'blue', 5: 'violet', 6: 'teal', 7: 'white' };

// x grows to the right, y grows downwards (rows of the grid text).
export const DIRS = [[1, 0], [0, 1], [-1, 0], [0, -1]]; // E S W N
export const DIR_NAMES = ['E', 'S', 'W', 'N'];
export const dirIndex = (name) => DIR_NAMES.indexOf(name);
const left = (d) => (d + 3) % 4;
const right = (d) => (d + 1) % 4;

// '/' turns E to N and S to W; '\' turns E to S and N to W.
const SLASH = [3, 2, 1, 0];      // indexed by incoming dir: E->N, S->W, W->S, N->E
const BACKSLASH = [1, 0, 3, 2];  // E->S, S->E, W->N, N->W

/** Piece kinds and how many orientations each has. Filters carry their colour in the kind. */
export const KINDS = {
  mirror: { orients: 2 },
  splitter: { orients: 2 },
  prism: { orients: 1 },
  'filter-red': { orients: 1, mask: RED },
  'filter-green': { orients: 1, mask: GREEN },
  'filter-blue': { orients: 1, mask: BLUE },
  'filter-gold': { orients: 1, mask: RED | GREEN },
  'filter-violet': { orients: 1, mask: RED | BLUE },
  'filter-teal': { orients: 1, mask: GREEN | BLUE },
};

const key = (x, y) => `${x},${y}`;

/** Static facts of a level: size, stone, which cells are sources or petals. */
export function board(level) {
  const h = level.grid.length, w = level.grid[0].length;
  const stone = level.grid.map((row) => [...row].map((c) => c === '#'));
  const special = new Map();
  for (const hour of level.hours) for (const s of hour.sources) special.set(key(s.x, s.y), 'source');
  level.targets.forEach((t, i) => special.set(key(t.x, t.y), i));
  return { w, h, stone, special };
}

/** Can a piece stand at x,y? Floor, inside, not a window or petal. */
export function placeable(b, x, y) {
  return x >= 0 && y >= 0 && x < b.w && y < b.h && !b.stone[y][x] && !b.special.has(key(x, y));
}

/**
 * Trace every beam of one hour. `pieces` maps "x,y" to { kind, o }.
 * Returns the colour each petal receives and every lit segment
 * (cell, direction of travel, colour, where it stopped) for drawing.
 */
export function trace(level, b, pieces, hourIdx) {
  const received = new Array(level.targets.length).fill(0);
  const seen = new Set();
  const segments = [];
  const passes = new Map(); // "x,y" -> colour bits through that cell (for the candidates and the glow)
  const queue = level.hours[hourIdx].sources.map((s) => ({ x: s.x, y: s.y, d: dirIndex(s.dir), c: s.color, from: 'source' }));
  let guard = 0;
  while (queue.length) {
    if (++guard > 20000) break; // a level can never need this many; stops a bad level from hanging
    const beam = queue.shift();
    let { x, y, d, c } = beam;
    const sx = x, sy = y;
    // walk cell by cell until something takes or turns the beam
    for (;;) {
      x += DIRS[d][0]; y += DIRS[d][1];
      const id = `${x},${y},${d},${c}`;
      if (seen.has(id)) { segments.push({ x0: sx, y0: sy, x1: x, y1: y, d, c, end: 'loop' }); break; }
      seen.add(id);
      if (x < 0 || y < 0 || x >= b.w || y >= b.h) { segments.push({ x0: sx, y0: sy, x1: x, y1: y, d, c, end: 'stone' }); break; }
      const k = key(x, y);
      // petals and windows are set into the walls, so they come before stone
      const sp = b.special.get(k);
      if (typeof sp === 'number') { received[sp] |= c; segments.push({ x0: sx, y0: sy, x1: x, y1: y, d, c, end: 'petal', target: sp }); break; }
      if (sp === 'source' || b.stone[y][x]) { segments.push({ x0: sx, y0: sy, x1: x, y1: y, d, c, end: 'stone' }); break; }
      passes.set(k, (passes.get(k) ?? 0) | c);
      const p = pieces.get(k);
      if (!p) continue;
      segments.push({ x0: sx, y0: sy, x1: x, y1: y, d, c, end: p.kind });
      if (p.kind === 'mirror') queue.push({ x, y, d: (p.o === 0 ? SLASH : BACKSLASH)[d], c });
      else if (p.kind === 'splitter') { queue.push({ x, y, d, c }); queue.push({ x, y, d: (p.o === 0 ? SLASH : BACKSLASH)[d], c }); }
      else if (p.kind === 'prism') {
        if (c & RED) queue.push({ x, y, d: left(d), c: RED });
        if (c & GREEN) queue.push({ x, y, d, c: GREEN });
        if (c & BLUE) queue.push({ x, y, d: right(d), c: BLUE });
      } else {
        const m = c & KINDS[p.kind].mask;
        if (m) queue.push({ x, y, d, c: m });
      }
      break;
    }
  }
  return { received, segments, passes };
}

/** Every hour traced, and whether every petal shows exactly its colour at every hour. */
export function evaluate(level, b, pieces) {
  const hours = level.hours.map((_, h) => trace(level, b, pieces, h));
  const petals = level.targets.map((t, i) => hours.map((hr, h) => ({ got: hr.received[i], need: t.need[h], ok: hr.received[i] === t.need[h] })));
  const solved = petals.every((p) => p.every((q) => q.ok));
  return { hours, petals, solved };
}

/** Pieces map from a list of { x, y, kind, o }. */
export function piecesFrom(list) {
  const m = new Map();
  for (const p of list) m.set(key(p.x, p.y), { kind: p.kind, o: p.o ?? 0 });
  return m;
}

/**
 * Search for layouts that light every petal right, using at most `maxPieces` of the
 * inventory. Beam-guided: a piece only ever matters where light reaches it, so the
 * search only tries cells some beam passes through. That is complete: order any
 * solution's pieces by when the light first reaches them; each one then sits on a
 * beam of the layout before it. Returns the solutions found (each a sorted list)
 * up to `cap`, and whether the search ran to the end.
 */
export function solve(level, { maxPieces = 6, cap = 50, budget = 2_000_000 } = {}) {
  const b = board(level);
  const inv = { ...level.pieces };
  const found = new Map();
  const visited = new Set();
  let nodes = 0;
  let complete = true;
  const pieces = new Map();
  const sig = () => [...pieces.entries()].map(([k, p]) => `${k}:${p.kind}:${p.o}`).sort().join('|');

  function dfs(depth) {
    if (found.size >= cap) return;
    if (++nodes > budget) { complete = false; return; }
    const s = sig();
    if (visited.has(s)) return;
    visited.add(s);
    const ev = evaluate(level, b, pieces);
    if (ev.solved) {
      if (!found.has(s)) found.set(s, [...pieces.entries()].map(([k, p]) => { const [x, y] = k.split(',').map(Number); return { x, y, kind: p.kind, o: p.o }; }));
      return; // a layout that already works needs nothing more (extra pieces are not a new answer)
    }
    if (depth === 0) return;
    const cand = new Set();
    for (const hr of ev.hours) for (const k of hr.passes.keys()) if (!pieces.has(k)) cand.add(k);
    for (const k of cand) {
      const [x, y] = k.split(',').map(Number);
      if (!placeable(b, x, y)) continue;
      for (const kind of Object.keys(inv)) {
        if (inv[kind] <= 0) continue;
        for (let o = 0; o < KINDS[kind].orients; o++) {
          inv[kind]--; pieces.set(k, { kind, o });
          dfs(depth - 1);
          pieces.delete(k); inv[kind]++;
          if (found.size >= cap || !complete) return;
        }
      }
    }
  }
  dfs(maxPieces);
  const solutions = [...found.values()];
  return { solutions, complete, nodes };
}

/** Fewest pieces any solution uses (par), by iterative deepening. null if none within maxPieces. */
export function par(level, maxPieces = 6, budget = 2_000_000) {
  for (let n = 0; n <= maxPieces; n++) {
    const r = solve(level, { maxPieces: n, cap: 1, budget });
    if (r.solutions.length) return { par: n, complete: true, solution: r.solutions[0] };
    if (!r.complete) return { par: null, complete: false };
  }
  return { par: null, complete: true };
}

/** Prove one level: the answer works, the empty nave does not, par equals the answer's size. */
export function prove(level, budget = 3_000_000) {
  const b = board(level);
  if (!evaluate(level, b, piecesFrom(level.solution)).solved) return { ok: false, why: 'stored answer does not light the window' };
  if (evaluate(level, b, new Map()).solved) return { ok: false, why: 'solved with no pieces' };
  const p = par(level, level.solution.length, budget);
  if (!p.complete) return { ok: false, why: 'par search ran out of budget' };
  if (p.par !== level.solution.length) return { ok: false, why: `par ${p.par} below the answer's ${level.solution.length} pieces` };
  const s = solve(level, { maxPieces: level.solution.length, cap: 6, budget });
  if (!s.complete) return { ok: false, why: 'answer count ran out of budget' };
  return { ok: true, par: p.par, answers: s.solutions.length };
}

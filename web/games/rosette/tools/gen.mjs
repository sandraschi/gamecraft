// Rosette level generator (node). Builds each level by setting pieces into the
// light of an empty nave, then turning the walls the light reaches into rose
// petals that want exactly that colour. So every level has an answer by
// construction; the solver then proves the par (no layout with fewer pieces
// works) and counts how many answers there are, and a level that is too easy,
// too loose or too slow to prove is thrown away and redrawn.
//
//   node web/games/rosette/tools/gen.mjs            writes levels.js
//   node web/games/rosette/tools/gen.mjs --check    re-proves levels.js, writes nothing
//
// Deterministic: the same script makes the same levels.
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { WHITE, KINDS, board, placeable, trace, prove } from '../optics.js';

const OUT = fileURLToPath(new URL('../levels.js', import.meta.url));

function rng(seed) {
  let a = seed >>> 0;
  const r = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  r.int = (n) => Math.floor(r() * n);
  r.pick = (arr) => arr[Math.floor(r() * arr.length)];
  return r;
}

// Five wings, four chapels each. `kinds` are what the wing hands out; `k` the
// pieces the answer uses; `colors` the light that comes in; `hours` 2 means the
// sun moves and one layout must suit both hours; `decoy` extra pieces you do not need.
export const WINGS = [
  { id: 'nave', name: 'The Nave', blurb: 'Mirrors, and the light of one window.', kinds: ['mirror'], colors: [WHITE], hours: 1,
    chapels: [{ k: 1, size: 7 }, { k: 2, size: 7 }, { k: 2, size: 8, dark: 1 }, { k: 3, size: 8, dark: 1 }] },
  { id: 'glass', name: 'The Glass Transept', blurb: 'Stained glass takes colour out of white light.', kinds: ['mirror', 'filter-red', 'filter-blue', 'filter-green', 'filter-gold', 'filter-violet', 'filter-teal'], colors: [WHITE], hours: 1,
    chapels: [{ k: 2, size: 7, need: 'filter' }, { k: 3, size: 8, need: 'filter' }, { k: 3, size: 8, need: 'filter', dark: 1 }, { k: 4, size: 9, need: 'filter', decoy: 1 }] },
  { id: 'crypt', name: 'The Crypt', blurb: 'Half-silvered glass sends one beam two ways.', kinds: ['mirror', 'splitter'], colors: [WHITE], hours: 1,
    chapels: [{ k: 2, size: 7, need: 'splitter' }, { k: 3, size: 8, need: 'splitter' }, { k: 3, size: 8, need: 'splitter', dark: 1 }, { k: 4, size: 9, need: 'splitter', decoy: 1 }] },
  { id: 'tower', name: 'The Bell Tower', blurb: 'A prism opens white light into red, green and blue.', kinds: ['mirror', 'prism', 'filter-red', 'filter-blue'], colors: [WHITE], hours: 1,
    chapels: [{ k: 2, size: 7, need: 'prism' }, { k: 3, size: 8, need: 'prism' }, { k: 3, size: 9, need: 'prism', dark: 1 }, { k: 4, size: 9, need: 'prism', decoy: 1 }] },
  { id: 'clock', name: 'The Clock Chapel', blurb: 'The sun moves. One layout has to light the window at morning and at evening.', kinds: ['mirror', 'splitter', 'filter-gold', 'filter-blue'], colors: [WHITE], hours: 2,
    chapels: [{ k: 2, size: 7 }, { k: 2, size: 8 }, { k: 3, size: 8 }, { k: 3, size: 9, decoy: 1 }] },
];

const NAMES = {
  nave: ['First Light', 'The Aisle', 'Two Pillars', 'Vespers'],
  glass: ['Ruby', 'Saint Lucy', 'Gold Leaf', 'The Jesse Tree'],
  crypt: ['Twin Candles', 'Ossuary', 'The Lantern Vault', 'Reliquary'],
  tower: ['Spectrum', 'The Ringing Chamber', 'Angelus', 'Carillon'],
  clock: ['Matins', 'None', 'Compline', 'The Equation of Time'],
};

/** Border cells of a w x h grid with the direction that points inwards, corners left out. */
function borderCells(w, h) {
  const out = [];
  for (let x = 1; x < w - 1; x++) { out.push({ x, y: 0, dir: 'S' }); out.push({ x, y: h - 1, dir: 'N' }); }
  for (let y = 1; y < h - 1; y++) { out.push({ x: 0, y, dir: 'E' }); out.push({ x: w - 1, y, dir: 'W' }); }
  return out;
}

function draft(wing, chapel, r) {
  const n = chapel.size, w = n, h = n;
  const grid = [];
  for (let y = 0; y < h; y++) {
    let row = '';
    for (let x = 0; x < w; x++) {
      const edge = x === 0 || y === 0 || x === w - 1 || y === h - 1;
      // pillars stand on a coarse lattice inside, like a real nave, with some missing
      const pillar = !edge && x % 3 === 0 && y % 3 === 0 && r() < 0.6;
      row += edge || pillar ? '#' : '.';
    }
    grid.push(row);
  }
  const border = borderCells(w, h);
  // each hour has one or two windows; the clock's second hour has the sun on another wall
  const hours = [];
  const wallOf = (c) => (c.y === 0 ? 'N' : c.y === h - 1 ? 'S' : c.x === 0 ? 'W' : 'E');
  let firstWall = null;
  for (let hi = 0; hi < wing.hours; hi++) {
    const count = 1 + (chapel.k >= 3 && r() < 0.5 ? 1 : 0);
    const sources = [];
    for (let s = 0; s < count; s++) {
      const pool = border.filter((c) => (hi === 0 || wallOf(c) !== firstWall) && !sources.some((q) => q.x === c.x && q.y === c.y) && !hours.some((hh) => hh.sources.some((q) => q.x === c.x && q.y === c.y)));
      const c = r.pick(pool);
      if (hi === 0 && s === 0) firstWall = wallOf(c);
      sources.push({ x: c.x, y: c.y, dir: c.dir, color: r.pick(wing.colors) });
    }
    hours.push({ name: wing.hours === 1 ? 'Noon' : hi === 0 ? 'Morning' : 'Evening', sources });
  }
  const level = { grid, hours, targets: [], pieces: {} };
  const b = board(level);
  // the empty nave: where does the light fall with nothing in it?
  const emptyEnds = new Set();
  for (let hi = 0; hi < hours.length; hi++) for (const s of trace(level, b, new Map(), hi).segments) emptyEnds.add(`${s.x1},${s.y1}`);
  // set k pieces into the light, one at a time
  const placed = new Map();
  const kindsUsed = [];
  for (let i = 0; i < chapel.k; i++) {
    const passes = new Set();
    for (let hi = 0; hi < hours.length; hi++) for (const k of trace(level, b, placed, hi).passes.keys()) passes.add(k);
    const cells = [...passes].filter((k) => !placed.has(k)).map((k) => k.split(',').map(Number)).filter(([x, y]) => placeable(b, x, y));
    if (!cells.length) return null;
    const [x, y] = r.pick(cells);
    // the wing's own piece must appear at least once
    let kind = r.pick(wing.kinds);
    if (i === chapel.k - 1 && chapel.need && !kindsUsed.some((k) => k.startsWith(chapel.need)) && !kind.startsWith(chapel.need)) kind = r.pick(wing.kinds.filter((k) => k.startsWith(chapel.need)));
    kindsUsed.push(kind);
    placed.set(`${x},${y}`, { kind, o: r.int(KINDS[kind].orients) });
  }
  // the walls the light reaches become petals, wanting what they get
  const lit = new Map();
  for (let hi = 0; hi < hours.length; hi++) for (const s of trace(level, b, placed, hi).segments) {
    if (s.end !== 'stone') continue;
    const onBorder = s.x1 === 0 || s.y1 === 0 || s.x1 === w - 1 || s.y1 === h - 1;
    if (!onBorder) continue;
    const k = `${s.x1},${s.y1}`;
    if (b.special.has(k)) continue;
    lit.set(k, true);
  }
  if (lit.size === 0) return null;
  const targets = [...lit.keys()].slice(0, 5).map((k) => { const [x, y] = k.split(',').map(Number); return { x, y, need: [] }; });
  // dark petals: walls the empty nave lights, which the answer must keep dark
  if (chapel.dark) {
    const darks = [...emptyEnds].filter((k) => !lit.has(k)).map((k) => k.split(',').map(Number)).filter(([x, y]) => x === 0 || y === 0 || x === w - 1 || y === h - 1).filter(([x, y]) => !b.special.has(`${x},${y}`));
    for (const [x, y] of darks.slice(0, chapel.dark)) targets.push({ x, y, need: [] });
  }
  level.targets = targets;
  const b2 = board(level);
  for (let hi = 0; hi < hours.length; hi++) {
    const got = trace(level, b2, placed, hi).received;
    targets.forEach((t, i) => { t.need[hi] = got[i]; });
  }
  // every petal must be lit at some hour, except the dark ones on purpose
  const lightTargets = targets.filter((t) => t.need.some((c) => c));
  if (lightTargets.length < Math.min(2, targets.length)) return null;
  const pieces = {};
  for (const p of placed.values()) pieces[p.kind] = (pieces[p.kind] ?? 0) + 1;
  for (let d = 0; d < (chapel.decoy ?? 0); d++) { const kd = r.pick(wing.kinds); pieces[kd] = (pieces[kd] ?? 0) + 1; }
  level.pieces = pieces;
  level.solution = [...placed.entries()].map(([k, p]) => { const [x, y] = k.split(',').map(Number); return { x, y, kind: p.kind, o: p.o }; });
  return level;
}

function build() {
  const levels = [];
  let seed = 1;
  WINGS.forEach((wing, wi) => {
    wing.chapels.forEach((chapel, ci) => {
      for (let attempt = 0; attempt < 4000; attempt++, seed++) {
        const r = rng(seed * 7919 + wi * 101 + ci);
        const lv = draft(wing, chapel, r);
        if (!lv) continue;
        const pr = prove(lv);
        if (!pr.ok) continue;
        // a puzzle, not a free-for-all: few answers
        if (pr.answers > (chapel.k <= 2 ? 3 : 4)) continue;
        levels.push({ id: `${wing.id}-${ci + 1}`, wing: wing.id, name: NAMES[wing.id][ci], ...lv, par: pr.par, answers: pr.answers, seed });
        console.log(`${wing.id}-${ci + 1} ${NAMES[wing.id][ci]}: ${lv.grid.length}x${lv.grid.length}, par ${pr.par}, ${pr.answers} answer(s), ${lv.targets.length} petals, seed ${seed}`);
        seed++;
        return;
      }
      throw new Error(`no level found for ${wing.id} chapel ${ci + 1}`);
    });
  });
  return levels;
}

if (process.argv.includes('--check')) {
  const { LEVELS } = await import('../levels.js');
  let bad = 0;
  for (const lv of LEVELS) {
    const pr = prove(lv);
    console.log(`${lv.id}: ${pr.ok ? `ok, par ${pr.par}, ${pr.answers} answer(s)` : `FAIL ${pr.why}`}`);
    if (!pr.ok || pr.par !== lv.par) bad++;
  }
  process.exit(bad ? 1 : 0);
} else {
  const t0 = Date.now();
  const levels = build();
  const wings = WINGS.map(({ id, name, blurb }) => ({ id, name, blurb }));
  const text = `// Generated by tools/gen.mjs; do not edit by hand. Every level's par is proven by
// the solver in optics.js (no layout with fewer pieces lights the window).
// Re-prove: node web/games/rosette/tools/gen.mjs --check
export const WINGS = ${JSON.stringify(wings, null, 2)};

export const LEVELS = ${JSON.stringify(levels)};
`;
  writeFileSync(OUT, text);
  console.log(`${levels.length} levels in ${((Date.now() - t0) / 1000).toFixed(1)} s -> levels.js`);
}

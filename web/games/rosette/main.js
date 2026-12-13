// Rosette: bring sunlight to the rose-window petals of a dark cathedral with
// mirrors, stained glass, half-silvered glass and prisms. Twenty chapels in five
// wings; every one proven solvable, with a proven par, by the solver in optics.js.
import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { VERIFY, AUTO, $, makeRenderer, toScreen, rayAt, harness, sfx, toast, wireHelp, load, save } from '../_shared/gc.js';
import { setupMusic } from '../_shared/music.js';
import { KINDS, COLOR_NAMES, DIRS, dirIndex, board, placeable, evaluate, prove } from './optics.js';
import { LEVELS, WINGS } from './levels.js';

const music = setupMusic('stars', { sfx });
const SAVE_KEY = 'gamecraft.rosette.v1';
const progress = load(SAVE_KEY, { solved: {}, last: 0 });

// light colours, as the eye should see them (the bits only say which primaries)
const HUE = { 0: 0x10121a, 1: 0xff4a36, 2: 0x46e070, 3: 0xffc844, 4: 0x4a78ff, 5: 0xc464ff, 6: 0x3ee0d2, 7: 0xfff2d8 };
const hue = (c) => new THREE.Color(HUE[c] ?? 0xffffff);
const LABEL = {
  mirror: 'Mirror', splitter: 'Half-silver', prism: 'Prism',
  'filter-red': 'Ruby glass', 'filter-green': 'Emerald glass', 'filter-blue': 'Sapphire glass',
  'filter-gold': 'Gold glass', 'filter-violet': 'Amethyst glass', 'filter-teal': 'Teal glass',
};
const SWATCH = { mirror: '#d8dee8', splitter: '#9fc4e8', prism: 'linear-gradient(90deg,#ff4a36,#46e070,#4a78ff)' };
for (const k of Object.keys(KINDS)) if (KINDS[k].mask) SWATCH[k] = `#${hue(KINDS[k].mask).getHexString()}`;

// ------------------------------------------------------------------ renderer and scene
const canvas = $('view');
const renderer = makeRenderer(canvas, { clear: 0x0b0a10 });
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x0b0a10);
scene.fog = new THREE.FogExp2(0x0b0a10, 0.012);
// gold and silver need something to reflect, or they read as black
scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment(), 0.04).texture;
scene.environmentIntensity = 0.3;
const camera = new THREE.PerspectiveCamera(42, 1, 0.1, 200);
scene.add(new THREE.HemisphereLight(0x8a7aa8, 0x1a1018, 1.25));
const moon = new THREE.DirectionalLight(0xb0b8ff, 0.9); moon.position.set(-6, 10, 8); scene.add(moon);
const warm = new THREE.DirectionalLight(0xffc890, 0.55); warm.position.set(7, 6, -4); scene.add(warm);
const candles = [];
let composer = null, bloom = null;
if (!VERIFY) {
  composer = new EffectComposer(renderer);
  composer.addPass(new RenderPass(scene, camera));
  bloom = new UnrealBloomPass(new THREE.Vector2(256, 256), 0.95, 0.55, 0.62);
  composer.addPass(bloom);
  composer.addPass(new OutputPass());
}

const M = (color, extra = {}) => new THREE.MeshStandardMaterial({ color, roughness: 0.75, metalness: 0, ...extra });
const MAT = {
  tileA: M(0x6a625c, { roughness: 0.35 }), tileB: M(0x3e3834, { roughness: 0.4 }),
  stone: M(0x4a4456, { roughness: 0.92 }), cap: M(0x6a6276, { roughness: 0.8 }),
  gold: M(0xc8a048, { metalness: 1, roughness: 0.32 }), silver: M(0xdfe6f0, { metalness: 1, roughness: 0.06 }),
  lead: M(0x1a1820, { metalness: 0.6, roughness: 0.5 }), pillar: M(0x7a7084, { roughness: 0.85 }),
  warn: M(0x8a2020, { emissive: 0x6a1010 }),
};
const GEO = {
  box: new THREE.BoxGeometry(1, 1, 1), cyl: new THREE.CylinderGeometry(1, 1, 1, 20), disc: new THREE.CircleGeometry(1, 40),
  ring: new THREE.TorusGeometry(1, 0.08, 8, 40), tri: new THREE.CylinderGeometry(1, 1, 1, 3), beam: new THREE.CylinderGeometry(1, 1, 1, 10, 1, true),
  plane: new THREE.PlaneGeometry(1, 1),
};

// ------------------------------------------------------------------ the rose window (shared by every chapel)
const ROSE_PETALS = 12;
const rose = new THREE.Group(); scene.add(rose);
const rosePetals = [];
let roseCore = null;
(function buildRose() {
  const frame = new THREE.Mesh(new THREE.TorusGeometry(3.05, 0.22, 12, 80), MAT.stone); rose.add(frame);
  const inner = new THREE.Mesh(new THREE.TorusGeometry(1.15, 0.1, 10, 60), MAT.cap); rose.add(inner);
  const petalShape = new THREE.Shape();
  petalShape.moveTo(0, 1.2); petalShape.quadraticCurveTo(0.62, 2.0, 0, 2.85); petalShape.quadraticCurveTo(-0.62, 2.0, 0, 1.2);
  const petalGeo = new THREE.ShapeGeometry(petalShape, 16);
  for (let i = 0; i < ROSE_PETALS; i++) {
    const mat = new THREE.MeshBasicMaterial({ color: 0x241c2c, toneMapped: false, side: THREE.DoubleSide });
    const p = new THREE.Mesh(petalGeo, mat); p.rotation.z = (i / ROSE_PETALS) * Math.PI * 2; rose.add(p);
    const lead = new THREE.Mesh(new THREE.BoxGeometry(0.05, 1.8, 0.05), MAT.lead); lead.position.set(0, 2.05, 0.02);
    const arm = new THREE.Group(); arm.rotation.z = ((i + 0.5) / ROSE_PETALS) * Math.PI * 2; arm.add(lead); rose.add(arm);
    rosePetals.push({ mesh: p, want: null, lit: 0, target: 0 });
  }
  roseCore = new THREE.Mesh(new THREE.CircleGeometry(1.05, 48), new THREE.MeshBasicMaterial({ color: 0x241c2c, toneMapped: false }));
  roseCore.position.z = 0.01; rose.add(roseCore);
  for (let i = 0; i < 6; i++) { const s = new THREE.Mesh(new THREE.BoxGeometry(0.04, 1.05, 0.04), MAT.lead); s.rotation.z = (i / 6) * Math.PI; s.position.z = 0.03; rose.add(s); }
})();

// ------------------------------------------------------------------ dust in the air
const dust = (() => {
  const n = VERIFY ? 120 : 600, pos = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) { pos[i * 3] = (Math.random() - 0.5) * 14; pos[i * 3 + 1] = Math.random() * 3; pos[i * 3 + 2] = (Math.random() - 0.5) * 14; }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  const pts = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xffe8c0, size: 0.035, transparent: true, opacity: 0.45, blending: THREE.AdditiveBlending, depthWrite: false }));
  scene.add(pts);
  return pts;
})();

// ------------------------------------------------------------------ state
let L = null, B = null, levelIdx = 0;
const pieces = new Map();       // "x,y" -> { kind, o }
let inv = {};                   // kind -> left in the tray
let history = [];
let selected = null, viewHour = 0, ev = null, solvedAt = -1, doneT = 0, hintsUsed = 0, moves = 0, hover = null;
const world = new THREE.Group(); scene.add(world);
const beams = new THREE.Group(); scene.add(beams);
const pieceViews = new Map();   // "x,y" -> Object3D
const petalViews = [];
let ghost = null, hoverTile = null;
let ox = 0, oz = 0;
const center = (x, y, h = 0) => new THREE.Vector3(x + 0.5 + ox, h, y + 0.5 + oz);

function addBox(mat, sx, sy, sz, x, y, z, parent = world) { const m = new THREE.Mesh(GEO.box, mat); m.scale.set(sx, sy, sz); m.position.set(x, y, z); parent.add(m); return m; }

/** The north wall stands higher, under the rose. */
const wallHeight = (y) => (y === 0 ? 1.1 : 0.62);
/** Top of a wall's cap, where its petal medallion sits. */
const wallTop = (y) => wallHeight(y) + 0.065;

/** Inward normal of a wall cell (the way its window or petal faces). */
function inward(x, y) {
  if (y === 0) return new THREE.Vector3(0, 0, 1);
  if (y === B.h - 1) return new THREE.Vector3(0, 0, -1);
  if (x === 0) return new THREE.Vector3(1, 0, 0);
  return new THREE.Vector3(-1, 0, 0);
}

function buildChapel() {
  for (const c of [...world.children]) world.remove(c);
  petalViews.length = 0;
  candles.forEach((c) => scene.remove(c)); candles.length = 0;
  const { w, h } = B;
  ox = -w / 2; oz = -h / 2;
  // floor: marble in two tones
  const tilesA = [], tilesB = [];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (!B.stone[y][x]) ((x + y) % 2 ? tilesA : tilesB).push([x, y]);
  for (const [list, mat] of [[tilesA, MAT.tileA], [tilesB, MAT.tileB]]) {
    const inst = new THREE.InstancedMesh(GEO.box, mat, Math.max(1, list.length));
    const m4 = new THREE.Matrix4();
    list.forEach(([x, y], i) => { m4.compose(center(x, y, -0.04), new THREE.Quaternion(), new THREE.Vector3(0.985, 0.08, 0.985)); inst.setMatrixAt(i, m4); });
    inst.count = list.length; world.add(inst);
  }
  // a wider dark floor beyond the walls so the chapel does not float
  const under = new THREE.Mesh(new THREE.PlaneGeometry(60, 60), M(0x0e0c12, { roughness: 1 })); under.rotation.x = -Math.PI / 2; under.position.y = -0.09; world.add(under);
  const lightKeys = new Map(); // wall cells with a window or petal
  for (const hr of L.hours) for (const s of hr.sources) lightKeys.set(`${s.x},${s.y}`, 'source');
  L.targets.forEach((t, i) => lightKeys.set(`${t.x},${t.y}`, i));
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (!B.stone[y][x] && !lightKeys.has(`${x},${y}`)) continue;
    const edge = x === 0 || y === 0 || x === w - 1 || y === h - 1;
    const p = center(x, y);
    if (!edge) {
      // a pillar: base, shaft, gilded capital
      addBox(MAT.cap, 0.8, 0.18, 0.8, p.x, 0.09, p.z);
      const shaft = new THREE.Mesh(GEO.cyl, MAT.pillar); shaft.scale.set(0.27, 2.6, 0.27); shaft.position.set(p.x, 1.48, p.z); world.add(shaft);
      addBox(MAT.gold, 0.7, 0.12, 0.7, p.x, 2.82, p.z);
      continue;
    }
    const tall = wallHeight(y);
    addBox(MAT.stone, 1, tall, 1, p.x, tall / 2, p.z);
    addBox(MAT.cap, 1.02, 0.06, 1.02, p.x, tall + 0.03, p.z);
  }
  // windows: a glowing lancet on the inner face of the wall, per hour (dimmed when not this hour)
  L.hours.forEach((hr, hi) => hr.sources.forEach((s) => {
    const n = inward(s.x, s.y), p = center(s.x, s.y);
    const g = new THREE.Group();
    const arch = new THREE.Shape(); arch.moveTo(-0.22, 0); arch.lineTo(-0.22, 0.75); arch.quadraticCurveTo(0, 1.15, 0.22, 0.75); arch.lineTo(0.22, 0); arch.lineTo(-0.22, 0);
    const glass = new THREE.Mesh(new THREE.ShapeGeometry(arch, 12), new THREE.MeshBasicMaterial({ color: hue(s.color), toneMapped: false, side: THREE.DoubleSide }));
    g.add(glass);
    const frame = new THREE.Mesh(new THREE.TorusGeometry(0.24, 0.03, 6, 20, Math.PI), MAT.gold); frame.position.y = 0.8; g.add(frame);
    g.position.copy(p).addScaledVector(n, 0.52); g.position.y = 0.05;
    g.lookAt(g.position.clone().add(n));
    g.userData = { hour: hi, glass };
    world.add(g);
    s._view = g;
    const light = new THREE.PointLight(0xffe0b0, 1.2, 4, 2); light.position.copy(p).addScaledVector(n, 0.9); light.position.y = 0.8; scene.add(light); candles.push(light);
  }));
  // petals: a round medallion of stained glass set into the top of the wall
  L.targets.forEach((t, i) => {
    const p = center(t.x, t.y), top = wallTop(t.y);
    const g = new THREE.Group(); g.position.set(p.x, top + 0.02, p.z);
    const glass = new THREE.Mesh(GEO.disc, new THREE.MeshBasicMaterial({ color: 0x1a1420, toneMapped: false }));
    glass.scale.setScalar(0.36); glass.rotation.x = -Math.PI / 2; g.add(glass);
    const ring = new THREE.Mesh(GEO.ring, MAT.gold); ring.scale.setScalar(0.4); ring.rotation.x = -Math.PI / 2; g.add(ring);
    // the colour it wants, as a thin outer band (shown even before it is lit)
    const band = new THREE.Mesh(new THREE.RingGeometry(0.42, 0.48, 40), new THREE.MeshBasicMaterial({ color: 0x302838, toneMapped: false, side: THREE.DoubleSide }));
    band.rotation.x = -Math.PI / 2; band.position.y = 0.005; g.add(band);
    world.add(g);
    petalViews.push({ g, glass, band, ring });
  });
  // the rose sits behind the north wall, facing the nave
  rose.position.set(0, 3.3, oz - 0.7);
  rose.scale.setScalar(0.62 * Math.max(0.8, B.w / 9));
  // which outer petals of the rose stand for which petal of this chapel
  rosePetals.forEach((rp, i) => { rp.target = i % L.targets.length; rp.want = L.targets[rp.target]; rp.lit = 0; });
  frame();
}

// ------------------------------------------------------------------ piece meshes
function pieceMesh(kind, o, ghostly = false) {
  const g = new THREE.Group();
  const tint = (m) => (ghostly ? Object.assign(m.clone(), { transparent: true, opacity: 0.45 }) : m);
  if (kind === 'mirror' || kind === 'splitter') {
    const pane = new THREE.Group();
    addBox(tint(MAT.gold), 0.86, 0.06, 0.08, 0, 0.06, 0, pane);
    addBox(tint(MAT.gold), 0.86, 0.05, 0.08, 0, 0.84, 0, pane);
    addBox(tint(MAT.gold), 0.05, 0.8, 0.08, -0.42, 0.45, 0, pane);
    addBox(tint(MAT.gold), 0.05, 0.8, 0.08, 0.42, 0.45, 0, pane);
    const face = kind === 'mirror'
      ? tint(MAT.silver)
      : new THREE.MeshStandardMaterial({ color: 0xa8cff0, metalness: 0.4, roughness: 0.05, transparent: true, opacity: ghostly ? 0.25 : 0.42, emissive: 0x24405a, emissiveIntensity: 0.6 });
    addBox(face, 0.8, 0.74, kind === 'mirror' ? 0.04 : 0.015, 0, 0.45, 0, pane);
    pane.rotation.y = o === 0 ? Math.PI / 4 : -Math.PI / 4;
    g.add(pane);
    addBox(tint(MAT.lead), 0.5, 0.05, 0.5, 0, 0.025, 0, g);
  } else if (kind === 'prism') {
    const glass = new THREE.MeshStandardMaterial({ color: 0xf2f4ff, metalness: 0.1, roughness: 0.02, transparent: true, opacity: ghostly ? 0.25 : 0.55, emissive: 0x4a3a6a, emissiveIntensity: 0.5 });
    const t = new THREE.Mesh(GEO.tri, glass); t.scale.set(0.36, 0.72, 0.36); t.position.y = 0.38; g.add(t);
    [0xff4a36, 0x46e070, 0x4a78ff].forEach((c, i) => { const e = new THREE.Mesh(GEO.box, new THREE.MeshBasicMaterial({ color: c, toneMapped: false, transparent: ghostly, opacity: ghostly ? 0.4 : 1 })); e.scale.set(0.02, 0.72, 0.02); const a = (i / 3) * Math.PI * 2 + Math.PI / 6; e.position.set(Math.cos(a) * 0.36, 0.38, Math.sin(a) * 0.36); g.add(e); });
  } else {
    const c = hue(KINDS[kind].mask);
    const glass = new THREE.MeshBasicMaterial({ color: c, toneMapped: false, transparent: true, opacity: ghostly ? 0.35 : 0.78, side: THREE.DoubleSide });
    const pane = new THREE.Mesh(GEO.plane, glass); pane.scale.set(0.66, 0.66, 1); pane.position.y = 0.45; g.add(pane);
    for (const [sx, sy, x, y] of [[0.72, 0.05, 0, 0.12], [0.72, 0.05, 0, 0.78], [0.05, 0.7, -0.34, 0.45], [0.05, 0.7, 0.34, 0.45], [0.03, 0.66, 0, 0.45], [0.66, 0.03, 0, 0.45]]) addBox(tint(MAT.lead), sx, sy, 0.05, x, y, 0.01, g);
    addBox(tint(MAT.lead), 0.4, 0.05, 0.3, 0, 0.025, 0, g);
  }
  return g;
}

// ------------------------------------------------------------------ beams
const beamMats = new Map();
function beamMat(c, kind) {
  const key = `${c}:${kind}`;
  if (!beamMats.has(key)) {
    const col = hue(c);
    const opacity = kind === 'core' ? 0.95 : kind === 'glow' ? 0.22 : 0.16;
    beamMats.set(key, new THREE.MeshBasicMaterial({ color: col, transparent: true, opacity, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false, side: THREE.DoubleSide }));
  }
  return beamMats.get(key);
}
function segmentEnds(s) {
  const d = DIRS[s.d];
  const dir = new THREE.Vector3(d[0], 0, d[1]);
  const a = center(s.x0, s.y0, 0.45), b = center(s.x1, s.y1, 0.45);
  // light leaves a window from the wall face, and stops at the face it hits
  const fromWall = B.stone[s.y0]?.[s.x0] || B.special.get(`${s.x0},${s.y0}`) === 'source';
  if (fromWall) a.addScaledVector(dir, 0.5);
  if (s.end === 'stone' || s.end === 'loop') b.addScaledVector(dir, -0.5);
  if (s.end === 'petal') { b.addScaledVector(dir, -0.1); b.y = wallTop(s.y1) + 0.02; }
  return { a, b };
}
function drawBeams() {
  for (const c of [...beams.children]) beams.remove(c);
  if (!ev) return;
  for (const s of ev.hours[viewHour].segments) {
    const { a, b } = segmentEnds(s);
    const len = a.distanceTo(b);
    if (len < 0.01) continue;
    const mid = a.clone().add(b).multiplyScalar(0.5);
    const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), b.clone().sub(a).normalize());
    for (const [kind, r] of [['core', 0.035], ['glow', 0.13]]) {
      const m = new THREE.Mesh(GEO.beam, beamMat(s.c, kind)); m.scale.set(r, len, r); m.position.copy(mid); m.quaternion.copy(q); beams.add(m);
    }
    // a pool of coloured light on the floor under the beam
    const flat = a.clone().setY(0.006), flatB = b.clone().setY(0.006);
    const pool = new THREE.Mesh(GEO.plane, beamMat(s.c, 'pool'));
    pool.scale.set(flat.distanceTo(flatB), 0.55, 1); pool.position.copy(flat.clone().add(flatB).multiplyScalar(0.5)); pool.rotation.x = -Math.PI / 2;
    pool.rotation.z = -Math.atan2(flatB.z - flat.z, flatB.x - flat.x); beams.add(pool);
  }
}

// ------------------------------------------------------------------ level flow
function startLevel(idx) {
  levelIdx = idx; L = LEVELS[idx]; B = board(L);
  pieces.clear(); history = []; inv = { ...L.pieces };
  for (const v of pieceViews.values()) world.remove(v);
  pieceViews.clear();
  selected = Object.keys(inv)[0]; viewHour = 0; solvedAt = -1; doneT = 0; hintsUsed = 0; moves = 0;
  buildChapel();
  buildTray(); buildHours();
  progress.last = idx; save(SAVE_KEY, progress);
  const wing = WINGS.find((w) => w.id === L.wing);
  $('chapel').textContent = `${wing.name}: ${L.name}`;
  $('lvl').textContent = `${idx + 1} / ${LEVELS.length}`;
  $('done').hidden = true;
  refresh();
  if (idx === 0 || LEVELS[idx - 1].wing !== L.wing) toast(wing.blurb, 3200);
}
function snapshot() { return [...pieces.entries()].map(([k, p]) => [k, { ...p }]); }
function restore(snap) {
  for (const v of pieceViews.values()) world.remove(v);
  pieceViews.clear(); pieces.clear(); inv = { ...L.pieces };
  for (const [k, p] of snap) { pieces.set(k, { ...p }); inv[p.kind]--; }
  for (const [k, p] of pieces) showPiece(k, p);
  refresh();
}
function showPiece(k, p) {
  if (pieceViews.has(k)) world.remove(pieceViews.get(k));
  const [x, y] = k.split(',').map(Number);
  const v = pieceMesh(p.kind, p.o); v.position.copy(center(x, y, 0)); world.add(v); pieceViews.set(k, v);
}
/** The one entry point for a click on the floor: place, turn, or take back. */
function act(x, y, button = 0) {
  if (!L || solvedAt >= 0) return 'locked';
  const k = `${x},${y}`;
  if (pieces.has(k)) {
    history.push(snapshot()); moves++;
    if (button === 2) { const p = pieces.get(k); pieces.delete(k); inv[p.kind]++; world.remove(pieceViews.get(k)); pieceViews.delete(k); sfx.soft(); refresh(); return 'removed'; }
    const p = pieces.get(k); p.o = (p.o + 1) % KINDS[p.kind].orients; showPiece(k, p);
    sfx.tone(520 + p.o * 90, 0.08, { type: 'triangle', vol: 0.05 }); refresh(); return 'turned';
  }
  if (button === 2) return 'nothing';
  if (!placeable(B, x, y)) { toast('Light can only be worked on the open floor.'); return 'blocked'; }
  if (!selected || !(inv[selected] > 0)) { toast('That piece is used up; take one back first.'); return 'empty'; }
  history.push(snapshot()); moves++;
  const p = { kind: selected, o: 0 };
  pieces.set(k, p); inv[selected]--; showPiece(k, p);
  sfx.tone(392, 0.12, { type: 'sine', vol: 0.07 });
  if (!(inv[selected] > 0)) selected = Object.keys(inv).find((kd) => inv[kd] > 0) ?? selected;
  refresh();
  return 'placed';
}
function undo() { if (history.length && solvedAt < 0) { restore(history.pop()); } }
function clearFloor() { if (pieces.size && solvedAt < 0) { history.push(snapshot()); restore([]); } }
function hint() {
  if (solvedAt >= 0) return;
  const want = L.solution.find((s) => { const p = pieces.get(`${s.x},${s.y}`); return !p || p.kind !== s.kind || p.o !== s.o; });
  if (!want) return;
  const k = `${want.x},${want.y}`;
  const before = snapshot();
  const next = new Map(pieces);
  next.delete(k);
  const left = (kind) => L.pieces[kind] - [...next.values()].filter((p) => p.kind === kind).length;
  if (!(left(want.kind) > 0)) {
    // that piece is standing somewhere it does not belong: take it back from there
    const wrong = [...next.entries()].find(([kk, p]) => p.kind === want.kind && !L.solution.some((s) => `${s.x},${s.y}` === kk && s.kind === p.kind && s.o === p.o));
    if (wrong) next.delete(wrong[0]);
  }
  if (!(left(want.kind) > 0)) { toast('Take a piece back first.'); return; }
  next.set(k, { kind: want.kind, o: want.o });
  history.push(before); hintsUsed++;
  restore([...next.entries()]);
  toast(`A ${LABEL[want.kind].toLowerCase()} belongs here.`);
}

function refresh() {
  ev = evaluate(L, B, pieces);
  drawBeams();
  // petals: lit in their colour when right at this hour, a warning rim when wrong
  L.targets.forEach((t, i) => {
    const pv = petalViews[i], st = ev.petals[i][viewHour];
    pv.band.material.color.set(t.need[viewHour] ? hue(t.need[viewHour]).multiplyScalar(0.55) : new THREE.Color(0x5a6a8a));
    if (st.got === 0) pv.glass.material.color.set(st.ok ? 0x101826 : 0x1a1420);
    else pv.glass.material.color.copy(hue(st.got).multiplyScalar(st.ok ? 1.6 : 0.8));
    pv.ring.material = st.got && !st.ok ? MAT.warn : MAT.gold;
  });
  // the rose answers the chapel: a petal of the rose lights with each petal done
  rosePetals.forEach((rp) => { const st = ev.petals[rp.target][viewHour]; rp.lit = st.ok && st.need ? st.need : 0; });
  // windows of the hour shown are bright, the other hour's dim
  for (const hr of L.hours) for (const s of hr.sources) if (s._view) s._view.userData.glass.material.color.copy(hue(s.color).multiplyScalar(s._view.userData.hour === viewHour ? 1.4 : 0.15));
  updateTray(); updateHours();
  const n = pieces.size;
  $('count').textContent = `${n} placed, par ${L.par}`;
  if (ev.solved && solvedAt < 0) solveChapel();
}
function solveChapel() {
  solvedAt = steps; doneT = 0;
  const atPar = pieces.size <= L.par && hintsUsed === 0;
  const prev = progress.solved[L.id];
  progress.solved[L.id] = { pieces: Math.min(pieces.size, prev?.pieces ?? 99), par: L.par, star: atPar || !!prev?.star };
  save(SAVE_KEY, progress);
  setTimeout(() => sfx.done(), 150);
}

// ------------------------------------------------------------------ hud
function buildTray() {
  const tray = $('tray'); tray.innerHTML = '';
  Object.keys(inv).forEach((kind, i) => {
    const b = document.createElement('button'); b.className = 'piece'; b.dataset.kind = kind;
    b.title = `${LABEL[kind]} (${i + 1})`;
    b.innerHTML = `<span class="sw" style="background:${SWATCH[kind]}"></span>${LABEL[kind]} <b></b>`;
    b.addEventListener('click', () => { selected = kind; updateTray(); });
    tray.appendChild(b);
  });
}
function updateTray() {
  for (const b of $('tray').querySelectorAll('button.piece')) {
    b.querySelector('b').textContent = inv[b.dataset.kind];
    b.classList.toggle('on', b.dataset.kind === selected);
    b.disabled = !(inv[b.dataset.kind] > 0);
  }
  $('undo').disabled = !history.length || solvedAt >= 0;
  $('reset').disabled = !pieces.size || solvedAt >= 0;
}
function buildHours() {
  const box = $('hours'); box.innerHTML = '';
  if (L.hours.length < 2) return;
  L.hours.forEach((hr, hi) => {
    const b = document.createElement('button'); b.dataset.hour = hi;
    b.addEventListener('click', () => { viewHour = hi; refresh(); });
    box.appendChild(b);
  });
}
function updateHours() {
  for (const b of $('hours').querySelectorAll('button')) {
    const hi = Number(b.dataset.hour);
    const ok = ev.petals.every((p) => p[hi].ok);
    b.innerHTML = `${L.hours[hi].name} ${ok ? '<span class="ok">&#10003;</span>' : ''}`;
    b.classList.toggle('on', hi === viewHour);
  }
}
function buildMap() {
  const body = $('map-body'); body.innerHTML = '';
  for (const w of WINGS) {
    const sec = document.createElement('div'); sec.className = 'wing';
    sec.innerHTML = `<h2>${w.name}</h2><p class="dim">${w.blurb}</p>`;
    const row = document.createElement('div'); row.className = 'row';
    LEVELS.forEach((lv, i) => {
      if (lv.wing !== w.id) return;
      const done = progress.solved[lv.id];
      const open = i === 0 || done || progress.solved[LEVELS[i - 1].id];
      const b = document.createElement('button');
      b.className = done ? 'done' : '';
      b.disabled = !open;
      b.innerHTML = `${i + 1}. ${lv.name} ${done?.star ? '<span class="star">&#9733;</span>' : ''}`;
      b.addEventListener('click', () => { $('map').hidden = true; startLevel(i); });
      row.appendChild(b);
    });
    sec.appendChild(row); body.appendChild(sec);
  }
}

// ------------------------------------------------------------------ input
function cellAtScreen(sx, sy) {
  const ray = rayAt(sx, sy, camera), p = new THREE.Vector3();
  if (!ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), 0), p)) return null;
  const x = Math.floor(p.x - ox), y = Math.floor(p.z - oz);
  return x >= 0 && y >= 0 && x < B.w && y < B.h ? { x, y } : null;
}
function clickAt(sx, sy, button = 0) { const c = cellAtScreen(sx, sy); return c ? act(c.x, c.y, button) : 'outside'; }
function hoverAt(sx, sy) {
  const c = cellAtScreen(sx, sy);
  if (ghost) { world.remove(ghost); ghost = null; }
  if (hoverTile) hoverTile.visible = false;
  hover = c;
  if (!c || solvedAt >= 0) return;
  if (!hoverTile) { hoverTile = new THREE.Mesh(GEO.plane, new THREE.MeshBasicMaterial({ color: 0xe2b44c, transparent: true, opacity: 0.18, toneMapped: false })); hoverTile.rotation.x = -Math.PI / 2; scene.add(hoverTile); }
  const ok = placeable(B, c.x, c.y);
  hoverTile.visible = ok; hoverTile.position.copy(center(c.x, c.y, 0.012)); hoverTile.scale.set(0.96, 0.96, 1);
  if (ok && !pieces.has(`${c.x},${c.y}`) && selected && inv[selected] > 0) { ghost = pieceMesh(selected, 0, true); ghost.position.copy(center(c.x, c.y)); world.add(ghost); }
}
canvas.addEventListener('pointermove', (e) => { if (!api.isAuto()) hoverAt(e.clientX, e.clientY); });
canvas.addEventListener('pointerdown', (e) => { if (api.isAuto()) return; clickAt(e.clientX, e.clientY, e.button); hoverAt(e.clientX, e.clientY); });
canvas.addEventListener('contextmenu', (e) => e.preventDefault());
let zoom = 1;
canvas.addEventListener('wheel', (e) => { e.preventDefault(); zoom = THREE.MathUtils.clamp(zoom * (e.deltaY > 0 ? 1.08 : 0.92), 0.6, 1.6); frame(); }, { passive: false });
addEventListener('keydown', (e) => {
  if (e.key === 'z' || e.key === 'Z') undo();
  else if (e.key === 'Backspace') { e.preventDefault(); clearFloor(); }
  else if (e.key === 'h' || e.key === 'H') hint();
  else if ((e.key === 't' || e.key === 'T') && L.hours.length > 1) { viewHour = (viewHour + 1) % L.hours.length; refresh(); }
  else if (e.key === 'c' || e.key === 'C') { buildMap(); $('map').hidden = !$('map').hidden; }
  else if (e.key === 'Escape') { selected = null; updateTray(); }
  else if (/^[1-9]$/.test(e.key)) { const k = Object.keys(inv)[Number(e.key) - 1]; if (k) { selected = k; updateTray(); } }
});
$('undo').addEventListener('click', undo);
$('reset').addEventListener('click', clearFloor);
$('hint').addEventListener('click', hint);
$('map-btn').addEventListener('click', () => { buildMap(); $('map').hidden = false; });
$('map-close').addEventListener('click', () => { $('map').hidden = true; });
$('next').addEventListener('click', () => { if (levelIdx + 1 < LEVELS.length) startLevel(levelIdx + 1); else { buildMap(); $('done').hidden = true; $('map').hidden = false; } });

// ------------------------------------------------------------------ camera
function frame() {
  if (!B) return;
  const span = Math.max(B.w, B.h) + 1.5;
  const vfov = THREE.MathUtils.degToRad(camera.fov), hfov = 2 * Math.atan(Math.tan(vfov / 2) * camera.aspect);
  const fit = Math.max((span / 2) / Math.tan(hfov / 2), ((span + 6) / 2) / Math.tan(vfov / 2) * 0.82);
  const D = fit * zoom;
  camera.position.set(0, D * 0.78, D * 0.66);
  camera.lookAt(0, 0.9, -0.9);
  camera.updateMatrixWorld();
}
function resize() {
  renderer.setSize(innerWidth, innerHeight, false);
  camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix();
  composer?.setSize(innerWidth, innerHeight);
  bloom?.setSize(Math.floor(innerWidth / 2), Math.floor(innerHeight / 2));
  frame();
}
addEventListener('resize', resize);

// ------------------------------------------------------------------ loop
let steps = 0, time = 0;
function tick(dt) {
  steps++; time += dt;
  // the rose: lit petals breathe; when the chapel is done the whole window blooms in a wave
  rosePetals.forEach((rp, i) => {
    let col;
    if (solvedAt >= 0) {
      const wave = THREE.MathUtils.clamp(doneT * 3 - i * 0.18, 0, 1);
      const base = rp.want.need.find((c) => c) ?? 7;
      col = hue(base).multiplyScalar(0.2 + wave * 1.4);
    } else if (rp.lit) col = hue(rp.lit).multiplyScalar(1.1 + Math.sin(time * 2 + i) * 0.15);
    else col = new THREE.Color(0x241c2c);
    rp.mesh.material.color.copy(col);
  });
  roseCore.material.color.copy(solvedAt >= 0 ? new THREE.Color(0xfff2d8).multiplyScalar(THREE.MathUtils.clamp(doneT * 1.5 - 0.6, 0.1, 1.8)) : new THREE.Color(0x2a2232));
  for (const c of candles) c.intensity = 1.1 + (VERIFY ? 0 : Math.sin(time * 9 + c.position.x * 3) * 0.12);
  if (!VERIFY) { dust.rotation.y += dt * 0.01; dust.position.y = Math.sin(time * 0.2) * 0.05; }
  if (solvedAt >= 0) {
    doneT += dt;
    if (doneT > 1.6 && $('done').hidden) {
      const last = levelIdx + 1 >= LEVELS.length;
      const atPar = pieces.size <= L.par;
      $('done-text').textContent = `${L.name}: ${pieces.size} piece${pieces.size === 1 ? '' : 's'} (par ${L.par})${atPar && !hintsUsed ? ', at par' : ''}${hintsUsed ? `, ${hintsUsed} hint${hintsUsed > 1 ? 's' : ''}` : ''}.${last ? ' Every window in the cathedral is lit.' : ''}`;
      $('next').textContent = last ? 'See the chapels' : 'The next chapel';
      $('done').hidden = false;
    }
  }
}
function render() { if (composer) composer.render(); else renderer.render(scene, camera); }

// ------------------------------------------------------------------ tour
// Plays every chapel through the screen, from the stored answers: picks the
// piece in the tray, clicks the floor, clicks again to turn it. In the first
// chapel it sets the mirror the wrong way round first, to show the window stays dark.
const bot = { t: 0, queue: [], mistake: null, mistakeShown: false, hourShown: false, solvedCount: 0, parCount: 0 };
const cellScreen = (x, y) => toScreen(center(x, y, 0), camera);
function planLevel() {
  const q = [];
  L.solution.forEach((s, i) => {
    q.push({ kind: 'select', piece: s.kind });
    q.push({ kind: 'click', x: s.x, y: s.y });
    if (levelIdx === 0 && i === 0) {
      // the wrong way first: turn it to the other orientation, look, then turn it right
      if (s.o === 0) q.push({ kind: 'click', x: s.x, y: s.y });
      q.push({ kind: 'mistake' });
      q.push({ kind: 'click', x: s.x, y: s.y });
    } else for (let k = 0; k < s.o; k++) q.push({ kind: 'click', x: s.x, y: s.y });
  });
  if (L.hours.length > 1 && !bot.hourShown) q.push({ kind: 'hour' });
  q.push({ kind: 'next' });
  return q;
}
function botStep(dt) {
  bot.t += dt;
  if (bot.t < 0.25) return;
  bot.t = 0;
  camera.updateMatrixWorld();
  if (!bot.queue.length) bot.queue = planLevel();
  const a = bot.queue[0];
  if (a.kind === 'select') { const b = [...$('tray').querySelectorAll('button.piece')].find((e) => e.dataset.kind === a.piece); b?.click(); bot.queue.shift(); return; }
  if (a.kind === 'click') { const s = cellScreen(a.x, a.y); bot.lastClick = clickAt(s.x, s.y, 0); bot.queue.shift(); return; }
  if (a.kind === 'mistake') { bot.mistake = { solved: ev.solved, placed: pieces.size }; bot.queue.shift(); return; }
  if (a.kind === 'hour') {
    if (solvedAt < 0) return;
    const b = $('hours').querySelector('button[data-hour="1"]'); b?.click(); bot.hourShown = true; bot.queue.shift(); return;
  }
  if (a.kind === 'next') {
    if ($('done').hidden) return;
    bot.solvedCount++; if (pieces.size === L.par) bot.parCount++;
    bot.queue.shift();
    if (levelIdx + 1 < LEVELS.length) $('next').click();
    else bot.finished = true;
  }
}
const solvedLevel = (idx) => levelIdx === idx && solvedAt >= 0 && doneT > 0.8;
const usesKind = (k) => [...pieces.values()].some((p) => p.kind.startsWith(k));
const wingEnd = (id) => LEVELS.reduce((m, lv, i) => (lv.wing === id ? i : m), -1);
const checks = [
  { name: 'dark-nave', when: () => levelIdx === 0, check: () => !ev.solved && pieces.size === 0 && ev.hours[0].segments.length > 0 },
  { name: 'wrong-way', when: () => bot.mistake !== null, check: () => bot.mistake.solved === false && bot.mistake.placed === 1 },
  { name: 'first-light', when: () => solvedLevel(0), check: () => ev.solved && pieces.size === L.par },
  { name: 'nave', when: () => solvedLevel(wingEnd('nave')), check: () => ev.solved && L.wing === 'nave' },
  { name: 'glass', when: () => solvedLevel(wingEnd('glass')), check: () => ev.solved && usesKind('filter') && L.targets.some((t) => t.need.some((c) => c && c !== 7)) },
  { name: 'crypt', when: () => solvedLevel(wingEnd('crypt')), check: () => ev.solved && usesKind('splitter') },
  { name: 'tower', when: () => solvedLevel(wingEnd('tower')), check: () => ev.solved && usesKind('prism') && new Set(L.targets.flatMap((t) => t.need)).size >= 3 },
  { name: 'both-hours', when: () => L.hours.length > 1 && bot.hourShown && viewHour === 1, check: () => ev.solved && ev.petals.every((p) => p[0].ok && p[1].ok) },
  { name: 'rose', when: () => bot.finished === true, check: () => bot.solvedCount === LEVELS.length && bot.parCount === LEVELS.length },
];

function selfTest() {
  // every chapel: the stored answer lights it, the empty nave does not, and the
  // solver proves no layout with fewer pieces works (par), as tools/gen.mjs does
  const t0 = performance.now();
  const results = LEVELS.map((lv) => ({ id: lv.id, ...prove(lv) }));
  const bad = results.filter((r) => !r.ok || r.par !== LEVELS.find((lv) => lv.id === r.id).par);
  return {
    pass: bad.length === 0,
    summary: `${LEVELS.length} chapels in ${WINGS.length} wings, par proven for ${results.length - bad.length}${bad.length ? `; failed: ${bad.map((b) => `${b.id} (${b.why ?? `par ${b.par}`})`).join(', ')}` : ''} in ${Math.round(performance.now() - t0)} ms`,
    levels: results.map((r) => ({ id: r.id, par: r.par ?? null, answers: r.answers ?? null })),
  };
}

resize();
startLevel(VERIFY || AUTO ? 0 : Math.min(progress.last ?? 0, LEVELS.length - 1));
const help = wireHelp();
const api = harness({
  checks, tick, render, selfTest, bot: botStep,
  paused: () => help.isOpen() || !$('map').hidden,
  extraState: () => ({ level: levelIdx, chapel: L.id, placed: pieces.size, solved: ev?.solved ?? false, hour: viewHour, solvedChapels: bot.solvedCount, atPar: bot.parCount }),
  winNote: () => `all ${LEVELS.length} chapels lit at par through the screen, one wrong-way mirror left the window dark, both hours of the clock checked`,
});
if (!VERIFY && !AUTO && Object.keys(progress.solved).length === 0) help.open();
api.start();

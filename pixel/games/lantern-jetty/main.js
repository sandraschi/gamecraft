// @ts-check
// Lantern Jetty — a GameCraft pixel-track game on the pixelcore engine.
//
// The level is plan.json: its play-plane slabs are the collision grid, its lamps are the lights, its palette is the
// first frame. This file adds the game on top: the keeper walks the jetty, trims the three lamp wicks on the way, and
// lights the beacon at the far end. The rules live in `winRule` so `selfTest` can check them without a browser.
//
// The page also implements the GameCraft web-family harness contract (`window.__gamecraft`): ready, state(),
// autoplay(), step(n), render(), selfTest(). `?verify=1` keeps the page's own loop stopped, so the gate owns time.
//
//   node ../../vendor/pixelcore/scripts/round.mjs                     # the look loop (from this folder)
//   node ../../vendor/pixelcore/scripts/shot.mjs index.html --out shots/look.png --gpu swiftshader --step 60 --scale 2
//   node ../../scripts/verify.mjs lantern-jetty                             # the GameCraft gate
import plan from './plan.json' with { type: 'json' };
import {
  createApp, STEP, setFrame, withUrlEnv, bakeScene, blockoutScene, planGrid, planShapeBox, Z, FACE_MIN_H,
  rampFrom, buildPalette, registerPalette, hexToLinear,
  shapeMask, shapeFn, formRelief, formPlane, patternOf, paintSurface,
  createTilemap, createMoverWorld, createPlatformer, createPilot, createVirtualInput, createCamera, createHero,
  createWind, createLife, createLamp, createCollider, createParticles, createAmbience,
  Plate, cloudBank, planeTones,
} from '../../vendor/pixelcore/assets/engine/pixelcore.js';

const [W, H] = plan.size, S = setFrame(W, H), px = S.px;
const WIN_MARKER = 'GameCraft: beacon lit';
const TICK_LIMIT = 5400;                       // 90 s of play: past this the tour has failed, not "still walking"

// ---- 0. The harness contract's shared state (filled by the sim while the gate steps it) -------------------------
/** @type {{ ready: boolean, steps: number, won: boolean, failed: string | null, checkpoints: { name: string, step: number }[], log: string[] }} */
const st = { ready: false, steps: 0, won: false, failed: null, checkpoints: [], log: [] };
let AUTO = false;                              // the autopilot drives while true; the gate sets this through autoplay()
const mark = (/** @type {string} */ m) => { const line = `GameCraft: ${m}`; st.log.push(line); console.log(line); };

// ---- 1. The plan: its picture, its palette, its collision -------------------------------------------------------
const PLAY = (plan.planes.find((/** @type {any} */ p) => p.depth === 0 && p.name !== 'sky') ?? {}).name;
/** ground and ledges seen in section: the collision grid, painted by the `ground` stage @param {any} s */
const isSlab = (s) => s.plane === PLAY && s.material?.cast === 'slab' && s.figure !== true;
const B = blockoutScene(plan, { view: [W, H], figures: false });
const ART = blockoutScene({ ...plan, shapes: plan.shapes.filter((/** @type {any} */ s) => !isSlab(s)) }, { view: [W, H], figures: false });
const GRID = planGrid(plan, [W, H], { slopes: true });
const slab = plan.shapes.filter(isSlab).sort((/** @type {any} */ a, /** @type {any} */ b) => b.shape.box?.[2] * b.shape.box?.[3] - a.shape.box?.[2] * a.shape.box?.[3])[0];
const GROUND = (slab && plan.palette.ramps[slab.material.ramp]) || [0x2b313c, 0x454d5a, 0x5f6878, 0x848e9d, 0xa9b3c2];
const GBODY = Math.min(GROUND.length - 2, Math.max(1, slab?.material.body ?? GROUND.length >> 1));

// The keeper, dark → light. A mustard oilskin against the cold stone, dark trousers, a teal scarf the scene does not
// hold elsewhere, skin two steps off the coat: the figure reads by silhouette at 1× and keeps its parts apart.
const SKIN = rampFrom([0x3a1f14, 0x8a5230, 0xd08e5e, 0xf0be94, 0xffe2c4], 6);
const COAT = rampFrom([0x2a2410, 0x6b5a1e, 0xb79a34, 0xe8cc62, 0xfff0a8], 6);
const LEGS = rampFrom([0x0a0d14, 0x1a2130, 0x2c3446], 5);
const SCARF = rampFrom([0x07303a, 0x0f6a74, 0x3fc0b0], 5);
const HAIR = rampFrom([0x120804, 0x2e1408, 0x54290f], 5);
registerPalette('plan', buildPalette({ colors: B.colors, ramps: [SKIN, COAT, LEGS, SCARF, HAIR] }));

const ENV = withUrlEnv(B.stack.apply({ ...B.env, palette: 'plan', areas: [], bloom: { halo: 0 }, lights: { dither: 0.02 } }));

/** the plan's lamps as the checks read them (a light takes LINEAR rgb) */
const LIGHTS = B.lamps.map((l, i) => {
  const [w, h] = B.layerBox[l.layer], on = [0, 0];
  for (const s of /** @type {any[]} */ (plan.shapes)) {
    const b = B.layerOf[s.plane] === l.layer && !s.figure && planShapeBox(s.shape), u = b && l.x / w - b[0], v = b && l.y / h - b[1];
    if (b && u >= 0 && u <= b[2] && v >= 0 && v <= b[3]) on[/light|opening/.test(s.role) ? 0 : 1]++;
  }
  return { name: `lamp${i + 1}`, ...l, color: hexToLinear(l.color), kind: 'point', intensity: 1, ...(on[0] && on[1] ? { soft: true, intensity: 0.3 } : {}) };
});
/** the three wicks on the jetty and the beacon at the far end (plan order: path lamps first, beacon last) */
const WICKS = LIGHTS.slice(0, 3).map((l) => l.x);
const BEACON_X = (LIGHTS[3] ?? LIGHTS[LIGHTS.length - 1]).x;

/** The ground, from the grid's own tiles. @type {import('../../vendor/pixelcore/assets/engine/world/bake.js').StageDef} */
const ground = {
  name: 'ground', paint(ctx) {
    const P = ctx.layers.surface, s = /** @type {NonNullable<typeof ctx.surface>} */ (ctx.surface), seed = ctx.seed;
    const body = shapeMask(s.solid, s.w, s.h), crust = shapeFn(0, 0, s.w, s.h, (x, y) => (s.solid[y * s.w + x] && s.up[y * s.w + x] <= 2 ? 1 : 0));
    paintSurface(P, body, formRelief({ surface: s, round: px(8), bumps: [[0.02 / S.k, S.len(9)], [0.06 / S.k, S.len(4)]], seed }),
      { ramp: GROUND, body: GBODY, pattern: patternOf('courses', { cell: [px(46), px(7)], seed: seed + 1 }), wear: 0.35, occ: 255, seed: seed + 1 }, { z: Z.SURFACE });
    paintSurface(P, crust, formPlane({ pitch: 60 }), { ramp: GROUND, body: GBODY + 1, occ: 255 }, { z: Z.SURFACE, ztest: false });
  },
};

// ---- 1b. The sky: clouds over the plan's banded box -------------------------------------------------------------
// The plan can band a sky (a plain box on the 'sky' plane) but it cannot shape one: a shape with an edge or a pattern
// stops being a sky box and renders as a slab. So the clouds are a bake stage on the same layer, painted as tone
// indices (a lit cap, a body, an underside) - silhouettes that survive haze and the palette snap, not flat blobs.
const SKY_PLANE = B.stack.planes.find((p) => p.name === 'sky');
const SKY_Z = SKY_PLANE?.z ?? 0.94;
const SKY_RAMP = plan.palette.ramps.r10 ?? [0x040a12, 0x0e1726, 0x1a2536, 0x2b3a50];
/** @type {import('../../vendor/pixelcore/assets/engine/world/bake.js').StageDef} */
const clouds = {
  name: 'clouds',
  paint(ctx) {
    const L = ctx.layers.sky;
    if (!L) return;
    const tones = planeTones(SKY_RAMP, SKY_Z, plan.light?.haze?.color ?? 0x4a5a7a, 4, { strength: 0.3, from: 0.05, to: 0.55 });
    const P = new Plate(L.w, L.h);
    cloudBank(P, {
      top: Math.round(L.h * 0.09), bottom: Math.round(L.h * 0.23),
      tones: { under: 1, body: 2, cap: 3 }, seed: ctx.seed + 11,
      size: px(12), gaps: 0.55, lightX: 1,
    });
    P.flush(L.brush({ z: SKY_Z, occ: 0, emis: 0 }), tones);
  },
};

// ---- 2. The hero ------------------------------------------------------------------------------------------------
const AH = px(26), HERO_H = AH >= 20 && AH < FACE_MIN_H + 2 ? FACE_MIN_H + 2 : AH;
const END = Math.ceil(HERO_H / 2);
const MAP = createTilemap(GRID, { inset: END });
const HERO = createHero({ H: HERO_H, skin: SKIN, top: COAT, legs: LEGS, hair: HAIR, brow: LEGS[0], outline: 0x05070b, head: 0.34, z: Z.HERO,
  name: 'keeper', face: true, cloth: { joint: 'neck', ramp: SCARF, n: 6 },
  ground: (x, y) => MAP.groundBelow(x, y - 2, H) });
const IDLE = createVirtualInput(['left', 'right', 'up', 'down', 'jump']);

/** the first standing place at or after column x: [x, y of the ground's top] @param {number} x */
function standAt(x) {
  for (let e = (END >> 3) + 1, tx = Math.max(e, Math.min(GRID.w - 1 - e, x >> 3)); tx < GRID.w - e; tx++)
    for (let ty = 1; ty < GRID.h; ty++) if (GRID.kinds[ty * GRID.w + tx] === 1 && GRID.kinds[(ty - 1) * GRID.w + tx] === 0) return [tx * 8 + 4, ty * 8];
  return [x, GRID.pxH - 8];
}

/**
 * The rule, kept pure so `selfTest` can check it without a browser: the beacon only lights when every wick on the
 * jetty is trimmed AND the keeper is standing at the door.
 * @param {{ trimmed: number, wicks: number, x: number, beaconX: number }} s
 * @returns {boolean}
 */
export function winRule(s) {
  return s.trimmed >= s.wicks && s.x >= s.beaconX;
}

/**
 * The running game, built fresh on every reset (same seed = the same run again).
 * @param {any} app
 */
function createSim(app) {
  const seed = app.seed, [sx, sy] = standAt(B.start[0]);
  const cam = createCamera({ viewW: W, viewH: H, seed });
  const sim = {
    cam, done: false, trimmed: 0, ticks: 0, fired: /** @type {boolean[]} */ ([false, false, false]),
    world: /** @type {any} */ (null), ctl: /** @type {any} */ (null), pilot: /** @type {any} */ (null),
    life: /** @type {any} */ (null), wind: /** @type {any} */ (null),
    reset() {
      sim.world = createMoverWorld(MAP);
      sim.ctl = createPlatformer(sim.world, sx - 4, sy - 16, { onEvent: (/** @type {string} */ type, /** @type {any} */ e) => app.events.emit(type, e) });
      sim.pilot = createPilot(sim.ctl, [{ to: BEACON_X }], { onEvent: (/** @type {string} */ type) => { if (type === 'stuck') sim.stuck = true; } });
      sim.done = false; sim.trimmed = 0; sim.ticks = 0; sim.fired = [false, false, false]; sim.stuck = false;
      HERO.reset(sim.ctl.anim.x, sim.ctl.anim.y, 1);
      sim.wind = createWind({ x: S.len(10), gust: S.len(16), seed });
      ENV.areas.length = 0;
      sim.ps = createParticles({ capacity: 256, seed });
      // spray off the breakwater: 1 px marks, low alpha, no emissive - the palette snap turns brighter specks to noise
      const SPRAY = sim.ps.define({ angle: -80, spread: 22, speed: [10, 24], life: [0.45, 0.95], gravity: 55, drag: 1.2,
        size: [2, 1], colors: [0xc8d8e0, 0x8fa8bd], alpha: [0.75, 0], blend: 'alpha' });
      sim.life = createLife({ wind: sim.wind, particles: sim.ps, events: app.events, collider: createCollider({ tilemap: MAP }), view: [W, H], seed, layers: B.stack });
      for (const [i, l] of B.lamps.entries()) {
        const plane = B.stack.planes.find((p) => p.name === l.layer);
        const { name, color, intensity, soft } = LIGHTS[i];
        sim.life.add(createLamp({ x: l.x, y: l.y, color, intensity, soft, radius: l.radius, model: 'steady', important: i === 0, name, ...(plane ? { plane } : {}) }));
      }
      // one row per stretch of breakwater: a point emitter that puffs a few drops at a time
      const rows = [];
      for (let i = 1; i <= 7; i++) rows.push({ source: 'emitter', x: (GRID.pxW / 8) * i, y: Math.round(GRID.pxH * 0.84), emit: SPRAY, puff: [3, 0.5, 1.6] });
      sim.amb = sim.life.add(createAmbience(sim.ps, rows, { seed }));
      cam.setScene({ pxW: GRID.pxW, pxH: GRID.pxH });
      cam.snap(sim.ctl.body);
    },
    /** one wick trimmed per pass, each once, in order; the checkpoint records where the keeper was */
    trim() {
      for (let i = 0; i < WICKS.length; i++) {
        if (sim.fired[i]) continue;
        if (Math.abs(sim.ctl.anim.x - WICKS[i]) <= px(9)) {
          sim.fired[i] = true;
          sim.trimmed++;
          st.checkpoints.push({ name: `wick-${i + 1}`, step: st.steps });
          mark(`wick ${i + 1} trimmed`);
          return;
        }
      }
    },
    /** One fixed tick. @param {number} dt @param {any} input the keys, or the autopilot's */
    step(dt, input) {
      const { world, ctl, pilot, life, wind } = sim;
      sim.ticks++;
      world.update(dt);
      if (AUTO) pilot.update(dt);
      ctl.update(dt, AUTO ? pilot.input : input);
      if (ctl.body.y > GRID.pxH + px(40)) { ctl.body.x = sx - 4; ctl.body.y = sy - 16; }
      if (!sim.done) sim.trim();
      HERO.update(dt, ctl.anim, wind.sample);
      life.actor(ctl.body, ctl.anim.vx, ctl.anim.vy);
      life.update(dt, cam);
      sim.ps.update(dt, MAP, wind.sample);
      cam.update(dt, ctl.body);
      if (!sim.done && winRule({ trimmed: sim.trimmed, wicks: WICKS.length, x: ctl.anim.x, beaconX: BEACON_X - px(6) })) {
        sim.done = true;
        st.won = true;
        st.checkpoints.push({ name: 'beacon', step: st.steps });
        mark('beacon lit');
        mark('tour complete, win');
      }
      if (!sim.done && sim.ticks > TICK_LIMIT && !st.failed) {
        st.failed = `no win in ${TICK_LIMIT} ticks (wicks trimmed: ${sim.trimmed}/${WICKS.length})`;
        mark(st.failed);
      }
    },
  };
  sim.reset();
  return sim;
}

// ---- 3. The scene and the app -----------------------------------------------------------------------------------
let lifeStats = () => /** @type {any} */ (null);
/** @type {ReturnType<typeof createSim> | null} */
let simRef = null;

/** @param {any} app */
function level(app) {
  const baked = bakeScene({ grid: GRID, layers: B.stack.layers, stages: [ground, ...ART.stages, clouds], view: [W, H], size: B.size, seed: B.seed });
  const sim = createSim(app);
  lifeStats = () => sim.life.stats;
  const scene = {
    camera: sim.cam,
    enter() {
      app.renderer.setEnvironment(ENV);
      app.renderer.preloadPalette('plan');
      app.setLayers(baked);
    },
    update(/** @type {number} */ dt) { sim.step(dt, app.input); },
    time(/** @type {number} */ t) {
      sim.reset();
      for (let i = 0, n = Math.round(t / STEP); i < n; i++) sim.step(STEP, IDLE);
    },
    render(/** @type {any} */ r) {
      sim.life.draw(r.batch, 0, r.camera);
      HERO.draw(r);
      sim.life.draw(r.batch, 1);
      sim.life.drawFx(r.fx);
      if (sim.ps) sim.ps.drawInto(r.batch, r.fx, sim.amb ? { ...sim.amb.styles } : {});
      sim.life.lights(r);
      sim.life.areas(ENV);
    },
    inspect() {
      const A = sim.ctl.anim;
      return { x: Math.round(A.x), y: Math.round(A.y), vx: Math.round(A.vx), vy: Math.round(A.vy), grounded: !!A.grounded, state: A.state,
        wicks: { trimmed: sim.trimmed, of: WICKS.length, x: WICKS.map(Math.round) }, beaconX: Math.round(BEACON_X),
        camX: Math.round(sim.cam.x), done: sim.done, ticks: sim.ticks, warnings: [...B.warnings, ...sim.life.warnings], life: { ...sim.life.stats } };
    },
    boxes() { const A = sim.ctl.anim; return [{ name: 'keeper', role: 'hero', state: HERO.states.state, x: A.x - px(8), y: A.y - HERO_H - 2, w: px(16), h: HERO_H + 2 }]; },
  };
  simRef = scene;
  return scene;
}

const canvas = /** @type {HTMLCanvasElement} */ (document.getElementById('view'));
const params = new URLSearchParams(location.search);
const VERIFY = params.has('verify');
const app = await createApp({ canvas, width: W, height: H, seed: B.seed, scenes: { level }, initial: 'level',
  input: { preset: 'platformer' }, rendererOptions: { depth: B.stack.depth }, audio: { manifest: {}, storageKey: 'game.jetty.audio' } });
const page = /** @type {any} */ (globalThis).__px;
if (page) { page.life = () => lifeStats(); page.lights = () => LIGHTS; }
app.start();
canvas.focus();
if (VERIFY) page?.pause(true);                 // the gate owns time: no page loop, no gesture-gated audio
if (params.has('demo')) AUTO = true;

// ---- 4. The GameCraft harness contract --------------------------------------------------------------------------
const api = {
  version: 1,
  get ready() { return st.ready; },
  state() {
    const s = simRef?.inspect() ?? {};
    return { ready: st.ready, steps: st.steps, won: st.won, failed: st.failed, checkpoints: st.checkpoints, log: st.log, autoplay: AUTO, win_marker: WIN_MARKER, ...s };
  },
  autoplay() { AUTO = true; mark('autoplay start'); return true; },
  /** fixed steps, stopped at a new checkpoint (or at the win/loss), so the gate can photograph it */
  step(n = 1) {
    const seen = st.checkpoints.length;
    let left = n;
    while (left > 0 && !st.won && !st.failed) {
      const chunk = Math.min(30, left);
      page?.step(chunk);                       // pixelcore: pause, run `chunk` fixed ticks, render once
      st.steps += chunk; left -= chunk;
      if (st.checkpoints.length !== seen) break;
    }
    if (!st.won && !st.failed && st.steps >= TICK_LIMIT) st.failed = `no win in ${TICK_LIMIT} ticks`;
    return api.state();
  },
  render() { page?.step(0); return true; },
  /** pure design check: the beacon lights only with every wick trimmed and the keeper at the door */
  selfTest() {
    const cases = [
      { name: 'no wicks, at the door', s: { trimmed: 0, wicks: 3, x: 100, beaconX: 90 }, win: false },
      { name: 'all wicks, not at the door', s: { trimmed: 3, wicks: 3, x: 10, beaconX: 90 }, win: false },
      { name: 'two of three, at the door', s: { trimmed: 2, wicks: 3, x: 100, beaconX: 90 }, win: false },
      { name: 'all wicks, at the door', s: { trimmed: 3, wicks: 3, x: 100, beaconX: 90 }, win: true },
    ];
    const checks = cases.map((c) => ({ name: c.name, ok: winRule(c.s) === c.win }));
    const pass = checks.every((c) => c.ok);
    return { pass, checks, summary: pass ? `${checks.length} rule cases hold` : 'the win rule is wrong' };
  },
};
/** @type {any} */ (globalThis).__gamecraft = api;
st.ready = true;
mark('ready');

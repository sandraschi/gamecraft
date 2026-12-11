// Pixel-track gate. Every games/<slug>/ must
//   1. boot in headless Chrome (WebGL2 via SwiftShader) with zero console errors and zero page exceptions,
//      and expose window.__gamecraft.ready (the same contract the three.js family uses);
//   2. win its own scripted tour inside the step budget from game.json, printing the win marker to the console,
//      asserting real state at each checkpoint (each wick trimmed, the beacon lit) - not just "the hero moved";
//   3. produce a thumbnail and one screenshot per checkpoint, and pass selfTest() when the game ships one.
//
// Results go to games/<slug>/verify.json, in the same shape the web family writes, so the Rust catalog
// (crates/gamecraft-mcp/src/catalog.rs) reads both families without a second parser. Exit code 1 if any game fails.
//
//   node scripts/verify.mjs                 all games
//   node scripts/verify.mjs lantern-jetty   one game
//   PX_GPU=auto node scripts/verify.mjs     try the GPU first (default: swiftshader, deterministic)
//
// Zero npm dependencies: the vendored pixelcore harness drives Chrome over CDP, the vendored server serves this tree.
// Node 22+ (the harness needs the global WebSocket); Chrome/Chromium must be installed (CHROME overrides the search).
import { existsSync, mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { startServer } from '../vendor/pixelcore/scripts/serve.mjs';
import { launch, findChrome } from '../vendor/pixelcore/scripts/harness.mjs';

const PIXEL = resolve(fileURLToPath(new URL('..', import.meta.url)));
const GAMES = join(PIXEL, 'games');
const only = process.argv[2];
const slugs = readdirSync(GAMES, { withFileTypes: true })
  .filter((d) => d.isDirectory() && existsSync(join(GAMES, d.name, 'game.json')))
  .map((d) => d.name)
  .filter((s) => !only || s === only);
if (slugs.length === 0) {
  console.error(only ? `no pixel game named ${only}` : 'no pixel games found');
  process.exit(1);
}

/** Windows/macOS/Linux Chrome locations the vendored finder does not list (upstream knows only mac/linux). */
function chromeOnThisMachine() {
  const found = findChrome();
  if (found) return found;
  const candidates = [
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
    join(process.env.LOCALAPPDATA ?? '', 'Google', 'Chrome', 'Application', 'chrome.exe'),
    join(process.env.PROGRAMFILES ?? '', 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
  ];
  return candidates.find((p) => p && existsSync(p)) ?? null;
}

const chromePath = chromeOnThisMachine();
if (!chromePath) {
  console.error('verify: Chrome/Chromium not found. Install it, or set CHROME=C:\\path\\to\\chrome.exe');
  process.exit(1);
}

const server = await startServer({ port: 0, root: PIXEL });
const base = `http://127.0.0.1:${server.port}`;

let failures = 0;
for (const slug of slugs) {
  const dir = join(GAMES, slug);
  const meta = JSON.parse(readFileSync(join(dir, 'game.json'), 'utf8'));
  const shotsDir = join(dir, 'shots');
  mkdirSync(shotsDir, { recursive: true });
  for (const f of readdirSync(shotsDir)) if (f.endsWith('.png')) unlinkSync(join(shotsDir, f));

  const page = await launch({
    base, gpu: process.env.PX_GPU ?? 'swiftshader', chromePath,
    width: 960, height: 540, hook: '__px', quiet: true,
  });
  const errors = [];
  const warnings = [];
  const markers = [];
  page.on('console', (/** @type {{ type: string, text: string }} */ m) => {
    if (m.type === 'error') errors.push(m.text);
    else if (m.type === 'warning') warnings.push(m.text);
    if (m.text.startsWith('GameCraft:')) markers.push(m.text);
  });
  const t0 = Date.now();
  /** @type {Record<string, unknown>} */
  const result = { slug, title: meta.title, engine: meta.engine ?? 'pixelcore', date: new Date().toISOString() };
  try {
    await page.goto(`${base}/games/${slug}/?verify=1&mute=1`, { timeout: 90_000 });
    await page.waitFor('window.__gamecraft && window.__gamecraft.ready === true', { timeout: 90_000 });
    result.boot_ms = Date.now() - t0;

    const self = await page.eval('window.__gamecraft.selfTest ? window.__gamecraft.selfTest() : null');
    if (self) result.self_test = self;

    await page.eval('window.__gamecraft.autoplay()');
    const budget = meta.step_budget ?? 6000;
    let st = null;
    let seen = 0;
    const shots = [];
    while (true) {
      st = await page.eval('window.__gamecraft.step(300)');
      while (seen < st.checkpoints.length) {
        const cp = st.checkpoints[seen++].name;
        await page.eval('window.__gamecraft.render()');
        const file = join(shotsDir, `${String(seen).padStart(2, '0')}-${cp}.png`);
        await page.shot(file);
        shots.push(`shots/${String(seen).padStart(2, '0')}-${cp}.png`);
        if (cp === meta.thumb_checkpoint) await page.shot(join(dir, 'thumb.png'));
      }
      if (st.won || st.failed || !st.autoplay || st.steps >= budget) break;
    }
    result.steps = st.steps;
    result.sim_seconds = +(st.steps / 60).toFixed(1);
    result.checkpoints = st.checkpoints;
    result.shots = shots;
    result.wicks = st.wicks ?? null;
    result.won = st.won === true && markers.includes(meta.win_marker);
    result.failed = st.failed ?? (st.won ? null : st.steps >= budget ? `step budget ${budget} exhausted` : 'autoplay stopped without a win');
  } catch (e) {
    result.won = false;
    result.failed = `harness: ${e instanceof Error ? e.message : String(e)}`;
  }
  result.wall_ms = Date.now() - t0;
  result.console_errors = [...errors, ...page.errors];
  result.console_warnings = warnings.slice(0, 20);
  result.markers = markers;
  const selfOk = !result.self_test || result.self_test.pass;
  result.pass = result.won === true && result.console_errors.length === 0 && selfOk;
  if (!selfOk) result.failed = `${result.failed ?? ''} self_test failed`.trim();
  writeFileSync(join(dir, 'verify.json'), `${JSON.stringify(result, null, 2)}\n`);
  console.log(`${slug}: ${result.pass ? 'PASS' : 'FAIL'}  steps=${result.steps ?? '-'}  errors=${result.console_errors.length}  ${result.failed ?? ''}`);
  if (!result.pass) failures++;
  await page.close();
}

await server.close();
if (failures > 0) {
  console.log(`${failures} pixel game(s) unproven`);
  process.exit(1);
}
console.log('all pixel games win');

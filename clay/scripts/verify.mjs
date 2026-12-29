// Claymation-track gate. Every clay/games/<slug>/ must:
//   1. boot in headless Chrome (WebGL2 via SwiftShader) with zero console errors/exceptions
//      and expose window.__gamecraft.ready === true;
//   2. pass selfTest() when present;
//   3. win its scripted autoplay tour inside step_budget, printing win_marker to console;
//   4. emit verify.json, thumb.png, and one PNG per checkpoint in shots/.
//
// Zero extra npm deps: uses Node's built-in http server + Chrome CDP harness from pixel/vendor/pixelcore.
//
//   node clay/scripts/verify.mjs                all clay games
//   node clay/scripts/verify.mjs clay-meadow    one clay game
import { createServer } from 'node:http';
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch, findChrome } from '../../pixel/vendor/pixelcore/scripts/harness.mjs';

const CLAY = resolve(fileURLToPath(new URL('..', import.meta.url)));
const REPO = resolve(CLAY, '..');
const GAMES = join(CLAY, 'games');
const THREE_BUILD = join(REPO, 'web', 'node_modules', 'three', 'build');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm',
};

const only = process.argv[2];
const slugs = readdirSync(GAMES, { withFileTypes: true })
  .filter((d) => d.isDirectory() && existsSync(join(GAMES, d.name, 'game.json')))
  .map((d) => d.name)
  .filter((s) => !only || s === only);

if (slugs.length === 0) {
  console.error(only ? `no clay game named ${only}` : 'no clay games found');
  process.exit(1);
}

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
  console.error('verify: Chrome/Chromium not found. Set CHROME=C:\\path\\to\\chrome.exe');
  process.exit(1);
}

function startStaticServer() {
  return new Promise((res) => {
    const srv = createServer((req, reply) => {
      const urlPath = decodeURIComponent((req.url ?? '/').split('?')[0]);
      let filePath = null;
      if (urlPath.startsWith('/vendor/three/')) {
        filePath = resolve(THREE_BUILD, '.' + urlPath.slice('/vendor/three'.length));
      } else if (urlPath.startsWith('/clay/')) {
        let rel = urlPath.slice('/clay/'.length);
        if (rel.endsWith('/')) rel += 'index.html';
        filePath = resolve(CLAY, rel);
      }
      if (!filePath || !existsSync(filePath) || !statSync(filePath).isFile()) {
        reply.writeHead(404);
        reply.end('not found');
        return;
      }
      const type = MIME[extname(filePath).toLowerCase()] ?? 'application/octet-stream';
      reply.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' });
      reply.end(readFileSync(filePath));
    });
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      res({ port: typeof addr === 'object' && addr ? addr.port : 0, close: () => srv.close() });
    });
  });
}

const server = await startStaticServer();
const base = `http://127.0.0.1:${server.port}`;
let failures = 0;

for (const slug of slugs) {
  const dir = join(GAMES, slug);
  const meta = JSON.parse(readFileSync(join(dir, 'game.json'), 'utf8'));
  const shotsDir = join(dir, 'shots');
  mkdirSync(shotsDir, { recursive: true });
  for (const f of readdirSync(shotsDir)) if (f.endsWith('.png')) unlinkSync(join(shotsDir, f));

  const page = await launch({
    base,
    gpu: process.env.CLAY_GPU ?? 'swiftshader',
    chromePath,
    width: 960,
    height: 540,
    hook: '__clay',
    quiet: true,
  });

  const errors = [];
  const warnings = [];
  const markers = [];
  page.on('console', (m) => {
    if (m.type === 'error') errors.push(m.text);
    else if (m.type === 'warning') warnings.push(m.text);
    if (m.text.startsWith('GameCraft:')) markers.push(m.text);
  });

  const t0 = Date.now();
  const result = { slug, title: meta.title, engine: meta.engine ?? 'claymation', date: new Date().toISOString() };
  try {
    await page.goto(`${base}/clay/games/${slug}/?verify=1&mute=1`, { timeout: 90_000 });
    await page.waitFor('window.__gamecraft && window.__gamecraft.ready === true', { timeout: 90_000 });
    result.boot_ms = Date.now() - t0;

    const self = await page.eval('window.__gamecraft.selfTest ? window.__gamecraft.selfTest() : null');
    if (self) result.self_test = self;

    await page.eval('window.__gamecraft.autoplay()');
    const budget = meta.step_budget ?? 3600;
    let st = null;
    let seen = 0;
    const shots = [];
    while (true) {
      st = await page.eval('window.__gamecraft.step(120)');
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
  result.pass = result.won && result.console_errors.length === 0 && selfOk;

  await page.close();
  writeFileSync(join(dir, 'verify.json'), JSON.stringify(result, null, 2) + '\n');
  const tag = result.pass ? 'PASS' : 'FAIL';
  console.log(`[${tag}] clay/${slug}  boot=${result.boot_ms ?? '?'}ms  steps=${result.steps ?? '?'}  errors=${result.console_errors.length}`);
  if (!result.pass) {
    failures++;
    if (result.failed) console.error('  failed:', result.failed);
    if (result.console_errors.length) console.error('  errors:', result.console_errors);
  }
}

server.close();
process.exit(failures > 0 ? 1 : 0);

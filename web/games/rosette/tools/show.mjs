// Print levels as text: node web/games/rosette/tools/show.mjs [id ...]
// Windows are the arrow of their light (> v < ^), petals a letter for the colour
// they want (r g b y m c w, x = must stay dark), pieces of the stored answer:
// / \ mirrors, S T splitters (/ \), P prism, F filter.
import { LEVELS } from '../levels.js';
const COL = 'xrgybmcw';
const ARROW = { E: '>', S: 'v', W: '<', N: '^' };
const want = new Set(process.argv.slice(2));
for (const lv of LEVELS) {
  if (want.size && !want.has(lv.id)) continue;
  console.log(`\n${lv.id} ${lv.name}  par ${lv.par}  pieces ${JSON.stringify(lv.pieces)}`);
  lv.hours.forEach((hr, hi) => {
    const g = lv.grid.map((r) => [...r]);
    for (const s of hr.sources) g[s.y][s.x] = ARROW[s.dir];
    for (const t of lv.targets) g[t.y][t.x] = COL[t.need[hi]];
    for (const p of lv.solution) g[p.y][p.x] = p.kind === 'mirror' ? (p.o ? '\\' : '/') : p.kind === 'splitter' ? (p.o ? 'T' : 'S') : p.kind === 'prism' ? 'P' : 'F';
    console.log(`  ${hr.name}`);
    for (const row of g) console.log(`    ${row.join(' ')}`);
  });
}

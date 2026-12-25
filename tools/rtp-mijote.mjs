// Simule le vrai moteur de ca-mijote/index.html : node tools/rtp-mijote.mjs [tours]
import {readFileSync} from 'node:fs';
const html = readFileSync(process.argv[3] || new URL('../ca-mijote/index.html', import.meta.url), 'utf8');
(0, eval)(html.match(/<script id="engine">([\s\S]*?)<\/script>/)[1]);
const E = globalThis.Engine, N = +process.argv[2] || 1e6, S = E.fresh();
S.bet = 20;
let base = 0, free = 0, launches = 0, combos = 0, hits = 0, max = 0, last = '';
const pots = [0, 0, 0, 0], solo = {};
for (let i = 0; i < N;) {
  const o = E.round(S);
  if (!o.free) { i++; base += o.total; if (o.total) hits++; }
  if (o.launch) { launches++; last = o.launch.join(''); o.launch.forEach((x, k) => pots[k] += x); if (o.launch.filter(Boolean).length > 1) combos++; }
  if (o.end) { free += o.freeWin; max = Math.max(max, o.freeWin / 20); const s = solo[last] ??= [0, 0]; s[0]++; s[1] += o.freeWin / 20; }
}
const pc = x => (100 * x / (N * 20)).toFixed(2) + ' %';
console.log(JSON.stringify({ tours: N, retour: pc(base + free), base: pc(base), marmites: pc(free), toursGagnants: (100 * hits / N).toFixed(1) + ' %',
  unBonusTousLes: Math.round(N / launches), combos: (100 * combos / launches).toFixed(0) + ' %', chaqueMarmiteTousLes: pots.map(p => Math.round(N / p)), meilleurBonus: Math.round(max) + 'x',
  gainMoyen: Object.fromEntries(Object.entries(solo).map(([k, v]) => [k, +(v[1] / v[0]).toFixed(1)])) }));

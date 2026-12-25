// Simule le vrai moteur de ca-mijote/index.html : node tools/rtp-mijote.mjs [tours]
import {readFileSync} from 'node:fs';
const html = readFileSync(process.argv[3] || new URL('../ca-mijote/index.html', import.meta.url), 'utf8');
(0, eval)(html.match(/<script id="engine">([\s\S]*?)<\/script>/)[1]);
const E = globalThis.Engine, N = +process.argv[2] || 1e6, S = E.fresh();
S.bet = 20;
let base = 0, bonus = 0, launches = 0, combos = 0, max = 0, steps = 0, supers = 0;
const solo = {};
for (let i = 0; i < N; i++) {
  const o = E.round(S); base += o.total;
  if (!o.launch) continue;
  launches++; if (o.launch.filter(Boolean).length > 1) combos++;
  let ev, n = 0; do { ev = E.step(S); n++; for (const g of ev.grids) if (g.jackpot) supers++; } while (!ev.end);
  steps += n; bonus += ev.win; max = Math.max(max, ev.win / 20);
  const s = solo[o.launch.join('')] ??= [0, 0, 0]; s[0]++; s[1] += ev.win / 20; s[2] += n;
}
const pc = x => (100 * x / (N * 20)).toFixed(2) + ' %';
console.log(JSON.stringify({ tours: N, retour: pc(base + bonus), rouleaux: pc(base), service: pc(bonus), unServiceTousLes: Math.round(N / launches), combos: (100 * combos / launches).toFixed(0) + ' %',
  superTousLes: Math.round(launches / supers) + ' services', coupsMoyens: +(steps / launches).toFixed(1), meilleur: Math.round(max) + 'x', gainEtCoups: Object.fromEntries(Object.entries(solo).map(([k, v]) => [k, (v[1] / v[0]).toFixed(1) + 'x/' + (v[2] / v[0]).toFixed(0)])) }));

// Simule le vrai moteur de index.html : node tools/rtp.mjs [tours]
import {readFileSync} from 'node:fs';
const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
(0, eval)(html.match(/<script id="engine">([\s\S]*?)<\/script>/)[1]);
const E = globalThis.Engine, N = +process.argv[2] || 2e6, BET = 20;
let base = 0, free = 0, pizza = 0, embers = 0, eruptions = 0, pizzas = 0, hits = 0, max = 0;
for (let i = 0; i < N; i++) {
  const g = E.roll(false), r = E.score(g, BET);
  base += r.total; if (r.total) hits++; max = Math.max(max, r.total);
  embers += g.flat().filter(x => x.ember).length;
  if (r.bells === 3) {
    pizzas++; let sum = 0, n = 0;
    for (const v of E.shuffle(E.SLICES)) { if (!v) break; sum += v; n++; }
    pizza += sum * BET * (n === 6 ? 2 : 1);
  }
  while (embers >= E.GOAL) {
    embers -= E.GOAL; eruptions++;
    for (let k = 0; k < E.FREE; k++) free += E.score(E.roll(true), BET).total;
  }
}
const pc = x => (100 * x / (N * BET)).toFixed(2) + ' %';
console.log({ tours: N, retour: pc(base + free + pizza), base: pc(base), eruption: pc(free), pizza: pc(pizza),
  toursGagnants: (100 * hits / N).toFixed(1) + ' %', uneEruptionTousLes: Math.round(N / eruptions),
  unePizzaToutesLes: Math.round(N / pizzas), gainMax: max / BET + 'x' });

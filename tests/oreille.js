// node tests/oreille.js : phrases dites à voix haute et ce qu'on doit en comprendre.
const { ecoute } = require('../web/page/oreille.js');
const cas = [
  ['Je suis au bouton avec as roi dépareillé, 25 blindes, UTG relance à 2, je fais quoi ?', 'BTN AKo moi=25 | UTG relance 2bb'],
  ['bouton as roi 25 blindes utg ouvre à 2 blindes', 'BTN AKo moi=25 | UTG relance 2bb'],
  ['J\'ai une paire de valets en grosse blinde, le cutoff relance à 2,2 et le bouton fait tapis pour 14 blindes', 'BB JJ BTN=14 | CO relance 2.2bb, BTN tapis'],
  ['Je suis en BB avec dix neuf suité. Le bouton relance à deux et demi, je paie. Flop dame de cœur sept de cœur deux de trèfle. Je check, il mise la moitié du pot.', 'BB T9s | BTN relance 2.5bb, moi call | Qh7h2c | flop moi check, flop BTN mise 0.5pot'],
  ['au cutoff avec AhKh à 40bb, je relance 2.2, BB 3-bet à 9', 'CO AhKh moi=40 | moi relance 2.2bb, BB relance 9bb'],
  ['Je suis petite blinde avec as cinq suité, tout le monde passe, 12 blindes', 'SB A5s moi=12 |'],
  ['J\'ouvre au bouton avec valet dix de pique, la grosse blinde paye, flop as 7 2 rainbow, il check', 'BTN JsTs | moi relance, BB call | A72 arc-en-ciel | flop BB check'],
  ['Hijack 77 30 bb je relance le bouton 3bet à 6 blindes', 'HJ 77 moi=30 | moi relance, BTN relance 6bb'],
  ['je suis au bouton avec roi dame, UTG fait tapis 8 blindes, on est à la bulle', 'BTN KQo UTG=8 bulle | UTG tapis'],
  ['BB QJs vs BTN 20bb, flop J 8 4, check, il mise 33%', 'BB QJs tous=20 | | J84 | flop moi check, flop BTN mise 0.33pot'],
  ['Je suis au bouton 35 blindes avec paire de dix. Cutoff ouvre, je paie. Flop 9 6 3 tricolore, il cbet un tiers pot, je paie. Turn roi. Il mise les deux tiers du pot.', 'BTN TT moi=35 | CO relance, moi call | 963K arc-en-ciel | flop CO mise 0.33pot, flop moi call, turn CO mise 0.67pot'],
  ['Heads-up, je suis small blind avec 9 6 suité, 15 blindes effectives', 'SB 96s tous=15 j2 |'],
  ['Je me fais 3bet par la grosse blinde à 7 blindes, j\'avais ouvert au cutoff avec as dame, 28 blindes', 'CO AQo moi=28 | BB relance 7bb, moi relance'],
  ['UTG passe, HJ paie, je suis au bouton avec des dames', 'BTN QQ | UTG fold, HJ call'],
  ['Je suis BB avec A5s, le bouton min-raise, 18 blindes, il reste 40 joueurs', 'BB A5s moi=18 r40 | BTN relance 2bb'],
  ['En big blind avec K9 off, small blind limp', 'BB K9o | SB call'],
  ['bouton contre grosse blinde, as de pique roi de carreau, flop roi de pique 8 de cœur 3 de trèfle, il chèque', 'BTN AsKd | | Ks8h3c | flop BB check'],
  ['Je suis au bouton avec les as, 50 blindes, UTG ouvre à 2.2, le cutoff et la small paient', 'BTN AA moi=50 | UTG relance 2.2bb, CO call, SB call'],
  ['Table finale, 5 joueurs, je suis UTG avec A9s, j\'ai 11 blindes', 'UTG A9s moi=11 finale j5 |'],
  ['Je suis BB, 25 blindes, 8 7 de cœur. Bouton relance, je paye. Flop 9 de cœur 6 de cœur 2 de pique, je check, il check. Turn as de trèfle, je mise la moitié, il relance à 12 blindes', 'BB 8h7h moi=25 | BTN relance, moi call | 9h6h2sAc | flop moi check, flop BTN check, turn moi mise 0.5pot, turn BTN relance 12bb'],
  ['Je suis au CO avec A4s, sa prime est de 20 euros, le HJ fait all in pour 9 blindes', 'CO A4s HJ=9 | HJ tapis'],
  ['Je suis au bouton avec AK, flop Q72 deux cœurs, il mise 5 blindes', 'BTN AKo | | Qh7h2 bicolore | flop ? mise 5bb'],
  ['AK suited au bouton, cutoff open 2.3x, 45 bb', 'BTN AKs moi=45 | CO relance 2.3x'],
  ['Je suis small blind avec 7 5 de trèfle le bouton relance à 2 blindes et la river', 'SB 7c5c | BTN relance 2bb', true],
  ['Alors je suis à la petite blinde, j\'ai roi valet de trèfle, 22 bb, le cut-off relance à 2 blindes et je sur-relance à 7, il fait tapis', 'SB KcJc moi=22 | CO relance 2bb, moi relance 7bb, CO tapis'],
  ['j\'ai as dame suité au hijack 60 blindes profond, personne n\'a ouvert', 'HJ AQs moi=60 |'],
  ['au bouton vingt-cinq blindes avec deux huit, UTG limp', 'BTN 88 moi=25 | UTG call'],
  ['Je suis BB avec roi 8 de carreau, SB relance à 3, je call, flop 10 6 4 avec deux carreaux, SB mise 2 blindes', 'BB Kd8d | SB relance 3bb, moi call | Td6d4 bicolore | flop SB mise 2bb'],
  ['bouton AJo, 30bb, folds jusqu\'à moi', 'BTN AJo moi=30 |'],
  ['Je suis en big blind avec un as et un neuf dépareillés, 16 blindes, le bouton fait tapis, lui il a 13 blindes', 'BB A9o moi=16 BTN=13 | BTN tapis'],
  ['BTN vs BB, 30bb, J\'ai TT, je relance 2.1, il call, flop K 7 2 rainbow, il check, je cbet 30%, il check raise à 5 blindes', 'BTN TT tous=30 | moi relance 2.1bb, BB call | K72 arc-en-ciel | flop BB check, flop moi mise 0.3pot, flop BB relance 5bb'],
  ["J'ai 23 blindes, je suis au cut-off, j'ai As 7 off, personne n'a rien fait, qu'est-ce que je fais?", 'CO A7o moi=23 |'],
  ["J'ai 34,3 blindes, la moyenne est à 29,9 blindes, je suis en grosse blinde, j'ai 6-3 off. Le bouton fait tapis pour 1,3 blindes", 'BB 63o moi=34.3 BTN=1.3 | BTN tapis'],
  // Mots abîmés par la dictée du téléphone
  ['Je suis au cote of avec ça roi suitede 25 bébés le bouton tribut à 6 blindes', 'CO AKs moi=25 | moi relance, BTN relance 6bb'],
  ['Je suis à la big blaine avec valet dis de cœur, 30 blinder, UTJ open à 2, je colle. Flotte as de cœur sept de cœur 2 de pique, je chaque, il si bête un tiers du pot', 'BB JhTh moi=30 | UTG relance 2bb, moi call | Ah7h2s | flop moi check, flop UTG mise 0.33pot'],
  ['aï Jacques avec pocket 8, 18 blindes, je raise à 2, le mouton chauve 15 blindes', 'HJ 88 moi=18 BTN=15 | moi relance 2bb, BTN tapis'],
  ['Je suis smol blinde avec as 5 of suite, 12 blindes, tout le monde folle', 'SB A5o moi=12 |'],
  ['couteau off avec dame valet suited 40 b b, je relance à 2, la grosse blinder col, flop dame 8 3 rainbow, il jacques, je mise la moitié du pot, il check rez à 12 blindes', 'CO QJs moi=40 | moi relance 2bb, BB call | Q83 arc-en-ciel | flop BB check, flop moi mise 0.5pot, flop BB relance 12bb'],
  ['Je suis au kate off avec assis assorti, 20 blindes, eu té gé fait oh line', 'CO A6s moi=20 | UTG tapis'],
  ['Under ze gonne avec perd de neuf, 22 blindes, j’open à 2, le cat off quatre bettes à 9', 'UTG 99 moi=22 | moi relance 2bb, CO relance 9bb'],
  ['pardon euh machin truc bidule', ' |', true],
];
const c = (x) => `${x.rue === 'preflop' ? '' : x.rue + ' '}${x.qui} ${x.coup}${x.montant ? ' ' + x.montant + x.unite : ''}`;
let rate = 0;
for (const [t, attendu, doute] of cas) {
  const { q, doute: d, restes, manque } = ecoute(t);
  const tete = [q.heros, q.cartes, ...Object.entries(q.tapis).map(([k, v]) => `${k}=${v}`), q.moment, q.joueurs && 'j' + q.joueurs, q.restants && 'r' + q.restants].filter(Boolean).join(' ') || ' ';
  const pre = q.coups.filter((x) => x.rue === 'preflop').map(c).join(', '), post = q.coups.filter((x) => x.rue !== 'preflop').map(c).join(', ');
  const lu = [tete + ' |' + (pre ? ' ' + pre : ''), q.plateau.length && ' ' + [q.plateau.join(''), q.texture].filter(Boolean).join(' '), post && ' ' + post].filter(Boolean).join(' |').trimEnd();
  const ok = lu.trim() === attendu.trim() && d === !!doute;
  if (!ok) { rate++; console.log('✗', t, '\n   lu      ', lu, d ? '(doute)' : '', restes.join(','), manque.join(','), '\n   attendu ', attendu); }
}
console.log(`${cas.length - rate}/${cas.length} phrases comprises`);
process.exit(rate ? 1 : 0);

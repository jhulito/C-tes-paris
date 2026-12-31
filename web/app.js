'use strict';
// ---------- outils ----------
const $ = (s) => document.querySelector(s);
/** Crée un élément. Les textes passent par des nœuds texte : jamais d'HTML venant des fichiers. */
function h(tag, props, ...enfants) {
  const [nom, ...cls] = tag.split('.');
  const e = document.createElement(nom || 'div');
  if (cls.length) e.className = cls.join(' ');
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'style') e.style.cssText = v;
    else if (k === 'href' && v.startsWith('#/')) e.href = code(v);
    else if (k in e && k !== 'list') e[k] = v;
    else e.setAttribute(k, v);
  }
  for (const c of enfants.flat(Infinity)) if (c != null && c !== false) e.append(c.nodeType ? c : String(c));
  return e;
}
const fmt = (x, d = 1) => (x == null || !isFinite(x)) ? '–' : (Number(x) + 0).toLocaleString('fr-FR', { maximumFractionDigits: d });
const signe = (x, d = 1) => (x > 0.004 ? '+' : '') + fmt(x, d);
const pct = (x) => Math.round(x * 100) + ' %';
const jour = (s) => new Date(s * 1000).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' });
const heure = (s) => new Date(s * 1000).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
const VERDICTS = { parfait: 'Parfait', correct: 'Correct', imprecision: 'Imprécision', erreur: 'Erreur', grosse_erreur: 'Grosse erreur', indicatif: 'Indicatif' };
const etiq = (v) => v && h('span.etiq.' + v, {}, VERDICTS[v]);
const RANGS = 'AKQJT98765432';
const nomClasse = (k) => { const l = Math.floor(k / 13), c = k % 13; return l === c ? RANGS[l] + RANGS[l] : l < c ? RANGS[l] + RANGS[c] + 's' : RANGS[c] + RANGS[l] + 'o'; };
const combos = (k) => { const l = Math.floor(k / 13), c = k % 13; return l === c ? 6 : l < c ? 4 : 12; };
const lire = (s, k) => (s.charCodeAt(k) - 97) / 20;
function carte(c) {
  if (typeof c === 'number') c = '23456789TJQKA'[c >> 2] + 'cdhs'[c & 3];
  return h('span.c' + ('dh'.includes(c[1]) ? '.r' : ''), {}, c[0] === 'T' ? '10' : c[0], { c: '♣', d: '♦', h: '♥', s: '♠' }[c[1]]);
}
const cartes = (v, grand) => h('span.cartes' + (grand ? '.grand' : ''), {}, (v || []).map(carte));
function dire(t) { $('#statut').textContent = t; clearTimeout(dire.t); dire.t = setTimeout(() => { $('#statut').textContent = ''; }, 3500); }

let cle = null;
try { cle = localStorage.getItem('cle'); } catch { /* stockage indisponible */ }
function prendCle(t) {
  const m = /cle=([0-9a-f]{24,})/.exec(t);
  if (!m) return false;
  cle = m[1];
  try { localStorage.setItem('cle', cle); } catch { /* idem */ }
  return true;
}
async function api(chemin, corps) {
  if (window.moteur) return window.moteur.api(chemin, corps); // version téléphone : tout se calcule dans la page
  let r;
  try {
    r = await fetch('/api/' + chemin, { method: corps ? 'POST' : 'GET', headers: { 'X-Cle': cle || '' }, body: corps ? JSON.stringify(corps) : undefined });
  } catch { throw new Error('Le PC ne répond pas. Labo Poker est-il lancé, Winamax fermé, et le téléphone sur le même réseau ?'); }
  if (r.status === 401) { const e = new Error('cle'); e.cle = true; throw e; }
  const j = await r.json();
  if (!r.ok) throw new Error(j.erreur || 'Erreur');
  return j;
}

// ---------- navigation ----------
const ONGLETS = [['tournois', 'Tournois'], ['bilan', 'Bilan'], ['ranges', 'Ranges'], ['labo', 'Labo'], ['reglages', 'Réglages']];
const PAGES = {};
// Une adresse interne ressemble à « #/ranges/25/rfi/BTN ». Dans la version téléphone, l'hébergeur
// n'accepte que lettres, chiffres et tirets : on traduit à l'aller et au retour.
const code = (a) => window.moteur ? '#' + a.replace(/^#\/?/, '').replace(/vs_/g, 'vsx').replace(/\//g, '--') : a;
const lieu = () => window.moteur ? location.hash.replace(/^#/, '').replace(/--/g, '/').replace(/vsx/g, 'vs_') : location.hash.replace(/^#\/?/, '');
const va = (a) => { location.hash = code(a); };
let minuteur, jeton = 0;
async function route() {
  if (!window.moteur && prendCle(location.hash)) { history.replaceState(null, '', '#/tournois'); }
  const [nom, ...reste] = lieu().split('/');
  const page = PAGES[nom] ? nom : 'tournois';
  const actif = { tournoi: 'tournois', main: 'tournois' }[page] || page;
  $('#onglets').replaceChildren(...ONGLETS.map(([k, t]) => h('a', { href: '#/' + k, 'aria-current': k === actif ? 'page' : null }, t)));
  clearTimeout(minuteur);
  const moi = ++jeton;
  await affiche(page, decodeURIComponent(reste.join('/')), moi);
  if (moi === jeton) scrollTo(0, 0);
}
async function affiche(page, arg, moi) {
  try {
    const e = await PAGES[page](arg, moi);
    if (moi === jeton && e) $('#page').replaceChildren(...[e].flat(Infinity).filter(Boolean));
  } catch (x) {
    if (moi !== jeton) return;
    if (x.cle) return $('#page').replaceChildren(demandeCle());
    $('#page').replaceChildren(h('h1', {}, 'Impossible d’afficher cette page'), h('p', {}, x.message), h('button', { onclick: route }, 'Réessayer'));
  }
}
function demandeCle() {
  const i = h('input', { placeholder: 'http://…/#cle=…', autocapitalize: 'off', autocomplete: 'off' });
  return h('div', {}, h('h1', {}, 'Relier cet appareil'), h('p', {}, 'Sur ton PC, ouvre Labo Poker, onglet Réglages, et scanne le QR code. Tu peux aussi coller ici le lien affiché.'),
    h('label', {}, 'Lien ou clé', i), h('p', {}, h('button.fort', { onclick: () => { if (prendCle(i.value) || prendCle('cle=' + i.value.trim())) route(); else dire('Ce lien ne contient pas de clé'); } }, 'Relier')));
}
/** Rafraîchit la page tant qu'un calcul est attendu. */
const bientot = (moi, page, arg, ms = 4000) => { clearTimeout(minuteur); minuteur = setTimeout(() => { if (moi === jeton) affiche(page, arg, moi); }, ms); };

// ---------- tournois ----------
let tournoisVus = 60;
PAGES.tournois = async (_, moi) => {
  const [t, etat] = await Promise.all([api('tournois'), api('etat')]);
  if (etat.en_cours || !window.moteur && t.some((x) => x.analysees < x.mains)) bientot(moi, 'tournois', '', 6000);
  if (!t.length) {
    return [h('h1', {}, 'Aucun tournoi trouvé'),
      h('p', {}, etat.dossiers.length ? 'Les dossiers suivants ne contiennent pas encore d’historique de tournoi :' : 'Le dossier d’historique de Winamax n’a pas été trouvé sur ce PC. Indique-le dans les réglages.'),
      etat.dossiers.map((d) => h('p', {}, h('code', {}, d.chemin))), h('p', {}, h('a', { href: '#/reglages' }, 'Ouvrir les réglages'))];
  }
  return [h('h1', {}, 'Tes tournois'),
    h('p.doux', {}, `${fmt(etat.analysees, 0)} mains analysées sur ${fmt(etat.mains, 0)}`, etat.en_cours ? '. Calcul en cours.' : '.'),
    h('div.liste', {}, t.slice(0, tournoisVus).map((x) => h('a.ligne', { href: '#/tournoi/' + encodeURIComponent(x.id) },
      h('h3', {}, x.nom),
      h('div.droite.num', {}, x.analysees ? [h('b', {}, fmt(x.perte)), ' bb perdues'] : h('span.doux', {}, !x.sixmax ? 'pas en 6-max' : x.termine ? 'à analyser' : 'pas terminé')),
      h('div.doux.petit', {}, jour(x.date), x.buyin ? ` · ${fmt(x.buyin, 2)} €` : '', x.entrees > 1 ? ` · ${x.entrees} entrées` : '', x.place ? ` · ${x.place}e sur ${fmt(x.inscrits, 0)}` : '', (x.gain || x.primes) ? ` · ${fmt(x.gain + x.primes, 2)} € gagnés` : ''),
      h('div.droite.doux.petit.num', {}, x.analysees + x.echecs < x.mains ? `${x.analysees}/${x.mains} mains` : `${x.mains} mains, ${x.erreurs} erreur${x.erreurs > 1 ? 's' : ''}`)))),
    t.length > tournoisVus && h('p', {}, h('button', { onclick: () => { tournoisVus += 200; route(); } }, `Voir les ${fmt(t.length - tournoisVus, 0)} tournois plus anciens`))];
};

let filtre = 'erreurs';
PAGES.tournoi = async (id, moi) => {
  const t = await api('tournoi/' + encodeURIComponent(id));
  const faites = t.mains.filter((m) => m.perte != null).length, restantes = t.mains.filter((m) => m.perte == null && !m.echec).length;
  if (restantes && t.termine && !t.edition) bientot(moi, 'tournoi', id, 8000);
  const k = t.cadre;
  const grave = (m) => m.verdict === 'erreur' || m.verdict === 'grosse_erreur';
  const montre = filtre === 'erreurs' ? t.mains.filter((m) => grave(m) || m.verdict === 'imprecision').sort((a, b) => b.perte - a.perte)
    : filtre === 'jouees' ? t.mains.filter((m) => Math.abs(m.resultat) > 1.3) : t.mains;
  const seg = [['erreurs', 'Erreurs'], ['jouees', 'Gros coups'], ['toutes', 'Toutes']];
  return [h('h1', {}, t.nom),
    h('p.doux', {}, `${jour(t.mains[0].date)} · ${fmt(k.inscrits, 0)} inscrits`, t.resume?.place ? ` · terminé ${t.resume.place}e` : ''),
    !t.termine && h('div.alerte', {}, 'Tournoi en cours. L’analyse ne s’ouvre qu’une fois le tournoi terminé.'),
    t.termine && restantes > 0 && h('p', {}, `${faites} mains analysées, ${restantes} en attente. `, !faites && h('button.fort', { onclick: async () => { await api('analyser', { tournoi: id }); dire('Analyse lancée'); route(); } }, 'Analyser ce tournoi')),
    h('details', { ontoggle: (e) => { if (e.target.open) clearTimeout(minuteur); } }, h('summary', {}, 'Dotation et joueurs restants'), corrections(t)),
    h('div.seg', {}, seg.map(([v, n]) => h('button', { 'aria-pressed': String(filtre === v), onclick: () => { filtre = v; route(); } }, n))),
    montre.length ? h('div.liste', {}, montre.map(ligneMain)) : h('p.doux', {}, faites ? 'Rien à signaler dans cette vue.' : 'Pas encore de résultat.')];
};
const ligneMain = (m) => h('a.ligne.main', { href: '#/main/' + encodeURIComponent(m.id) },
  h('b', {}, m.position), cartes(m.cartes),
  h('div.petit.doux', {}, `${fmt(m.tapis, 0)} bb · ${heure(m.date)}`, h('br'), `${signe(m.resultat)} bb`),
  h('div.droite', {}, m.verdict ? etiq(m.verdict) : h('span.petit.doux', {}, m.echec ? 'non analysée' : 'en attente'), m.perte > 0.05 && h('div.petit.num', {}, `−${fmt(m.perte, 2)} bb`)));

function corrections(t) {
  const k = t.cadre, c = t.corrections;
  const ins = h('input', { type: 'number', min: 2, value: k.inscrits || '' });
  const gains = h('textarea', { rows: 5, placeholder: '1: 850\n2: 610\n3-5: 320\n…' });
  if (c.gains) gains.value = c.gains.map((g, i) => `${i + 1}: ${g}`).join('\n');
  const envoi = async () => {
    const g = lireGains(gains.value);
    if (g === null) return dire('Format attendu : « 1: 850 » ou « 3-5: 320 », une ligne par place');
    await api('corrections', { tournoi: t.id, corrections: { gains: g.length ? g : null, restants: c.restants, inscrits: Number(ins.value) || null } });
    dire('Enregistré, les mains sont recalculées'); route();
  };
  return h('div', {},
    h('p', {}, k.ko ? `Prime de départ : ${fmt(k.prime_depart, 2)} €${k.primes_lues ? ' (lue dans les fichiers)' : ' (supposée)'}. Moitié encaissée, moitié ajoutée à ta propre prime. ` : '', `Part du buy-in pour les places payées : ${fmt(k.part_prix, 2)} €.`),
    h('p', {}, k.gains_estimes ? k.satellite ? `Satellite : tous les gagnants reçoivent le même lot. Nombre estimé : ${k.gains.length} lot${k.gains.length > 1 ? 's' : ''} de ${fmt(k.gains[0], 0)} €. Recopie les vrais si tu les connais.` : `Winamax n’écrit pas la grille des gains dans ses fichiers. Elle est estimée : ${k.gains.length} places payées, ${fmt(k.gains[0], 0)} € au vainqueur. Recopie la vraie pour un ICM plus juste.` : `Grille saisie par toi : ${k.gains.length} places payées.`),
    h('div.champs', {}, h('label', {}, 'Inscrits', ins)), h('label', {}, 'Gains par place (hors primes)', gains), h('p', {}, h('button', { onclick: envoi }, 'Enregistrer et recalculer')));
}
function lireGains(t) {
  const v = [];
  for (const l of t.split('\n').map((x) => x.trim()).filter(Boolean)) {
    const m = /^(\d+)(?:\s*-\s*(\d+))?\s*[:=\s]\s*([\d\s]+(?:[.,]\d+)?)\s*€?$/.exec(l);
    if (!m) return null;
    const a = +m[1], b = +(m[2] || m[1]), g = parseFloat(m[3].replace(/\s/g, '').replace(',', '.'));
    if (a < 1 || b < a || b > 100000) return null;
    for (let i = a; i <= b; i++) v[i - 1] = g;
  }
  for (let i = 0; i < v.length; i++) if (v[i] == null) return null;
  return v;
}

// ---------- main ----------
/** Les actions d'une main, rue par rue. */
function deroule(m, pos) {
  const bb = m.bb;
  const nomRue = { preflop: 'Préflop', flop: 'Flop', turn: 'Turn', river: 'River' };
  const nb = { flop: [0, 3], turn: [3, 4], river: [4, 5] };
  const verbe = (g) => ({ fold: 'fold', check: 'check', call: `call ${fmt(g.total / bb)}`, mise: `mise ${fmt(g.total / bb)}`, relance: `relance à ${fmt(g.total / bb)}` })[g.coup] + (g.tapis ? ' (tapis)' : '');
  return Object.keys(nomRue).map((r) => {
    const g = m.gestes.filter((x) => x.rue === r);
    return (g.length > 0 || nb[r] && m.plateau.length >= nb[r][1]) && h('div', {}, h('b', {}, nomRue[r]), nb[r] && [cartes(m.plateau.slice(...nb[r])), ' '], g.map((x, n) => [n > 0 && ', ', h('span' + (x.joueur === m.heros ? '.moi' : ''), {}, `${pos[x.joueur]} ${verbe(x)}`)]));
  });
}
PAGES.main = async (id, moi) => {
  const d = await api('main/' + encodeURIComponent(id)), m = d.main, a = d.analyse, bb = m.bb;
  if (d.termine && !d.echec && (!a || !a.passe || d.en_cours)) bientot(moi, 'main', id, 3000);
  const pos = d.positions, i = a?.infos;
  const lien = (x, t) => x ? h('a', { href: '#/main/' + encodeURIComponent(x) }, t) : h('span');
  return [
    h('div.nav2', {}, lien(d.precedente, '← Main précédente'), h('a', { href: '#/tournoi/' + encodeURIComponent(d.tournoi.id) }, 'Toutes les mains'), lien(d.suivante, 'Main suivante →')),
    h('div.entete', {}, h('h1', {}, `${pos[m.heros]}, ${fmt(m.joueurs[m.heros].tapis / bb, 0)} bb `, cartes(m.joueurs[m.heros].cartes, true)), a && a.decisions.length > 0 && a.perte > 0.02 && h('div.droite.num', {}, h('b', {}, `−${fmt(a.perte, 2)} bb`), h('div.petit.doux', {}, 'contre la théorie'))),
    m.plateau.length > 0 && h('p', {}, cartes(m.plateau, true)),
    i && contexte(i, d, m),
    h('div.sieges', {}, m.joueurs.map((j, k) => h('div.siege' + (k === m.heros ? '.heros' : ''), { title: j.nom }, h('b', {}, pos[k]), ` ${fmt(j.tapis / bb, 0)} bb`,
      j.prime != null && h('div.doux', {}, `prime ${fmt(j.prime, 2)} €`, i?.primes_bb[k] > 0.05 ? ` ≈ ${fmt(i.primes_bb[k])} bb` : ''), j.cartes && k !== m.heros && h('div', {}, cartes(j.cartes))))),
    h('div.histo', {}, deroule(m, pos), h('div', {}, h('b', {}, 'Résultat'), ` ${signe(d.resultat)} bb`)),
    !d.termine && h('div.alerte', {}, 'Tournoi en cours : analyse bloquée jusqu’à la fin.'),
    a?.alertes.map((x) => h('div.alerte', {}, x)),
    d.echec && h('div.alerte', {}, 'Main non analysée : ' + d.echec),
    d.termine && !a && !d.echec && h('p', {}, d.en_cours ? 'Calcul en cours, quelques secondes à une minute…' : ['Pas encore analysée. ', h('button.fort', { onclick: () => relance(id) }, 'Analyser maintenant')]),
    a && (a.decisions.length ? a.decisions.map((x) => decision(x)) : h('p.doux', {}, 'Tu n’as eu aucune décision à prendre dans cette main.')),
    a && a.decisions.length > 0 && (d.en_cours ? h('p.doux', {}, a.passe ? 'Calcul approfondi en cours…' : 'Réponse rapide. Calcul complet en cours…') : !a.passe ? h('p.doux', {}, 'Réponse rapide, en attente du calcul complet.') : a.passe < 2 && a.decisions.some((x) => x.rue !== 'preflop') && h('p', {}, h('button', { onclick: () => relance(id) }, 'Recalculer en plus précis'), h('span.petit.doux', {}, ' plus de tailles de mise, quelques minutes')))];
};
async function relance(id) { await api('analyser', { main: id }); dire('Main placée en tête de file'); setTimeout(route, 600); }

function contexte(i, d, m) {
  const c = i.chrono, min = (s) => `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, '0')}`;
  const nb = h('input', { type: 'number', min: 2, inputMode: 'numeric', value: i.restants || '', 'aria-label': 'Joueurs restants' });
  const envoi = async () => {
    const n = Number(nb.value);
    if (!(n >= 2)) return dire('Indique un nombre de joueurs');
    try {
      const t = await api('tournoi/' + encodeURIComponent(d.tournoi.id));
      await api('corrections', { tournoi: t.id, corrections: { ...t.corrections, restants: { ...t.corrections.restants, [m.id]: Math.round(n) } } });
      dire('Enregistré, le tournoi est recalculé'); route();
    } catch (e) { dire(e.message); }
  };
  const saisie = h('div.saisie', { hidden: true }, h('label', {}, 'Joueurs restants à ce moment', nb), h('button', { onclick: envoi }, 'Enregistrer'));
  const bouge = () => { clearTimeout(minuteur); saisie.hidden = !saisie.hidden; if (!saisie.hidden) nb.focus(); };
  return h('div', {}, h('p.doux.petit', {},
    i.icm ? [`Environ ${fmt(i.restants, 0)} joueurs restants, ${fmt(i.payes, 0)} payés, tapis moyen ${fmt(i.tapis_moyen, 0)} bb. `, h('button.lien', { onclick: bouge }, 'Corriger'), '. ',
      i.pression < 0.97 && `Pression ICM : doubler ton tapis rapporte ${pct(i.pression)} de ce que le perdre te coûte. `] : 'Sans ICM. ',
    `Niveau ${fmt(m.sb, 0)}/${fmt(m.bb, 0)} ante ${fmt(m.ante, 0)}`,
    c.duree > 0 && `, encore ${min(c.reste)}. Au niveau suivant tu aurais ${fmt(m.joueurs[m.heros].tapis / c.bb_suivante, 0)} bb.`), saisie);
}

/** Couleur d'une action : la famille donne la teinte, l'ordre des tailles donne l'intensité. */
function couleurs(genres) {
  let n = 0;
  const mises = genres.filter((g) => g === 'mise' || g === 'relance').length;
  return genres.map((g) => g === 'fold' ? 'var(--fold)' : g === 'check' || g === 'call' ? 'var(--passif)' : g === 'tapis' ? 'var(--tapis)' : `var(--mise${mises === 1 ? 2 : Math.min(3, ++n)})`);
}
function barres(noms, genres, freqs, evs, jouee) {
  const col = couleurs(genres);
  return h('div.choix', {}, noms.map((n, k) => h('div.opt' + (k === jouee ? '.jouee' : ''), {}, h('span', {}, n),
    h('div.barre', {}, h('i', { style: `width:${freqs[k] * 100}%;background:${col[k]}` })), h('span.num.droite', {}, pct(freqs[k])), h('span.num.droite.doux', {}, evs ? `${signe(evs[k], 2)} bb` : ''))));
}
function decision(x) {
  const g = x.choix.map((c) => c.genre), noms = x.choix.map((c) => c.nom), ind = x.verdict === 'indicatif';
  const mainK = x.grille && indexMain(x.main);
  return h('section.bloc', {},
    h('div.entete', {}, h('h2', { style: 'margin:0' }, x.titre), h('div.droite', {}, etiq(x.verdict), x.perte > 0.02 && h('div.petit.num', {}, `−${fmt(x.perte, 2)} bb`))),
    ind ? h('p', {}, 'Tu as choisi : ', h('b', {}, noms[x.jouee])) : barres(noms, g, x.choix.map((c) => c.freq), x.choix.map((c) => c.ev), x.jouee),
    h('ul.expl', {}, x.textes.map((t) => h('li', {}, t))),
    x.reference && h('p.petit', {}, h('a', { href: '#/ranges/' + x.reference.cle }, `Chart de base à ${x.reference.profondeur} bb`), ` : ${x.reference.actions.map((n, k) => [n, x.reference.freqs[k]]).filter(([, f]) => f > 0.02).map(([n, f]) => `${n.toLowerCase()} ${pct(f)}`).join(', ')}.`,
      x.en_jetons && ` Avec les vrais tapis mais sans primes ni ICM : ${noms.map((n, k) => [n, x.en_jetons[k]]).filter(([, f]) => f > 0.02).map(([n, f]) => `${n.toLowerCase()} ${pct(f)}`).join(', ')}.`),
    x.grille && h('details', {}, h('summary', {}, 'Toute ta range dans ce spot'), grille(noms, g, x.grille.actions, x.grille.presence, mainK), h('p.petit.doux', {}, 'Total : ' + x.choix.map((c) => `${c.nom.toLowerCase()} ${pct(c.freq_range)}`).join(', '))),
    x.adverse && h('details', {}, h('summary', {}, `Range supposée de ${x.nom_adverse}`), grille(['Présente'], ['call'], [x.adverse], null, null)),
    x.precision != null && h('p.petit.doux', {}, `Précision du calcul : ${fmt(x.precision, 2)} % du pot.`));
}
function indexMain(s) {
  if (s.length === 4 && 'cdhs'.includes(s[1])) { const a = RANGS.indexOf(s[0]), b = RANGS.indexOf(s[2]), l = Math.min(a, b), c = Math.max(a, b); return s[1] === s[3] ? l * 13 + c : c * 13 + l; }
  const a = RANGS.indexOf(s[0]), b = RANGS.indexOf(s[1]); return s[2] === 's' ? a * 13 + b : b * 13 + a;
}
/** Grille 13x13. Hauteur remplie = présence de la main dans la range, largeur = fréquence de l'action. */
function grille(noms, genres, actions, presence, mainK, detail) {
  const col = couleurs(genres), info = h('p.petit.num', { style: 'min-height:1.5em' });
  const max = presence ? Math.max(...Array.from({ length: 169 }, (_, k) => lire(presence, k)), 0.05) : 1;
  const cases = Array.from({ length: 169 }, (_, k) => {
    const p = presence ? lire(presence, k) / max : 1;
    let x = 0;
    const stops = actions.map((a, i) => { const d = x; x += lire(a, k) * 100; return `${col[i]} ${d}% ${x}%`; });
    const texte = `${nomClasse(k)} : ` + noms.map((n, i) => `${n.toLowerCase()} ${pct(lire(actions[i], k))}`).join(', ') + (detail ? detail(k) : '');
    const choisir = () => { cases.forEach((c) => c.classList.remove('sel')); cases[k].classList.add('sel'); info.textContent = texte; };
    return h('button.case', { type: 'button', 'aria-label': texte, title: texte, onclick: choisir },
      p > 0.02 && h('i', { style: `top:${(1 - p) * 100}%;background:linear-gradient(90deg,${stops.join(',')}${x < 99 ? `,transparent ${x}%` : ''})` }), h('span', {}, nomClasse(k)));
  });
  if (mainK != null) { cases[mainK].classList.add('sel'); info.textContent = cases[mainK].title; }
  return h('div', {}, h('div.grille', {}, cases), noms.length > 1 && h('div.legende', {}, noms.map((n, i) => h('span', {}, h('i', { style: `background:${col[i]}` }), n))), info);
}

// ---------- ranges ----------
let charts = null;
PAGES.ranges = async (arg) => {
  charts ||= await api('ranges');
  const POS = ['UTG', 'HJ', 'CO', 'BTN', 'SB', 'BB'], profs = [...new Set(Object.keys(charts).map((k) => +k.split('/')[0]))].sort((a, b) => a - b);
  let [prof, type, moi, lui] = (arg || '30/rfi/BTN').split('/');
  prof = +prof;
  const dispo = (t, m, l) => charts[[prof, t, m, l].filter(Boolean).join('/')];
  const aller = (t, m, l) => { va('#/ranges/' + [prof, t, m, l].filter(Boolean).join('/')); };
  const valide = (t, m, l) => { // garde la position si elle existe dans ce type de spot
    if (t === 'rfi') return aller(t, dispo(t, m) ? m : 'BTN');
    const lui2 = POS.find((x) => x === l && dispo(t, m, x)) || POS.find((x) => dispo(t, m, x));
    if (lui2) aller(t, m, lui2); else aller(t, ...(t === 'vs_open' ? ['BB', 'BTN'] : ['BTN', 'BB']));
  };
  const seg = (opts, val, f) => h('div.seg', {}, opts.map(([v, n]) => h('button', { 'aria-pressed': String(v === val), onclick: () => f(v) }, n)));
  const c = dispo(type, moi, lui);
  const moiListe = POS.filter((p) => type === 'rfi' ? dispo('rfi', p) : POS.some((q) => dispo(type, p, q)));
  const total = (g) => { let s = 0; for (let k = 0; k < 169; k++) s += lire(g, k) * combos(k); return s / 1326; };
  return [h('h1', {}, 'Ranges préflop 6-max'), h('p.doux', {}, 'Le cadre de base : tapis égaux, ante de 12,5 % par joueur, sans prime ni ICM. Dans l’analyse de tes mains, la solution est recalculée avec les vrais tapis, primes et places payées.'),
    seg(profs.map((p) => [p, p + ' bb']), prof, (p) => { va('#/ranges/' + [p, type, moi, lui].filter(Boolean).join('/')); }),
    seg([['rfi', 'Ouvrir'], ['vs_open', 'Face à une ouverture'], ['vs_3bet', 'Face à un 3-bet']], type, (t) => valide(t, moi, lui)),
    h('p.petit.doux', {}, 'Ta position'), seg(moiListe.map((p) => [p, p]), moi, (p) => valide(type, p, lui)),
    type !== 'rfi' && [h('p.petit.doux', {}, type === 'vs_open' ? 'Celui qui ouvre' : 'Celui qui 3-bet'), seg(POS.filter((q) => dispo(type, moi, q)).map((p) => [p, p]), lui, (p) => valide(type, moi, p))],
    c?.tapis && h('p.petit', {}, 'À cette profondeur, la théorie fait tapis directement : la range ci-dessous répond à un tapis.'),
    c ? [grille(c.actions, c.genres, c.grille, null, null), h('p.num', {}, c.actions.map((n, i) => `${n} ${pct(total(c.grille[i]) / c.grille.reduce((s, g) => s + total(g), 0))}`).join(' · '))] : h('p', {}, 'Pas de chart pour ce spot.')];
};

// ---------- labo ----------
const labo = { tapis: [30, 30, 30, 30, 30, 30], primes: [10, 10, 10, 10, 10, 10], moi: 3, sc: 'ouvre', lui: 2, taille: 2.1, icm: true, inscrits: 2000, restants: 400, prix: 4, prime0: 5, euro: 1 };
PAGES.labo = async () => {
  const POS = ['UTG', 'HJ', 'CO', 'BTN', 'SB', 'BB'], res = h('div');
  const num = (o, k, props = {}) => h('input', { type: 'number', inputMode: 'decimal', step: 'any', value: o[k], ...props, oninput: (e) => { o[k] = parseFloat(e.target.value.replace(',', '.')); } });
  const choix = (k, opts) => h('select', { onchange: (e) => { labo[k] = isNaN(+e.target.value) ? e.target.value : +e.target.value; route(); } }, opts.map(([v, n]) => h('option', { value: v, selected: v === labo[k] }, n)));
  if (labo.sc !== 'ouvre') { if (labo.sc === '3bet' ? labo.lui <= labo.moi : labo.lui >= labo.moi) labo.lui = labo.sc === '3bet' ? 5 : 0; }
  if (labo.sc === 'ouvre' && labo.moi === 5) labo.moi = 4;
  if (labo.sc !== 'ouvre' && labo.sc !== '3bet' && labo.moi === 0) labo.moi = 5;
  if (labo.sc === '3bet' && labo.moi === 5) labo.moi = 3;
  const advs = POS.map((p, i) => [i, p]).filter(([i]) => labo.sc === '3bet' ? i > labo.moi : i < labo.moi);
  const calcul = async () => {
    const l = [], n = 6, f = 'fold';
    const tapisDe = (p) => ({ all_in: labo.tapis[p] - 0.125 });
    if (labo.sc === 'ouvre') for (let p = 0; p < labo.moi; p++) l.push(f);
    else if (labo.sc === '3bet') {
      for (let p = 0; p < labo.moi; p++) l.push(f);
      l.push({ raise: 2.1 });
      for (let p = labo.moi + 1; p < labo.lui; p++) l.push(f);
      l.push(labo.taille >= 0.8 * labo.tapis[labo.lui] ? tapisDe(labo.lui) : { raise: labo.taille });
      for (let p = labo.lui + 1; p < n; p++) l.push(f);
    } else for (let p = 0; p < labo.moi; p++) l.push(p === labo.lui ? (labo.sc === 'tapis' ? tapisDe(p) : { raise: labo.taille }) : f);
    res.replaceChildren(h('p.doux', {}, 'Calcul…'));
    try {
      const moy = labo.tapis.reduce((a, b) => a + b, 0) / 6;
      const r = await api('labo', { tapis: labo.tapis, primes: labo.primes, ante: 0.125, ligne: l, euro_par_bb: labo.euro, icm: labo.icm ? { inscrits: labo.inscrits, restants: labo.restants, part_prix: labo.prix, prime_depart: labo.prime0, tapis_moyen: moy, structure: {} } : null });
      const nom = (a) => typeof a === 'string' ? { fold: 'Fold', check: 'Check' }[a] : a.call ? (a.call <= 1 ? 'Limp' : 'Call') : a.raise ? `Relance ${fmt(a.raise)} bb` : `Tapis ${fmt(a.all_in)} bb`;
      const genre = (a) => typeof a === 'string' ? a : a.call ? 'call' : a.raise ? 'relance' : 'tapis';
      const noms = r.actions.map(nom), g = r.actions.map(genre);
      res.replaceChildren(h('h2', {}, `Solution pour ${r.position}`), barres(noms, g, r.total, null, -1), grille(noms, g, r.grille, r.presence, null, (k) => '. EV : ' + noms.map((x, i) => `${x.toLowerCase()} ${signe(r.ev[i][k], 2)} bb`).join(', ')));
    } catch (e) { res.replaceChildren(h('div.alerte', {}, e.message)); }
  };
  return [h('h1', {}, 'Labo préflop'), h('p.doux', {}, 'Invente une situation, le solver la résout en quelques secondes. Change une prime ou un tapis pour voir ce que ça déplace.'),
    h('div.champs', {}, h('label', {}, 'Situation', choix('sc', [['ouvre', 'Personne n’a ouvert'], ['open', 'Face à une relance'], ['tapis', 'Face à un tapis'], ['3bet', 'Tu ouvres, on te 3-bet']])),
      h('label', {}, 'Ta position', choix('moi', POS.map((p, i) => [i, p]).filter(([i]) => labo.sc === 'ouvre' || labo.sc === '3bet' ? i < 5 : i > 0))),
      labo.sc !== 'ouvre' && h('label', {}, 'Adversaire', choix('lui', advs)), (labo.sc === 'open' || labo.sc === '3bet') && h('label', {}, 'Il relance à (bb)', num(labo, 'taille', { min: 2 }))),
    h('div.joueurs', {}, h('span'), h('span.petit.doux', {}, 'Tapis (bb)'), h('span.petit.doux', {}, 'Prime (€)'), POS.map((p, i) => [h('b', {}, p), num(labo.tapis, i, { 'aria-label': 'Tapis ' + p }), num(labo.primes, i, { 'aria-label': 'Prime ' + p })])),
    h('div.champs', {}, h('label', {}, 'Calcul', h('select', { onchange: (e) => { labo.icm = e.target.value === '1'; route(); } }, h('option', { value: '1', selected: labo.icm }, 'ICM + primes'), h('option', { value: '0', selected: !labo.icm }, 'Jetons + primes'))),
      labo.icm ? [h('label', {}, 'Inscrits', num(labo, 'inscrits')), h('label', {}, 'Restants', num(labo, 'restants')), h('label', {}, 'Part prix du buy-in (€)', num(labo, 'prix')), h('label', {}, 'Prime de départ (€)', num(labo, 'prime0'))] : h('label', {}, 'Valeur d’1 bb (€)', num(labo, 'euro'))),
    h('p', {}, h('button.fort', { onclick: calcul }, 'Résoudre')), res];
};

// ---------- bilan ----------
PAGES.bilan = async () => {
  const b = await api('bilan');
  const total = Object.values(b.verdicts).reduce((a, x) => a + x, 0);
  if (!total) return [h('h1', {}, 'Bilan'), h('p', {}, 'Le bilan se remplit au fil des analyses. Reviens quand un premier tournoi aura été traité.')];
  const bons = (b.verdicts.parfait || 0) + (b.verdicts.correct || 0), max = Math.max(...b.evolution.map((e) => e.perte_100), 1), info = h('p.petit.num', { style: 'min-height:1.5em' }, 'Touche une barre pour voir le tournoi.');
  return [h('h1', {}, `${pct(bons / total)} de bonnes décisions`), h('p.doux', {}, `Sur ${fmt(total, 0)} décisions évaluées. Il reste ${fmt((b.verdicts.erreur || 0) + (b.verdicts.grosse_erreur || 0), 0)} erreurs nettes et ${fmt(b.verdicts.imprecision || 0, 0)} imprécision${b.verdicts.imprecision > 1 ? 's' : ''}.`),
    h('h2', {}, 'Ce qui te coûte le plus'),
    !b.fuites.length ? h('p.doux', {}, 'Aucune erreur notable pour l’instant.') : h('div.liste', {}, b.fuites.map((f) => h('div.ligne', {}, h('h3', {}, `${f.situation} : ${f.tendance}`), h('div.droite.num', {}, h('b', {}, `−${fmt(f.perte)} bb`)),
      h('div.petit.doux', {}, `${f.erreurs} fois sur ${f.decisions} dans cette situation`), h('div.droite.petit', {}, 'voir ', f.mains.slice(0, 3).map((m, i) => [i > 0 && ', ', h('a', { href: '#/main/' + encodeURIComponent(m) }, `main ${i + 1}`)]))))),
    b.evolution.length > 1 && [h('h2', {}, 'bb perdues pour 100 mains, par tournoi'), h('div.barres', {}, b.evolution.slice(-60).map((e) => { const t = `${jour(e.date)}, ${e.nom} : ${fmt(e.perte_100)} bb pour 100 mains (${e.mains} mains)`; const f = () => { info.textContent = t; }; return h('button', { 'aria-label': t, onmouseenter: f, onfocus: f, onclick: f }, h('i', { style: `height:${Math.max(1, e.perte_100 / max * 100)}%` })); })), info]];
};

// ---------- réglages ----------
PAGES.reglages = async () => {
  const [r, etat, app] = await Promise.all([api('reglages'), api('etat'), api('appareils')]);
  const dos = h('textarea', { rows: 2, value: r.dossiers.join('\n'), placeholder: 'C:\\Users\\…\\winamax\\documents\\accounts\\Pseudo\\history' });
  const jours = h('input', { type: 'number', min: 0, value: r.jours_auto }), part = h('input', { type: 'number', step: 'any', value: Math.round(r.structure.part_payee * 1000) / 10 }), mini = h('input', { type: 'number', step: 'any', value: r.structure.min_cash });
  const app2 = h('input', { type: 'checkbox', checked: r.approfondir });
  const envoi = async () => {
    try { await api('reglages', { dossiers: dos.value.split('\n').map((x) => x.trim()).filter(Boolean), jours_auto: +jours.value || 0, approfondir: app2.checked, structure: { part_payee: +part.value / 100, min_cash: +mini.value } }); dire('Réglages enregistrés'); route(); } catch (e) { dire(e.message); }
  };
  const qr = (a) => { const e = h('div.qr'); e.innerHTML = a.qr; return e; }; // SVG produit par notre serveur
  return [h('h1', {}, 'Réglages'), h('h2', {}, 'Relier ton téléphone'),
    h('p', {}, 'Avec le téléphone sur le même Wi-Fi que le PC, scanne ce code avec l’appareil photo. Ce lien donne accès à tes mains : ne le partage pas.'),
    app.length ? app.map((a) => h('div.bloc', {}, qr(a), h('p', {}, h('code', {}, a.lien)))) : h('p', {}, 'Ce PC ne semble connecté à aucun réseau.'),
    h('h2', {}, 'Historiques lus'), etat.dossiers.map((d) => h('p', {}, h('code', {}, d.chemin), d.existe ? '' : ' (introuvable)')),
    h('label', {}, 'Autres dossiers, un par ligne', dos),
    h('h2', {}, 'Analyse'),
    h('div.champs', {}, h('label', {}, 'Tournois des derniers jours analysés d’office', jours), h('label', {}, 'Joueurs payés par défaut (%)', part), h('label', {}, 'Gain minimal (× part prix du buy-in)', mini)),
    h('label', { style: 'grid-template-columns:auto 1fr;align-items:center' }, app2, 'Refaire en plus précis les mains où une erreur postflop est détectée'),
    h('p', {}, h('button.fort', { onclick: envoi }, 'Enregistrer')),
    h('h2', {}, 'Règles d’utilisation'), h('p', {}, 'Labo Poker se ferme dès que Winamax s’ouvre et n’analyse que des tournois terminés. Leur règlement interdit les solvers pendant le jeu : n’utilise pas non plus le labo ou les ranges sur un autre appareil quand tu joues.')];
};

addEventListener('hashchange', route);
if (!window.moteur) route();

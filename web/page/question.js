// Écran « Question » : décrire une situation à voix haute, obtenir la solution.
'use strict';
{
  ONGLETS.splice(1, 0, ['question', 'Question']);
  const tactile = matchMedia('(pointer: coarse)').matches;
  const EXEMPLES = ['Je suis au bouton avec as 5 assortis, 25 blindes, le cutoff relance à 2',
    'Grosse blinde, dix neuf de cœur, 30 blindes. Le bouton relance, je paie. Flop roi de cœur 8 de pique 3 de cœur. Je checke, il mise un tiers du pot',
    'Petite blinde, roi valet dépareillé, 12 blindes, tout le monde passe, on est à la bulle'];
  const q = { texte: '', corrige: '', vue: null, souci: '', attente: '', parle: false, dite: '' };

  // ---------- services de Claude, s'ils existent ici ----------
  let micro = null, voix = null, claude_ = null, ecoute_ = false, fige = '';
  const service = (n) => Promise.resolve(window.claude?.use?.(n)).catch(() => null);
  service('sample').then((x) => { claude_ = x; });
  service('tts').then((x) => { voix = x; });
  service('dictation').then((x) => {
    micro = x;
    if (!x) return;
    x.onPartial(({ text }) => { if (ecoute_) ecrit(joint(fige, text)); });
    x.onFinal(({ text }) => { fige = joint(fige, text); ecrit(fige); });
    x.onState(({ state }) => {
      const avant = ecoute_;
      ecoute_ = state === 'listening';
      if (avant && state === 'idle') { ecoute_ = false; setTimeout(() => { if (q.texte.trim()) cherche(true); }, 150); }
      peint();
    });
  });
  const joint = (a, b) => (a.trim() + ' ' + b.trim()).trim();
  let zone = null, corps = null, aide = null, bParle = null;
  const ajuste = () => { zone.style.height = 'auto'; zone.style.height = Math.max(88, zone.scrollHeight + 2) + 'px'; };
  function ecrit(t) { q.texte = t; if (zone) { zone.value = t; ajuste(); } }

  function parler() {
    if (!micro) { // pas de micro pour la page : celui du clavier fait le même travail
      zone.focus();
      aide.hidden = false;
      return;
    }
    if (ecoute_) return void micro.stop().catch(() => {});
    fige = ''; ecrit(''); Object.assign(q, { vue: null, souci: '' });
    micro.start({ language: 'fr' }).catch((e) => {
      if (e?.code === 'not_granted') micro = null;
      aide.hidden = false; zone.focus(); peint();
    });
    peint();
  }

  // ---------- dire la réponse ----------
  const plein = (t) => t.replace(/ bb\b/g, ' blindes').replace(/ %/g, ' pour cent');
  function dit(t) {
    t = plein(t);
    const navigateur = () => {
      if (!window.speechSynthesis) return;
      speechSynthesis.cancel();
      const u = new SpeechSynthesisUtterance(t);
      u.lang = 'fr-FR';
      speechSynthesis.speak(u);
    };
    if (voix) voix.speak(t, { language: 'fr' }).catch((e) => { if (e?.code === 'not_granted') voix = null; else if (e?.code !== 'viewer_stopped' && e?.code !== 'replaced') navigateur(); }); else navigateur();
  }
  function reponse(x) {
    if (x.verdict === 'indicatif') return { titre: 'Pas de solution exacte à plus de deux joueurs', suite: x.textes.join(' ') };
    const l = x.choix.filter((c) => c.freq > 0.04).sort((a, b) => b.freq - a.freq), [a, ...r] = l;
    const proche = x.choix.find((c) => c !== a && a.ev - c.ev < 0.01 * x.pot);
    return { titre: a.nom, suite: r.length ? `${pct(a.freq)} du temps. Sinon ${r.map((c) => `${c.nom.toLowerCase()} ${pct(c.freq)}`).join(', ')}.` : 'À chaque fois.' + (proche ? ` Mais ${proche.nom.toLowerCase()} se vaut presque.` : '') };
  }

  // ---------- comprendre ----------
  const POS = ['UTG', 'HJ', 'CO', 'BTN', 'SB', 'BB'];
  const DEMANDE = `Tu traduis en JSON une situation de poker (tournoi 6-max, no limit) dite à voix haute en français. La dictée du téléphone ne connaît pas le poker : elle a pu remplacer un mot par un autre qui sonne pareil, même au milieu d'une phrase qui semble n'avoir aucun sens. Relis à voix haute et retrouve le terme de poker : « cote of » ou « couteau » = cutoff, « ça roi » = as roi, « tribut » ou « trois bêtes » = 3-bet, « si bête » = c-bet, « aï Jacques » = hijack, « u t j » = UTG, « bébé » = BB, « il colle » = call, « il chaque » = check, « il chauve » = shove, « flotte » = flop, « assis » = as six.
Réponds seulement avec cet objet :
{"phrase": la phrase remise en bon français de poker, courte, sans rien ajouter, "heros": position de celui qui parle, "cartes": "AhKd" ou sans couleurs "AKs" (assorties) "AKo" "77", "joueurs": nombre à table ou null, "tapis": {position ou "moi" ou "tous": blindes}, "primes": {position: euros}, "plateau": ["Qs","7","2"] (la couleur seulement si elle est dite), "texture": "bicolore"|"monocolore"|"arc-en-ciel"|null, "coups": [{"rue":"preflop"|"flop"|"turn"|"river","qui": position ou "moi" ou "?","coup":"fold"|"check"|"call"|"mise"|"relance"|"tapis","montant": nombre ou null,"unite":"bb"|"pot"|"x"|null}], "moment": "debut"|"milieu"|"bulle"|"places"|"finale"|"jetons"|"", "inscrits": null, "restants": null, "buyin": null}
Positions : UTG, HJ, CO, BTN, SB, BB. Couleurs : s pique, h cœur, d carreau, c trèfle. Dix = T. Montants : total de la mise ; « moitié pot » = 0.5 avec unite "pot".
Les coups sont dans l'ordre et s'arrêtent juste avant la décision demandée. N'invente rien : laisse vide ce qui n'est pas dit.
Phrase : `;
  /** Ne garde de la réponse de Claude que ce qui a la bonne forme. */
  function propre(o) {
    const n = (x, a, b) => typeof x === 'number' && x >= a && x <= b ? x : null, carte = (c) => /^[2-9TJQKA][cdhs]?$/.test(c);
    const qui = (p) => POS.includes(p) || p === 'moi' || p === '?';
    const carnet = (m, extra, max) => Object.fromEntries(Object.entries(m || {}).filter(([k, v]) => (qui(k) && k !== '?' || k === extra) && n(v, 0.01, max) != null));
    return {
      heros: POS.includes(o.heros) ? o.heros : '', cartes: /^([2-9TJQKA][cdhs]){2}$|^[2-9TJQKA]{2}[so]?$/.test(o.cartes) ? o.cartes : '',
      joueurs: n(o.joueurs, 2, 6), tapis: carnet(o.tapis, 'tous', 300), primes: carnet(o.primes, '', 100000),
      plateau: (Array.isArray(o.plateau) ? o.plateau : []).filter(carte).slice(0, 5), texture: ['bicolore', 'monocolore', 'arc-en-ciel'].includes(o.texture) ? o.texture : null,
      coups: (Array.isArray(o.coups) ? o.coups : []).filter((c) => c && ['preflop', 'flop', 'turn', 'river'].includes(c.rue) && qui(c.qui) && ['fold', 'check', 'call', 'mise', 'relance', 'tapis'].includes(c.coup)).slice(0, 40)
        .map((c) => ({ rue: c.rue, qui: c.qui, coup: c.coup, montant: n(c.montant, 0.01, 1000), unite: ['bb', 'pot', 'x'].includes(c.unite) ? c.unite : null })),
      moment: ['debut', 'milieu', 'bulle', 'places', 'finale', 'jetons'].includes(o.moment) ? o.moment : '', inscrits: n(o.inscrits, 2, 200000), restants: n(o.restants, 2, 200000), buyin: n(o.buyin, 0.01, 10000),
    };
  }
  let tour = 0;
  /** `vocal` : la question a été dite, la réponse l'est aussi. */
  async function cherche(vocal) {
    const texte = q.texte.trim(), moi = ++tour;
    if (!texte) return void zone?.focus();
    document.activeElement?.blur();
    Object.assign(q, { vue: null, souci: '', corrige: '', attente: 'Je lis ta situation', dite: '' });
    peint();
    let { q: s, manque, restes, doute } = ecoute(texte);
    let lu = texte;
    if ((doute || restes.length) && claude_) {
      q.attente = 'Phrase peu claire : je demande à Claude de la relire'; peint();
      try {
        const brut = await claude_.json(DEMANDE + JSON.stringify(texte)), o = propre(brut);
        if (o.heros && o.cartes) {
          s = o; manque = []; restes = [];
          if (typeof brut.phrase === 'string' && brut.phrase.trim()) lu = brut.phrase.trim().slice(0, 600);
        }
      } catch (e) { if (e?.code === 'not_granted') claude_ = null; }
      if (moi !== tour) return;
    }
    q.corrige = lu === texte ? '' : lu;
    if (manque.length) { q.attente = ''; q.souci = `Il me manque ${manque.join(' et ')}. Ajoute-le à ta phrase.`; return peint(); }
    q.attente = 'Calcul'; peint();
    try {
      await moteur.question(s, lu, (v) => {
        if (moi !== tour) return;
        q.vue = { ...v, restes }; q.attente = v.r ? '' : 'Calcul';
        if (v.r && vocal) {
          const { titre, suite } = reponse(v.r.decision);
          if (!q.dite) dit(`${titre}. ${suite}`); else if (q.dite !== titre) dit(`Après le calcul complet : ${titre}. ${suite}`);
          q.dite = titre;
        }
        peint();
      });
    } catch (e) {
      if (moi !== tour || e.message === 'interrompu') return;
      q.attente = ''; q.souci = e.message.charAt(0).toUpperCase() + e.message.slice(1) + '.'; peint();
    }
  }

  // ---------- montrer ----------
  function compris({ s, restes }) {
    const m = s.main, moi = m.joueurs[m.heros];
    return h('section.compris', {},
      q.corrige && h('p.petit', {}, `Phrase corrigée : « ${q.corrige} »`),
      h('p', {}, h('b', {}, `${s.positions[m.heros]}, ${fmt(moi.tapis / m.bb)} bb `), cartes(moi.cartes), m.plateau.length > 0 && [' sur ', cartes(m.plateau)]),
      h('div.histo', {}, deroule({ ...m, gestes: m.gestes.slice(0, -1) }, s.positions)),
      s.suppose.length > 0 && h('p.petit.doux', {}, 'Supposé : ' + s.suppose.join(' ')),
      restes?.length > 0 && h('p.petit.doux', {}, `Mots non compris : ${restes.slice(0, 6).join(', ')}.`));
  }
  function contenu() {
    const v = q.vue, x = v?.r?.decision;
    if (!v && !q.souci && !q.attente) return accueil();
    const r = x && reponse(x);
    return [
      q.souci && h('div.alerte', {}, q.souci),
      x && h('section.solution', { 'aria-live': 'polite' }, h('p.verdict', {}, r.titre), h('p', {}, r.suite),
        h('p.petit.doux', {}, v.precis === 'encours' ? 'Réponse rapide. Le calcul complet la vérifie.' : v.precis === 'impossible' ? 'Réponse rapide. Le calcul complet n’a pas pu aller au bout sur cet appareil.' : v.souvenir ? 'Déjà résolue : réponse gardée en mémoire.' : 'Vérifiée par le calcul complet.', / joueurs : /.test(x.titre) && ' À plus de deux joueurs, c’est une solution approchée.')),
      x && h('div.actions', {}, h('button', { onclick: () => dit(`${r.titre}. ${r.suite}`) }, 'Écouter'), h('button', { onclick: nouvelle }, 'Autre question')),
      q.attente && h('p.doux', { role: 'status' }, q.attente + '…'),
      v?.s && [h('h2', {}, 'Ce que j’ai compris'), compris(v), h('p.petit.doux', {}, 'Pas ça ? Corrige ta phrase plus haut et relance.')],
      x && x.verdict !== 'indicatif' && [h('h2', {}, 'Le détail'), v.r.alertes.map((t) => h('div.alerte', {}, t)), decision({ ...x, verdict: null, perte: 0, jouee: -1 })],
    ];
  }
  function nouvelle() { tour++; Object.assign(q, { texte: '', vue: null, souci: '', attente: '' }); ecrit(''); peint(); scrollTo(0, 0); if (!tactile) zone.focus(); }
  const pose = (t) => { ecrit(t); cherche(false); scrollTo(0, 0); };
  function accueil() {
    const s = moteur.souvenirs(), n = moteur.etat.niveau;
    return [s.length ? [h('h2', {}, 'Tes dernières questions'), h('div.liste', {}, s.slice(0, 12).map((x) => h('button.ligne.phrase', { onclick: () => pose(x.texte) }, x.texte)))]
      : [h('h2', {}, 'Par exemple'), h('div.liste', {}, EXEMPLES.map((t) => h('button.ligne.phrase', { onclick: () => pose(t) }, t)))],
    n && h('p.petit.doux', {}, `Le solver a étudié ${fmt(n.flops, 0)} flops, dont ${fmt(n.tiens, 0)} chez toi. Chaque flop calculé rend ses réponses rapides plus justes.`)];
  }
  function peint() {
    if (!corps?.isConnected) return;
    corps.replaceChildren(...[contenu()].flat(Infinity).filter(Boolean));
    bParle.textContent = ecoute_ ? 'J’écoute. Touche pour finir' : 'Parler';
    bParle.classList.toggle('ecoute', ecoute_);
  }
  PAGES.question = async () => {
    zone = h('textarea', { rows: 3, id: 'phrase', value: q.texte, 'aria-label': 'Ta situation', placeholder: 'Ta position, tes cartes, ton tapis, puis ce qui s’est passé', oninput: () => { q.texte = zone.value; ajuste(); } });
    zone.setAttribute('enterkeyhint', 'send');
    zone.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); cherche(false); } });
    aide = h('p.petit', { hidden: true }, tactile ? 'L’app Claude du téléphone ne prête pas son micro à cette page. Dicte avec le micro du clavier : les mots de poker mal écrits sont corrigés ensuite. Pour une dictée plus juste, parle dans une discussion Claude, copie le texte et colle-le ici.' : 'Dicte avec la touche micro de ton Mac, ou appuie deux fois sur Contrôle si la dictée est activée. Tu peux aussi taper.');
    bParle = h('button.parler', { onclick: parler }, 'Parler');
    corps = h('div');
    setTimeout(() => { peint(); ajuste(); });
    return [h('h1', {}, 'Décris une situation'), zone, aide,
      h('div.actions', {}, bParle, h('button.fort', { onclick: () => cherche(false) }, 'Voir la solution')),
      h('p.petit.doux', {}, 'Pour revoir une main après coup. Jamais pendant une partie, Winamax l’interdit.'), corps];
  };
}

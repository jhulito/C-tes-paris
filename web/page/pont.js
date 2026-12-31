// Version téléphone : le moteur tourne dans la page. Ce fichier remplace le serveur du PC.
// Il conserve les historiques et les analyses, sur l'appareil et dans l'espace privé de la page.
'use strict';
{
  const mobile = matchMedia('(pointer: coarse)').matches;
  const coeurs = navigator.hardwareConcurrency || 4;
  // Résoudre un flop demande plusieurs centaines de Mo : un seul à la fois sur téléphone
  const FILS = Math.max(1, Math.min(mobile ? 3 : 6, coeurs - 1)), LOURDES = mobile ? 1 : Math.max(1, Math.min(3, FILS - 1));
  const MEMOIRE = mobile ? 260 : 400; // Mo par arbre
  const EXEMPLE = 'exemple/';

  // ---------- fils ----------
  let octets = null;
  async function fil() {
    const w = new Worker('calcul.js'), attente = new Map();
    let n = 0;
    const f = {
      demande: (m) => new Promise((ok, ko) => { attente.set(++n, [ok, ko]); w.postMessage({ n, ...m }); }),
      ferme() { f.morte = true; w.terminate(); for (const [, ko] of attente.values()) ko(new Error('interrompu')); attente.clear(); },
      mo: 0, morte: false,
    };
    w.onmessage = ({ data }) => {
      const a = attente.get(data.n);
      attente.delete(data.n);
      f.mo = data.mo || f.mo;
      if (data.morte) f.morte = true;
      if (a) data.erreur == null ? a[0](data.ok) : a[1](new Error(data.erreur));
    };
    w.onerror = (e) => { f.morte = true; for (const [, ko] of attente.values()) ko(new Error(e.message || 'calcul interrompu')); attente.clear(); };
    await f.demande({ octets });
    return f;
  }
  /** Un fil prêt à résoudre, avec tout ce qui a été appris jusqu'ici. */
  async function filInstruit() {
    const f = libres.pop() || await fil();
    if (f.savoir !== savoir.version) { f.savoir = savoir.version; await f.demande({ chemin: 'savoir', corps: savoirs() }); }
    return f;
  }
  let donnees = null, pret;
  const partant = new Promise((r) => { pret = r; });
  const dem = (chemin, corps) => donnees.demande({ chemin, corps: corps === undefined ? null : corps });

  // ---------- conservation sur l'appareil ----------
  const base = new Promise((ok) => {
    try {
      const r = indexedDB.open('labo-poker', 1);
      r.onupgradeneeded = () => { for (const t of ['textes', 'analyses', 'divers']) r.result.createObjectStore(t); };
      r.onsuccess = () => ok(r.result);
      r.onerror = () => ok(null);
    } catch { ok(null); }
  });
  const local = async (table, mode, f) => {
    const b = await base;
    if (!b) return null;
    return new Promise((ok) => {
      try {
        const t = b.transaction(table, mode), r = f(t.objectStore(table));
        t.oncomplete = () => ok(r && r.result);
        t.onerror = t.onabort = () => ok(null);
      } catch { ok(null); }
    });
  };
  const range = (table, cle, v) => local(table, 'readwrite', (s) => s.put(v, cle));

  // ---------- compression ----------
  const passe = async (flux, octets) => new Uint8Array(await new Response(new Blob([octets]).stream().pipeThrough(flux)).arrayBuffer());
  const b64 = (o) => { let s = ''; for (let i = 0; i < o.length; i += 32768) s += String.fromCharCode(...o.subarray(i, i + 32768)); return btoa(s); };
  const tasse = async (t) => b64(await passe(new CompressionStream('gzip'), new TextEncoder().encode(t)));
  const deplie = async (z) => new TextDecoder().decode(await passe(new DecompressionStream('gzip'), Uint8Array.from(atob(z), (c) => c.charCodeAt(0))));
  const empreinte = async (t) => [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(t)))].slice(0, 12).map((x) => x.toString(16).padStart(2, '0')).join('');

  // ---------- état ----------
  const etat = { fini: 0, actives: new Map(), pause: false, synchro: 'attente', exemple: false, avance: null, verrou: false, app: null };
  try { etat.pause = localStorage.getItem('pause') === '1'; } catch { /* sans mémoire locale */ }
  const textes = new Map(); // nom -> { v: empreinte, l: longueur, t: contenu si l'appareil ne sait pas le garder }
  const analyses = new Map(); // main -> { c, p: passe, t: tournoi, a: contenu si l'appareil ne sait pas le garder }
  let reglages = { corrections: {}, structure: null };
  // Propre à chaque appareil : tout l'historique sur ordinateur, les tournois récents sur téléphone
  let jours = mobile ? 30 : 36500;
  /** Les analyses dépendent des corrections saisies : elles portent leur marque. */
  const marque = (tid) => JSON.stringify(reglages.corrections[tid] || null);
  /** Une analyse refaite avec un moteur plus récent passe devant l'ancienne. */
  const rang = (a) => a.passe + 10 * ((a.version || 1) - 1);
  const dors = (ms) => new Promise((r) => setTimeout(r, ms));
  const tranches = (l, n) => Array.from({ length: Math.ceil(l.length / n) }, (_, i) => l.slice(i * n, (i + 1) * n));
  const avance = (quoi, fait, total) => { etat.avance = fait < total ? { quoi, fait, total } : null; peint(); };
  const surListe = () => /^(tournois)?$/.test(lieu()) && !document.activeElement?.matches('input, textarea');

  const orphelines = new Map(); // analyses reçues avant le tournoi dont elles parlent
  async function recoitAnalyses(liste, garde) { // [{ c, a }]
    if (!liste.length) return;
    const t = await dem('index', liste.map((x) => x.a.main));
    const b = garde && await base, v = [];
    liste.forEach((x, i) => {
      const m = x.a.main, k = analyses.get(m);
      if (garde && !(k && k.c === x.c && k.p >= rang(x.a))) range('analyses', m, x);
      if (!t[i]) orphelines.set(m, x);
      if (t[i] && x.c === marque(t[i])) { v.push(x.a); analyses.set(m, { c: x.c, p: rang(x.a), t: t[i], a: garde && !b ? x.a : null }); }
    });
    if (v.length) await dem('restaure', v);
  }
  /** Parcourt une table locale par morceaux, pour ne pas tout charger d'un coup. */
  async function parcourt(table, f) {
    const cles = await local(table, 'readonly', (s) => s.getAllKeys()) || [];
    for (const c of tranches(cles, 200)) {
      const v = await local(table, 'readonly', (s) => s.getAll(IDBKeyRange.bound(c[0], c.at(-1)))) || [];
      if (v.length === c.length) await f(c, v);
    }
  }
  // ---------- ce que le moteur apprend ----------
  // Chaque flop résolu en entier donne une leçon. Elles s'additionnent, par appareil, puis se réunissent.
  const savoir = { version: 0, moi: null, autres: new Map(), lecons: [], erreurs: [] };
  const savoirs = () => [savoir.moi?.z, ...[...savoir.autres.values()].map((x) => x.z)].filter(Boolean);
  let delaiSavoir = null;
  function apprend(lecon) {
    if (!lecon || etat.exemple) return;
    savoir.lecons.push(lecon);
    if (!delaiSavoir) delaiSavoir = setTimeout(() => retient().catch(() => {}), 3000);
  }
  async function retient() {
    delaiSavoir = null;
    const l = savoir.lecons.splice(0);
    if (!l.length) return;
    const neuf = await dem('retient', l), r = await dem('retient', [savoir.moi?.z, ...l].filter(Boolean));
    savoir.moi = { z: r.savoir, n: r.flops, e: [...(savoir.moi?.e || []), Math.round(1000 * neuf.erreur) / 1000].slice(-40) };
    range('divers', 'savoir', savoir.moi);
    await instruit();
    if (!delaiEnvoi) delaiEnvoi = setTimeout(() => { delaiEnvoi = null; envoieSavoir(); }, 60000);
  }
  let delaiEnvoi = null;
  const envoieSavoir = () => nuage && savoir.moi && enFile(() => essaie(() => nuage.divers.doc('savoir-' + appareil).set({ ...savoir.moi })));
  async function instruit() {
    const r = await dem('savoir', savoirs());
    savoir.version++;
    etat.niveau = { flops: r.flops, tiens: r.tiens, ecart: savoir.moi?.e.length ? savoir.moi.e.slice(-10).reduce((a, x) => a + x, 0) / Math.min(10, savoir.moi.e.length) : null };
    peint();
  }
  let appareil = null;
  try { appareil = localStorage.getItem('appareil'); if (!appareil) localStorage.setItem('appareil', appareil = crypto.randomUUID().slice(0, 8)); } catch { appareil = crypto.randomUUID().slice(0, 8); }

  // ---------- questions ----------
  let souvenirs = [];
  /** Résout une situation décrite : d'abord une réponse rapide, puis le calcul complet. `suite` reçoit chaque étape. */
  let poses = 0;
  const filsQuestion = new Set();
  async function question(q, texte, suite) {
    const moi = ++poses, vieux = () => moi !== poses || etat.verrou;
    for (const f of filsQuestion) f.ferme();
    filsQuestion.clear();
    await partant;
    const s = await dem('situation', q);
    if (vieux()) return;
    const deja = await local('divers', 'readonly', (t) => t.get('q:' + s.cle));
    const garde = async (r) => {
      await range('divers', 'q:' + s.cle, r);
      souvenirs = [{ cle: s.cle, q, texte, quand: Date.now() }, ...souvenirs.filter((x) => x.cle !== s.cle)];
      for (const x of souvenirs.splice(200)) local('divers', 'readwrite', (t) => t.delete('q:' + x.cle));
      range('divers', 'souvenirs', souvenirs);
    };
    if (vieux()) return;
    suite({ s });
    if (deja && deja.decision.verdict !== 'indicatif') { suite({ s, r: deja, souvenir: true }); await garde(deja); return; }
    const structure = (await dem('reglages')).structure;
    const resout = async (p, memoire) => {
      const f = await filInstruit();
      if (vieux()) { f.ferme(); return null; }
      filsQuestion.add(f);
      try { return await f.demande({ chemin: 'question', corps: { question: q, passe: p, memoire, structure } }); } finally {
        filsQuestion.delete(f);
        if (f.morte || p || f.mo > 150) f.ferme(); else libres.push(f);
      }
    };
    etat.question = true; // sur téléphone, les mains en attente lui laissent la place
    if (mobile) { const l = [...etat.actives.keys()]; arreteCalculs(); for (const main of l) dem('analyser', { main }).catch(() => {}); }
    try {
      let r = await resout(0, MEMOIRE);
      if (!r || vieux()) return;
      suite({ s, r, precis: 'encours' });
      try {
        const v = await resout(1, MEMOIRE);
        if (!v || vieux()) return;
        r = v;
        apprend(r.lecon);
        delete r.lecon;
      } catch (e) {
        if (!vieux()) suite({ s, r, precis: 'impossible' });
        return;
      }
      suite({ s, r });
      await garde(r);
    } finally { if (moi === poses) { etat.question = false; planifie(); } }
  }

  const relitAnalyses = () => parcourt('analyses', (_, v) => recoitAnalyses(v));

  // ---------- espace privé en ligne ----------
  // « paquets » : un petit sommaire par envoi, suivi en direct. « contenu » : les données, lues à la demande.
  let nuage = null, file = Promise.resolve();
  const enFile = (f) => { file = file.then(f).catch((e) => { etat.synchro = e && e.code === 'quota_exceeded' ? 'pleine' : 'erreur'; etat.avance = null; peint(); }); return file; };
  const TAILLE = 170000;
  async function essaie(f) {
    for (let n = 0; ; n++) {
      try { return await f(); } catch (e) {
        if (n >= 5 || !['resource_exhausted', 'unavailable'].includes(e?.code)) throw e;
        await dors(1000 * 2 ** n * (0.7 + 0.6 * Math.random()));
      }
    }
  }
  const textesEnLigne = new Map(), analysesEnLigne = new Map(), paquets = new Set();
  const noteEnLigne = (m) => {
    if (m.genre === 't') for (const [nom, v, l] of m.noms) { if (!(textesEnLigne.get(nom)?.l > l)) textesEnLigne.set(nom, { v, l }); }
    else for (const [id, p] of m.mains) { const k = id + m.c; if (!(analysesEnLigne.get(k) > p)) analysesEnLigne.set(k, p); }
  };
  async function envoiePaquet(meta, donnees) {
    const id = 'p-' + crypto.randomUUID().slice(0, 18), z = await tasse(JSON.stringify(donnees)), nb = Math.ceil(z.length / TAILLE);
    for (let k = 0; k < nb; k++) await essaie(() => nuage.contenu.doc(`${id}-${k}`).set({ z: z.slice(k * TAILLE, (k + 1) * TAILLE) }));
    paquets.add(id);
    await essaie(() => nuage.paquets.doc(id).set({ ...meta, nb })); // en dernier : un sommaire ne décrit que du complet
    noteEnLigne(meta);
  }
  async function ouvrePaquet(id, nb) {
    let z = '';
    for (let k = 0; k < nb; k++) {
      const s = await essaie(() => nuage.contenu.doc(`${id}-${k}`).get());
      if (!s.exists) return null;
      z += s.data().z;
    }
    return JSON.parse(await deplie(z));
  }

  /** Envoie ce que cet appareil est seul à connaître. */
  let sommaireLu = false, delai = null;
  function pousseBientot(ms) { if (!delai) delai = setTimeout(() => { delai = null; pousse(); }, ms); }
  function pousse() {
    if (!nuage || !sommaireLu) return;
    return enFile(async () => {
      const noms = [...textes].filter(([n, x]) => !n.startsWith(EXEMPLE) && textesEnLigne.get(n)?.v !== x.v && !(textesEnLigne.get(n)?.l > x.l)).map(([n]) => n).sort().reverse();
      let lot = [], poids = 0, fait = 0;
      const part = async () => {
        if (!lot.length) return;
        await envoiePaquet({ genre: 't', noms: lot.map(([n]) => [n, textes.get(n).v, textes.get(n).l]) }, lot);
        fait += lot.length; lot = []; poids = 0;
        avance('Envoi vers tes autres appareils', fait, noms.length);
      };
      for (const n of noms) {
        const x = textes.get(n), t = x && (x.t ?? await local('textes', 'readonly', (s) => s.get(n)));
        if (!t) continue;
        lot.push([n, t]); poids += t.length;
        if (lot.length >= 40 || poids > 1.5e6) await part();
      }
      await part();
      const par = new Map();
      for (const [id, x] of analyses) if (x.p % 10 && x.c === marque(x.t) && !(analysesEnLigne.get(id + x.c) >= x.p)) par.set(x.t, [...(par.get(x.t) || []), id]);
      for (const [t, l] of par) for (const ids of tranches(l, 60)) {
        const v = [];
        for (const id of ids) { const a = analyses.get(id)?.a || (await local('analyses', 'readonly', (s) => s.get(id)))?.a; if (a) v.push(a); }
        if (v.length) await envoiePaquet({ genre: 'a', t, c: marque(t), mains: v.map((a) => [a.main, rang(a)]) }, v);
      }
      if (etat.synchro !== 'ok') { etat.synchro = 'ok'; peint(); }
    });
  }
  const envoieReglages = () => nuage && enFile(() => essaie(() => nuage.divers.doc('reglages').set({ json: JSON.stringify(reglages) })));

  /** Récupère les paquets qui apportent quelque chose à cet appareil, les plus récents d'abord. */
  async function recoit(nouveaux) {
    const utiles = nouveaux.filter(({ m }) => m.genre === 't' ? m.noms.some(([n, , l]) => !(textes.get(n)?.l >= l))
      : m.mains.some(([id, p]) => { const k = analyses.get(id); return !(k && k.c === m.c && k.p >= p); }));
    const T = utiles.filter((x) => x.m.genre === 't').sort((a, b) => (a.m.noms[0][0] < b.m.noms[0][0] ? 1 : -1)), A = utiles.filter((x) => x.m.genre === 'a');
    let fait = 0;
    for (const { id, m } of T) {
      const v = await ouvrePaquet(id, m.nb);
      if (v) await prendTextes(v.filter(([n, t]) => !(textes.get(n)?.l >= t.length)), false); else paquets.delete(id);
      avance('Réception de tes tournois', ++fait, T.length);
      if (surListe() && fait === 1) route();
    }
    fait = 0;
    for (const { id, m } of A) {
      const v = await ouvrePaquet(id, m.nb);
      if (v) await recoitAnalyses(v.map((a) => ({ c: m.c, a })), true); else paquets.delete(id);
      avance('Réception des analyses', ++fait, A.length);
    }
    if (utiles.length && surListe()) route();
  }

  async function appliqueReglages(r) {
    const avant = reglages;
    reglages = { corrections: r.corrections || {}, structure: r.structure || null };
    for (const [tournoi, c] of Object.entries(reglages.corrections)) {
      if (JSON.stringify(c) !== JSON.stringify(avant.corrections[tournoi] || null)) await dem('corrections', { tournoi, corrections: c });
    }
    if (reglages.structure) await dem('reglages', { structure: reglages.structure, jours_auto: jours });
  }

  /** Oublie tout sur cet appareil. */
  let effaceVu = 0;
  async function vide(quand) {
    effaceVu = quand;
    arreteCalculs();
    delie();
    for (const t of ['textes', 'analyses', 'divers']) await local(t, 'readwrite', (s) => s.clear());
    await range('divers', 'efface', quand);
    souvenirs = []; Object.assign(savoir, { moi: null, lecons: [] }); savoir.autres.clear(); await instruit();
    textes.clear(); analyses.clear(); orphelines.clear(); textesEnLigne.clear(); analysesEnLigne.clear(); etat.exemple = false;
    await dem('retire', '');
    for (const tournoi of Object.keys(reglages.corrections)) await dem('corrections', { tournoi, corrections: {} });
    reglages = { ...reglages, corrections: {} };
  }

  async function relie() {
    const [db, user] = await Promise.all([window.claude?.use?.('db'), window.claude?.use?.('user')]).catch(() => []);
    const id = db && user ? await user.id() : null;
    if (!id) { etat.synchro = 'absente'; return peint(); }
    const sous = (n) => db.collection(`data/users/${id}/lists/${n}`);
    nuage = { paquets: sous('paquets'), contenu: sous('contenu'), divers: sous('divers') };
    const ko = (e) => { etat.synchro = e.code === 'quota_exceeded' ? 'pleine' : 'erreur'; peint(); };
    effaceVu = Math.max(effaceVu, await local('divers', 'readonly', (s) => s.get('efface')) || 0);
    const voitEfface = async (s) => {
      if (!s?.exists || !(s.data().quand > effaceVu)) return;
      const q = effaceVu = s.data().quand;
      if (textes.size && !etat.exemple) { await vide(q); route(); } else range('divers', 'efface', q);
    };
    await voitEfface(await nuage.divers.doc('efface').get().catch(() => null));
    // Réglages d'abord : ils conditionnent les analyses acceptées
    const premier = await nuage.divers.doc('reglages').get().catch(() => null);
    if (premier?.exists) { await appliqueReglages(JSON.parse(premier.data().json)); range('divers', 'reglages', reglages); }
    nuage.divers.doc('efface').onSnapshot((s) => { if (!s.metadata.hasPendingWrites) enFile(() => voitEfface(s)); }, ko);
    // Ce que les autres appareils ont appris, et la partie en cours sur l'ordinateur
    for (const d of (await nuage.divers.get().catch(() => ({ docs: [] }))).docs) if (d.id.startsWith('savoir-') && d.id !== 'savoir-' + appareil) savoir.autres.set(d.id, d.data());
    await instruit();
    if (savoir.moi) envoieSavoir();
    nuage.divers.doc('verrou').onSnapshot((s) => {
      if (bureau) return;
      ailleurs = s?.exists && s.data().quand || 0;
      verrouAilleurs();
    }, () => {});
    nuage.divers.doc('reglages').onSnapshot((s) => {
      if (!s.exists || s.metadata.hasPendingWrites) return;
      const j = s.data().json;
      if (j !== JSON.stringify(reglages)) enFile(async () => { await appliqueReglages(JSON.parse(j)); range('divers', 'reglages', reglages); planifie(); });
    }, ko);
    nuage.paquets.onSnapshot((s) => {
      const n = s.docs.filter((d) => !paquets.has(d.id)).map((d) => ({ id: d.id, m: d.data() }));
      n.forEach((x) => { paquets.add(x.id); noteEnLigne(x.m); });
      if (n.length) enFile(() => recoit(n));
      if (!s.metadata.fromCache && !sommaireLu) {
        sommaireLu = true;
        enFile(() => { etat.synchro = 'ok'; });
        pousse();
      }
      if (n.length) enFile(() => { planifie(); peint(); });
    }, ko);
  }

  // ---------- historiques ----------
  async function prendTextes(liste, envoyer = true) {
    if (!liste.length) return 0;
    if (etat.exemple && liste.some(([n]) => !n.startsWith(EXEMPLE))) { etat.exemple = false; await dem('retire', EXEMPLE); }
    const b = await base, l = tranches(liste, 100);
    let n = 0;
    for (let k = 0; k < l.length; k++) {
      n = await dem('ajoute', { textes: l[k], suite: k + 1 < l.length });
      for (const [nom, t] of l[k]) {
        textes.set(nom, { v: await empreinte(t), l: t.length, t: b ? null : t });
        if (!nom.startsWith(EXEMPLE)) range('textes', nom, t);
      }
    }
    if (orphelines.size) { const o = [...orphelines.values()]; orphelines.clear(); await recoitAnalyses(o); }
    if (envoyer) pousseBientot(4000);
    return n;
  }
  const decode = (o) => { try { return new TextDecoder('utf-8', { fatal: true }).decode(o); } catch { return new TextDecoder('windows-1252').decode(o); } };
  const UTILE = /Winamax Poker - Tournament/;
  const change = async (nom, t) => UTILE.test(t) && textes.get(nom)?.v !== await empreinte(t);
  /** Contenu d'une archive .zip : Winamax envoie ainsi l'historique qu'on lui demande. */
  async function* dezippe(o, etages = 2) {
    const d = new DataView(o.buffer, o.byteOffset, o.byteLength);
    let f = o.length - 22;
    while (f >= 0 && d.getUint32(f, true) !== 0x06054b50) f--;
    if (f < 0) throw new Error('archive .zip illisible');
    let p = d.getUint32(f + 16, true);
    for (let n = d.getUint16(f + 10, true); n > 0 && d.getUint32(p, true) === 0x02014b50; n--) {
      const mode = d.getUint16(p + 10, true), taille = d.getUint32(p + 20, true), ici = d.getUint32(p + 42, true), l = d.getUint16(p + 28, true);
      const nom = decode(o.subarray(p + 46, p + 46 + l)).split(/[\\/]/).pop();
      const protege = d.getUint16(p + 8, true) & 1;
      p += 46 + l + d.getUint16(p + 30, true) + d.getUint16(p + 32, true);
      if (nom.startsWith('.') || !/\.(txt|zip)$/i.test(nom)) continue;
      if (protege) throw new Error('archive protégée par un mot de passe');
      const debut = ici + 30 + d.getUint16(ici + 26, true) + d.getUint16(ici + 28, true), brut = o.subarray(debut, debut + taille);
      const x = mode === 8 ? await passe(new DecompressionStream('deflate-raw'), brut) : brut;
      if (/\.txt$/i.test(nom)) yield [nom, x]; else if (etages) yield* dezippe(x, etages - 1);
    }
  }
  async function* deplies(fichiers) {
    for (const f of fichiers) {
      const o = new Uint8Array(await f.arrayBuffer());
      if (/\.zip$/i.test(f.name)) yield* dezippe(o); else yield [f.name, o];
    }
  }
  /** Un seul fichier peut contenir toute une année : on le coupe entre deux mains. */
  function coupe(nom, t) {
    if (t.length < 1.5e6) return [[nom, t]];
    const l = [];
    for (let a = 0; a < t.length;) {
      let z = a + 1e6 < t.length ? t.indexOf('\nWinamax Poker - ', a + 1e6) + 1 : 0;
      if (!z) z = t.length;
      l.push([l.length ? `${nom} (${l.length + 1})` : nom, t.slice(a, z)]);
      a = z;
    }
    return l;
  }
  async function importe(fichiers) {
    const l = [...fichiers].filter((f) => /\.(txt|zip)$/i.test(f.name)).sort((a, b) => b.lastModified - a.lastModified);
    if (!l.length) return dire('Choisis des fichiers .txt ou .zip');
    let n = 0, lus = 0, cash = 0, v = [];
    try {
      for await (const [nom, o] of deplies(l)) {
        for (const [k, t] of coupe(nom, decode(o))) {
          if (/Winamax Poker - CashGame/.test(t)) cash++;
          // Même nom, mais moins complet que celui qu'on a : on garde les deux, les mains en double sont écartées
          if (await change(k, t)) v.push([textes.get(k)?.l >= t.length ? `${k} #${await empreinte(t)}` : k, t]);
        }
        if (++lus % 400 === 0) { n += await prendTextes(v, false); v = []; avance('Lecture des fichiers', lus, Math.max(lus, l.length)); }
      }
    } catch (e) { dire(`Lecture interrompue : ${e.message}`); }
    n += await prendTextes(v);
    pousseBientot(4000);
    etat.avance = null;
    if (!n && cash) return dire('Ces fichiers ne contiennent que du cash game. Labo Poker lit les tournois.');
    fini(n);
  }
  function fini(n) { dire(n ? `${n} main${n > 1 ? 's' : ''} ajoutée${n > 1 ? 's' : ''}` : 'Aucune nouvelle main de tournoi dans ces fichiers'); planifie(); va('#/tournois'); route(); }
  async function colle(t) {
    if (!UTILE.test(t)) return dire('Ce texte ne ressemble pas à un historique de tournoi Winamax');
    fini(await prendTextes([['colle-' + await empreinte(t) + '.txt', t]]));
  }

  // ---------- app sur ordinateur : lecture directe du dossier de Winamax ----------
  // L'app ne fait que lister et lire les .txt des dossiers « history », et regarder si Winamax tourne.
  const RACINES = {
    darwin: ['~/Library/Application Support/winamax/documents/accounts', '~/Documents/Winamax Poker/accounts'],
    win32: ['~/AppData/Roaming/winamax/documents/accounts', '~/Documents/Winamax Poker/accounts'],
  };
  let bureau = null, plateforme = '', tour = null, lecture = false, vus = {};
  async function ouvreBureau() {
    const d = await Promise.resolve(window.claude?.use?.('desktop')).catch(() => null);
    if (!d?.fs) {
      const etatApp = await d?.install?.state().catch(() => 'unavailable');
      etat.app = etatApp && etatApp !== 'unavailable' ? { installe: etatApp, demande: () => d.install[etatApp === 'installed' && d.install.open ? 'open' : 'request']() } : null;
      return peint();
    }
    bureau = d;
    d.app.dock.setIcon(icone()).catch(() => {});
    plateforme = await d.os.platform().catch(() => 'darwin');
    vus = await local('divers', 'readonly', (s) => s.get('vus')) || {};
    etat.app = { relie: false, fichiers: 0, lu: 0, souci: '', chemin: await local('divers', 'readonly', (s) => s.get('chemin')) || '', dossiers: await local('divers', 'readonly', (s) => s.get('dossiers')) || [] };
    const deja = await local('divers', 'readonly', (s) => s.get('relie'));
    if (deja && await d.permissions.state('full-access').catch(() => '') === 'granted') demarreLecture(); else if (surListe()) route();
  }
  function icone() {
    const c = document.createElement('canvas'), g = c.getContext('2d');
    c.width = c.height = 256;
    g.fillStyle = '#0f3d33'; g.beginPath(); g.roundRect(8, 8, 240, 240, 54); g.fill();
    g.fillStyle = '#f4f4f2'; g.beginPath();
    g.moveTo(128, 48); g.bezierCurveTo(150, 90, 206, 112, 206, 150); g.bezierCurveTo(206, 186, 162, 194, 140, 168);
    g.lineTo(154, 208); g.lineTo(102, 208); g.lineTo(116, 168); g.bezierCurveTo(94, 194, 50, 186, 50, 150); g.bezierCurveTo(50, 112, 106, 90, 128, 48); g.fill();
    return c.toDataURL('image/png');
  }
  /** À appeler depuis un clic : c'est là que l'autorisation est demandée. */
  async function relieWinamax(chemin) {
    if (chemin !== undefined) { etat.app.chemin = chemin.trim(); await range('divers', 'chemin', etat.app.chemin); }
    const p = await bureau.permissions.request(['full-access']).catch(() => ({}));
    if (p['full-access'] === 'denied') { await bureau.permissions.manage().catch(() => {}); if (await bureau.permissions.state('full-access').catch(() => '') !== 'granted') return dire('Sans cette autorisation, l’app ne peut pas lire le dossier'); }
    else if (p['full-access'] !== 'granted') return dire('Autorisation non accordée');
    await range('divers', 'relie', true);
    demarreLecture();
  }
  function demarreLecture() {
    etat.app.relie = true;
    clearInterval(tour);
    let n = 0;
    const pas = async () => { if (await surveille()) return; if (n++ % 12 === 0) lit(); };
    tour = setInterval(pas, 5000);
    pas(); route();
  }
  function delie() { clearInterval(tour); tour = null; vus = {}; if (etat.app && 'relie' in etat.app) Object.assign(etat.app, { relie: false, fichiers: 0, lu: 0, dossiers: [] }); }
  // L'app sur ordinateur prévient les autres appareils : le téléphone se ferme aussi pendant la partie
  let ailleurs = 0, signale = 0, reveil = null;
  function verrouAilleurs() {
    clearTimeout(reveil);
    const reste = ailleurs + 600000 - Date.now(), ouvert = reste > 0;
    if (ouvert) reveil = setTimeout(verrouAilleurs, reste + 1000);
    if (ouvert === etat.verrou) return;
    etat.verrou = ouvert;
    if (ouvert) arreteCalculs(); else planifie();
    route();
  }
  // Winamax ajoute chaque main à l'historique dès qu'elle est finie, et écrit un résumé à la sortie du tournoi.
  const REPIT = 15 * 60e3;
  let vuJeu = 0, jeu = true;
  /** Winamax est ouvert : une partie est-elle en cours ? Dans le doute, oui. */
  async function partieEnCours() {
    if (Date.now() - vuJeu < 14000) return jeu;
    try {
      const { trouve, vu, souci } = await listeHistoriques();
      // Le nom commence par la date de départ : seuls les tournois d'hier et d'aujourd'hui peuvent encore tourner
      const jour = (n) => { const d = new Date(Date.now() - n * 86400e3); return d.getFullYear() + String(d.getMonth() + 1).padStart(2, '0') + String(d.getDate()).padStart(2, '0'); };
      const ages = [jour(0), jour(1), jour(-1)], date = async (n) => trouve.has(n) ? (await bureau.fs.stat(trouve.get(n))).mtimeMs : 0;
      let joue = !vu || !!souci;
      for (const n of trouve.keys()) {
        if (joue) break;
        if (/_summary\.txt$/i.test(n) || /^\d{8}_/.test(n) && !ages.includes(n.slice(0, 8))) continue;
        const m = await date(n);
        if (Date.now() - m < REPIT && await date(n.replace(/\.txt$/i, '_summary.txt')) < m - 30000) joue = true;
      }
      jeu = joue;
    } catch { jeu = true; }
    vuJeu = Date.now();
    return jeu;
  }
  /** Jamais pendant une partie : tout s'arrête tant qu'un tournoi tourne dans Winamax. */
  async function surveille() {
    let ouvert = false;
    try {
      const r = await bureau.childProcess.exec(plateforme === 'win32' ? 'tasklist /fo csv /nh' : 'ps -axo comm=', { timeout: 4000 });
      ouvert = /winamax/i.test(r.stdout);
      etat.app.aveugle = !r.stdout;
      if (ouvert) ouvert = await partieEnCours(); else vuJeu = 0;
    } catch { etat.app.aveugle = true; }
    if (nuage && (ouvert ? Date.now() - signale > 240000 : signale)) {
      signale = ouvert ? Date.now() : 0;
      nuage.divers.doc('verrou').set({ quand: signale }).catch(() => {});
    }
    if (ouvert !== etat.verrou) {
      etat.verrou = ouvert;
      if (ouvert) arreteCalculs(); else { setTimeout(lit, 2000); planifie(); }
      route();
    }
    return ouvert;
  }
  async function listeHistoriques() {
    const f = bureau.fs, trouve = new Map();
    const dossier = async (d, reste) => {
      for (const e of await f.readdir(d)) {
        if (e.isDirectory && reste) await dossier(d + '/' + e.name, reste - 1);
        else if (e.isFile && /\.txt$/i.test(e.name)) trouve.set(e.name, d + '/' + e.name);
      }
    };
    let souci = '', vu = false;
    if (etat.app.chemin) { await dossier(etat.app.chemin, 3); vu = true; }
    else for (const r of RACINES[plateforme] || RACINES.darwin) {
      try {
        if (!await f.exists(r)) continue;
        for (const compte of await f.readdir(r)) {
          const h = `${r}/${compte.name}/history`;
          if (compte.isDirectory && await f.exists(h)) { vu = true; await dossier(h, 1); }
        }
      } catch (e) { souci = e.message; }
    }
    // Copies trouvées ailleurs sur l'ordinateur ; à nom égal, le dossier de Winamax l'emporte
    for (const d of etat.app.dossiers) {
      try { for (const e of await f.readdir(d)) if (e.isFile && /\.txt$/i.test(e.name) && !trouve.has(e.name)) { trouve.set(e.name, d + '/' + e.name); vu = true; } } catch { /* dossier déplacé */ }
    }
    return { trouve, vu, souci };
  }
  /** Cherche des historiques dans tout le dossier personnel : anciennes versions, copies, logiciels de suivi. */
  async function chercheAilleurs() {
    if (etat.app.cherche) return;
    etat.app.cherche = true; peint();
    const evite = ['Pictures', 'Music', 'Movies', 'Library/Caches'].map((x) => `-path "$HOME/${x}"`).join(' -o ');
    const avant = new Set(etat.app.dossiers);
    try {
      const r = await bureau.childProcess.exec(plateforme === 'win32' ? 'dir /s /b "%USERPROFILE%\\*_holdem_*.txt"'
        : `find "$HOME" \\( ${evite} -o -name node_modules \\) -prune -o -type f -name '*_holdem_*.txt' -print 2>/dev/null | sed 's|/[^/]*$||' | sort -u`, { timeout: 300000 });
      const l = r.stdout.split(/\r?\n/).filter(Boolean).map((x) => plateforme === 'win32' ? x.replace(/\\/g, '/').replace(/\/[^/]*$/, '') : x);
      etat.app.dossiers = [...new Set(l)].filter((d) => !/\/accounts\/[^/]+\/history$/.test(d) || !RACINES[plateforme]?.some((x) => d.includes(x.slice(1))));
      await range('divers', 'dossiers', etat.app.dossiers);
      if (etat.app.dossiers.some((d) => !avant.has(d))) await lit();
      const n = etat.app.dossiers.length;
      dire(n ? `${n} autre${n > 1 ? 's' : ''} dossier${n > 1 ? 's' : ''} d’historiques trouvé${n > 1 ? 's' : ''}` : 'Pas d’autre historique sur cet ordinateur');
    } catch (e) { dire(`Recherche interrompue : ${e.message}`); }
    etat.app.cherche = false; peint();
  }
  async function lit() {
    if (lecture || !etat.app?.relie || etat.verrou) return;
    lecture = true;
    const moi = tour;
    let nouvelles = 0;
    try {
      const { trouve, vu, souci } = await listeHistoriques();
      etat.app.souci = souci ? 'refus' : vu ? '' : 'absent';
      etat.app.detail = souci;
      const noms = [...trouve.keys()].sort().reverse();
      // Un tournoi fini ne change plus : on ne revérifie que les fichiers inconnus ou récents
      const connu = (n) => vus[n] && (vus[n].hors || textes.has(n));
      const suspects = noms.filter((n, i) => i < 40 || !connu(n) || Date.now() - vus[n].m < 2 * 86400e3);
      let fait = 0, touche = false;
      for (const lot of tranches(suspects, 60)) {
        if (moi !== tour || etat.verrou) return;
        const v = [];
        await Promise.all(lot.map(async (n) => {
          try {
            const s = await bureau.fs.stat(trouve.get(n));
            if (connu(n) && vus[n].m === s.mtimeMs && vus[n].s === s.size) return;
            const t = decode(await bureau.fs.readFile(trouve.get(n))), utile = UTILE.test(t);
            if (utile && await change(n, t)) v.push([n, t]);
            vus[n] = { m: s.mtimeMs, s: s.size, hors: !utile };
            touche = true;
          } catch (e) { etat.app.souci = 'refus'; etat.app.detail = e.message; }
        }));
        if (moi !== tour) return;
        nouvelles += await prendTextes(v);
        fait += lot.length;
        if (v.length || etat.avance) avance('Lecture de Winamax', fait, suspects.length);
        if (v.length && fait <= 60) { if (surListe()) route(); planifie(); }
      }
      if (touche) range('divers', 'vus', vus);
      etat.app.fichiers = noms.filter((n) => vus[n] && !vus[n].hors).length;
      etat.app.lu = Date.now();
    } catch (e) { if (etat.app) { etat.app.souci = /ENOENT/.test(e.message) ? 'absent' : 'refus'; etat.app.detail = e.message; } } finally {
      lecture = false; etat.avance = null; peint();
      if (nouvelles) { dire(`${nouvelles} mains récupérées depuis Winamax`); if (surListe()) route(); planifie(); }
      else if (etat.app?.souci && surListe()) route();
    }
  }

  // ---------- calculs ----------
  const libres = [];
  let enCours = false;
  // Empêche l'écran de s'éteindre pendant les calculs, quand le navigateur le permet
  let veille = null;
  async function eveil() {
    const v = etat.actives.size > 0;
    try {
      if (v && (!veille || veille.released)) veille = await navigator.wakeLock.request('screen');
      if (!v && veille) { await veille.release(); veille = null; }
    } catch { veille = null; }
  }
  let encore = false;
  async function planifie() {
    if (enCours) { encore = true; return; }
    if (etat.pause || etat.verrou || !donnees || etat.question && mobile) return;
    enCours = true;
    try {
      const sauf = [...etat.actives.keys()];
      while (etat.actives.size < FILS) {
        const legere = [...etat.actives.values()].filter((x) => x.lourde).length + (etat.question ? 1 : 0) >= LOURDES;
        const t = await dem('prochaine', [sauf, legere]);
        if (!t || etat.pause || etat.verrou) break;
        sauf.push(t.id);
        const demandee = { lourde: t.lourde, t };
        etat.actives.set(t.id, demandee);
        calcule(t, demandee);
      }
      await dem('en_cours', [...etat.actives.keys()][0] || null);
      await compte();
    } finally { enCours = false; }
    eveil(); peint();
    if (encore) { encore = false; planifie(); }
  }
  async function compte() { const e = await dem('etat'); Object.assign(etat, { mains: e.mains, analysees: e.analysees, reste: e.reste, muettes: e.muettes }); }
  async function changeJours(n) {
    jours = n;
    range('divers', 'jours', n);
    await dem('reglages', { structure: (await dem('reglages')).structure, jours_auto: n });
    await compte();
    planifie();
  }
  async function calcule(t, moi) {
    let f = null;
    try {
      f = await filInstruit();
      if (moi.jetee) { f.ferme(); f = null; return; }
      moi.fil = f;
      const { analyse: a, lecon } = await f.demande({ chemin: 'analyse', corps: { ...t, memoire: Math.round(MEMOIRE * (t.passe > 1 ? 1.5 : 1)) } });
      if (await dem('generation') === t.generation && !moi.jetee) {
        await dem('restaure', [a]);
        etat.fini++;
        apprend(lecon);
        if (!etat.exemple) {
          const c = marque(t.tournoi.id);
          range('analyses', a.main, { c, a });
          analyses.set(a.main, { c, p: rang(a), t: t.tournoi.id, a: await base ? null : a });
          pousseBientot(etat.reste?.[1] > 200 ? 180000 : 20000); // par gros paquets quand il reste beaucoup à faire
        }
      }
    } catch (e) {
      if (!moi.jetee && e.message !== 'interrompu') {
        await dem('echec', [t.id, /memory|allocation|unreachable|out of bounds/i.test(e.message) ? 'pas assez de mémoire sur cet appareil. Réessaie depuis un ordinateur.' : e.message]);
      }
    }
    if (etat.actives.get(t.id) === moi) etat.actives.delete(t.id);
    // la mémoire d'une instance ne se libère qu'en la fermant
    if (f) { if (f.morte || t.lourde || f.mo > 150 || etat.pause) f.ferme(); else libres.push(f); }
    planifie();
  }
  function arreteCalculs() {
    if (etat.verrou) for (const f of filsQuestion) f.ferme();
    for (const [id, x] of etat.actives) { x.jetee = true; x.fil?.ferme(); etat.actives.delete(id); }
    if (donnees) dem('en_cours', null);
  }
  function pause(oui) {
    etat.pause = oui;
    try { localStorage.setItem('pause', oui ? '1' : '0'); } catch { /* sans mémoire locale */ }
    if (oui) arreteCalculs();
    route(); planifie();
  }

  // ---------- ce que l'interface demande ----------
  window.moteur = {
    async api(chemin, corps) {
      await partant;
      const r = await dem(decodeURIComponent(chemin), corps);
      if (chemin === 'corrections') {
        reglages.corrections[corps.tournoi] = corps.corrections;
        range('divers', 'reglages', reglages); envoieReglages(); planifie();
      }
      if (chemin === 'analyser') planifie();
      if (chemin === 'reglages' && corps) { jours = corps.jours_auto; range('divers', 'jours', jours); reglages.structure = corps.structure; range('divers', 'reglages', reglages); envoieReglages(); planifie(); }
      return r;
    },
    question, souvenirs: () => souvenirs, importe, colle, pause, etat, relieWinamax, chercheAilleurs, toutAnalyser: () => changeJours(36500),
    ouvreDossier: () => bureau?.shell.showItemInFolder(etat.app.chemin || RACINES[plateforme][0]).catch(() => {}),
    async exemple() {
      const e = await (await fetch('exemple.json')).json();
      etat.exemple = true;
      await prendTextes(e.textes, false);
      await dem('restaure', e.analyses);
      va('#/tournois'); route();
    },
    async efface() {
      const quand = Date.now();
      if (nuage) {
        clearTimeout(delai); delai = null; effaceVu = quand;
        await file;
        try {
          for (const c of ['paquets', 'contenu', 'divers']) for (const d of (await essaie(() => nuage[c].get())).docs) await essaie(() => nuage[c].doc(d.id).delete());
          // les autres appareils effacent aussi leur copie
          await nuage.divers.doc('efface').set({ quand });
        } catch { return dire('Effacement en ligne incomplet. Réessaie dans un moment'); }
      }
      await vide(quand);
      dire('Tes données sont effacées'); va('#/tournois'); route();
    },
  };
  const peint = () => document.dispatchEvent(new Event('etat'));

  // ---------- démarrage ----------
  (async () => {
    try {
      octets = await (await fetch('moteur.wasm')).arrayBuffer();
      donnees = await fil();
      jours = await local('divers', 'readonly', (s) => s.get('jours')) ?? jours;
      await dem('reglages', { structure: (await dem('reglages')).structure, jours_auto: jours });
      const r = await local('divers', 'readonly', (s) => s.get('reglages'));
      if (r) await appliqueReglages(r);
      // Ce que l'atelier a appris des mains du joueur : un fichier propre à sa page, absent du code public
      const f = await fetch('tes-mains.json').catch(() => null);
      if (f?.ok) savoir.autres.set('tes-mains', await f.json());
      savoir.moi = await local('divers', 'readonly', (s) => s.get('savoir')) || null;
      souvenirs = await local('divers', 'readonly', (s) => s.get('souvenirs')) || [];
      await instruit();
      const total = (await local('textes', 'readonly', (t) => t.count())) || 0;
      let lus = 0;
      await parcourt('textes', async (noms, vals) => {
        lus += noms.length;
        await dem('ajoute', { textes: noms.map((n, i) => [n, vals[i]]), suite: lus < total });
        for (let i = 0; i < noms.length; i++) textes.set(noms[i], { v: await empreinte(vals[i]), l: vals[i].length });
      });
      await relitAnalyses();
      if (document.readyState === 'loading') await new Promise((r) => addEventListener('DOMContentLoaded', r, { once: true }));
      pret();
      route();
      planifie();
      relie();
      ouvreBureau();
    } catch (e) {
      document.querySelector('#page').textContent = 'Le moteur n’a pas pu démarrer sur cet appareil (' + (e.message || e) + '). Il faut iOS 16.4 ou plus récent.';
    }
  })();
}

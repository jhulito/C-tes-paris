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
  const etat = { fini: 0, actives: new Map(), pause: false, synchro: 'attente', exemple: false, erreur: '' };
  try { etat.pause = localStorage.getItem('pause') === '1'; } catch { /* sans mémoire locale */ }
  const textes = new Map(); // nom -> contenu
  let reglages = { corrections: {}, structure: null, jours_auto: 30 };
  /** Les analyses dépendent des corrections saisies : elles portent leur marque. */
  const marque = (tid) => JSON.stringify(reglages.corrections[tid] || null);

  async function recoitAnalyses(liste) { // [{ c, a }]
    if (!liste.length) return;
    const t = await dem('index', liste.map((x) => x.a.main));
    const v = liste.filter((x, i) => t[i] && x.c === marque(t[i])).map((x) => x.a);
    if (v.length) await dem('restaure', v);
  }
  const relitAnalyses = async () => recoitAnalyses(await local('analyses', 'readonly', (s) => s.getAll()) || []);

  // ---------- espace privé en ligne ----------
  let nuage = null, file = Promise.resolve();
  const enFile = (f) => { file = file.then(f).catch((e) => { etat.synchro = e && e.code === 'quota_exceeded' ? 'pleine' : 'erreur'; peint(); }); return file; };
  const TAILLE = 170000;
  async function envoieTexte(nom, t) {
    if (!nuage) return;
    const id = 'h-' + await empreinte(nom), v = await empreinte(t), z = await tasse(t), nb = Math.ceil(z.length / TAILLE);
    for (let k = 0; k < nb; k++) await nuage.textes.doc(`${id}-${k}`).set({ nom, v, k, nb, z: z.slice(k * TAILLE, (k + 1) * TAILLE) });
  }
  let lot = [], delai = null;
  function envoieAnalyse(a, t, date) {
    if (!nuage) return;
    lot.push({ a, t, c: marque(t), date });
    clearTimeout(delai);
    if (lot.length >= 10) videLot(); else delai = setTimeout(videLot, 15000);
  }
  function videLot() {
    clearTimeout(delai);
    const par = new Map();
    for (const x of lot) { const k = x.t + x.c; par.set(k, [...(par.get(k) || []), x]); }
    lot = [];
    for (const v of par.values()) {
      const t = v[0].t;
      enFile(async () => {
        const z = await tasse(JSON.stringify(v.map((x) => x.a)));
        await nuage.analyses.doc(`a-${t}-${crypto.randomUUID().slice(0, 13)}`).set({ t, c: v[0].c, date: v[0].date, z });
      });
    }
  }
  const envoieReglages = () => nuage && enFile(() => nuage.divers.doc('reglages').set({ json: JSON.stringify(reglages) }));

  async function appliqueReglages(r) {
    const avant = reglages;
    reglages = { corrections: r.corrections || {}, structure: r.structure || null, jours_auto: r.jours_auto ?? 30 };
    for (const [tournoi, c] of Object.entries(reglages.corrections)) {
      if (JSON.stringify(c) !== JSON.stringify(avant.corrections[tournoi] || null)) await dem('corrections', { tournoi, corrections: c });
    }
    if (reglages.structure) await dem('reglages', { structure: reglages.structure, jours_auto: reglages.jours_auto });
  }

  /** Oublie tout sur cet appareil. */
  async function vide(quand) {
    for (const x of etat.actives.values()) { x.jetee = true; x.fil?.ferme(); }
    etat.actives.clear();
    for (const t of ['textes', 'analyses', 'divers']) await local(t, 'readwrite', (s) => s.clear());
    await range('divers', 'efface', quand);
    textes.clear(); versions.clear(); etat.exemple = false;
    await dem('retire', '');
    for (const tournoi of Object.keys(reglages.corrections)) await dem('corrections', { tournoi, corrections: {} });
    reglages = { ...reglages, corrections: {} };
  }

  const versions = new Map();
  async function relie() {
    const [db, user] = await Promise.all([window.claude?.use?.('db'), window.claude?.use?.('user')]).catch(() => []);
    const id = db && user ? await user.id() : null;
    if (!id) { etat.synchro = 'absente'; return peint(); }
    const sous = (n) => db.collection(`data/users/${id}/lists/${n}`);
    nuage = { textes: sous('textes'), analyses: sous('analyses'), divers: sous('divers') };
    const ko = (e) => { etat.synchro = e.code === 'quota_exceeded' ? 'pleine' : 'erreur'; peint(); };
    const connus = new Set();
    const eff = await nuage.divers.doc('efface').get().catch(() => null);
    if (eff?.exists && eff.data().quand > (await local('divers', 'readonly', (s) => s.get('efface')) || 0) && textes.size && !etat.exemple) { await vide(eff.data().quand); route(); }
    // Réglages d'abord : ils conditionnent les analyses acceptées
    const premier = await nuage.divers.doc('reglages').get().catch(() => null);
    if (premier?.exists) { await appliqueReglages(JSON.parse(premier.data().json)); range('divers', 'reglages', reglages); }
    nuage.divers.doc('reglages').onSnapshot((s) => {
      if (!s.exists || s.metadata.hasPendingWrites) return;
      const j = s.data().json;
      if (j !== JSON.stringify(reglages)) enFile(async () => { await appliqueReglages(JSON.parse(j)); range('divers', 'reglages', reglages); planifie(); });
    }, ko);
    let premierLot = true;
    nuage.textes.onSnapshot((s) => {
      if (s.metadata.fromCache && premierLot) return;
      const envoyer = premierLot;
      premierLot = false;
      enFile(async () => {
        const par = new Map();
        for (const d of s.docs) { const x = d.data(); par.set(x.nom, [...(par.get(x.nom) || []), x]); }
        const v = [];
        for (const [nom, p] of par) {
          const m = p.filter((x) => x.v === p[0].v);
          if (m.length !== p[0].nb || versions.get(nom) === p[0].v) continue;
          versions.set(nom, p[0].v);
          const t = await deplie(m.sort((a, b) => a.k - b.k).map((x) => x.z).join(''));
          if ((textes.get(nom) || '').length < t.length) v.push([nom, t]);
        }
        if (v.length) { await prendTextes(v, false); await relitAnalyses(); if (/^(tournois)?$/.test(lieu()) && !document.activeElement?.matches('input, textarea')) route(); }
        etat.synchro = 'ok';
        // ce que cet appareil est seul à connaître
        if (envoyer) for (const [nom, t] of textes) if (!nom.startsWith(EXEMPLE) && !par.has(nom)) await envoieTexte(nom, t);
        analysesEnLigne(connus, ko);
        planifie(); peint();
      });
    }, ko);
  }
  let abonne = false;
  function analysesEnLigne(connus, ko) {
    if (abonne) return;
    abonne = true;
    nuage.analyses.where('date', '>=', Date.now() / 1000 - 120 * 86400).onSnapshot((s) => {
      const n = s.docs.filter((d) => !connus.has(d.id));
      n.forEach((d) => connus.add(d.id));
      if (n.length) enFile(async () => {
        for (const d of n) {
          const { c, z } = d.data(), l = JSON.parse(await deplie(z));
          await recoitAnalyses(l.map((a) => ({ c, a })));
          for (const a of l) range('analyses', a.main, { c, a });
        }
        peint();
      });
    }, ko);
  }

  // ---------- historiques ----------
  async function prendTextes(liste, envoyer = true) {
    if (etat.exemple && liste.some(([n]) => !n.startsWith(EXEMPLE))) { etat.exemple = false; await dem('retire', EXEMPLE); }
    const n = await dem('ajoute', { textes: liste });
    for (const [nom, t] of liste) {
      textes.set(nom, t);
      if (nom.startsWith(EXEMPLE)) continue;
      range('textes', nom, t);
      if (envoyer) enFile(() => envoieTexte(nom, t));
    }
    return n;
  }
  const decode = (o) => { try { return new TextDecoder('utf-8', { fatal: true }).decode(o); } catch { return new TextDecoder('windows-1252').decode(o); } };
  async function importe(fichiers) {
    const recents = [...fichiers].filter((f) => /\.txt$/i.test(f.name)).sort((a, b) => b.lastModified - a.lastModified).slice(0, 400);
    if (!recents.length) return dire('Aucun fichier .txt dans cette sélection');
    dire('Lecture de ' + recents.length + ' fichiers…');
    const v = [];
    for (const f of recents) {
      const t = decode(await f.arrayBuffer());
      if (/Winamax Poker - Tournament/.test(t) && textes.get(f.name) !== t) v.push([f.name, t]);
    }
    if (!v.length) return dire('Aucun nouveau tournoi Winamax dans ces fichiers');
    fini(await prendTextes(v));
  }
  function fini(n) { dire(n ? `${n} main${n > 1 ? 's' : ''} ajoutée${n > 1 ? 's' : ''}` : 'Aucune nouvelle main dans ces fichiers'); planifie(); va('#/tournois'); route(); }
  async function colle(t) {
    if (!/Winamax Poker - Tournament/.test(t)) return dire('Ce texte ne ressemble pas à un historique de tournoi Winamax');
    fini(await prendTextes([['colle-' + await empreinte(t) + '.txt', t]]));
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
  async function planifie() {
    if (enCours || etat.pause || !donnees) return;
    enCours = true;
    try {
      const sauf = [...etat.actives.keys()];
      while (etat.actives.size < FILS) {
        const t = await dem('prochaine', sauf);
        if (!t) break;
        sauf.push(t.id);
        if (t.lourde && [...etat.actives.values()].filter((x) => x.lourde).length >= LOURDES) { if (sauf.length > 60) break; continue; }
        const demandee = { lourde: t.lourde, t };
        etat.actives.set(t.id, demandee);
        calcule(t, demandee);
      }
      await dem('en_cours', [...etat.actives.keys()][0] || null);
    } finally { enCours = false; }
    eveil(); peint();
  }
  async function calcule(t, moi) {
    let f = null;
    try {
      f = libres.pop() || await fil();
      moi.fil = f;
      const a = await f.demande({ chemin: 'analyse', corps: { ...t, memoire: Math.round(MEMOIRE * (t.passe > 1 ? 1.5 : 1)) } });
      if (await dem('generation') === t.generation && !moi.jetee) {
        await dem('restaure', [a]);
        etat.fini++;
        if (!etat.exemple) {
          range('analyses', a.main, { c: marque(t.tournoi.id), a });
          envoieAnalyse(a, t.tournoi.id, t.tournoi.mains[0].date);
        }
      }
    } catch (e) {
      if (!moi.jetee && e.message !== 'interrompu') {
        await dem('echec', [t.id, /memory|allocation|unreachable|out of bounds/i.test(e.message) ? 'pas assez de mémoire sur cet appareil. Réessaie depuis un ordinateur.' : e.message]);
      }
    }
    etat.actives.delete(t.id);
    // la mémoire d'une instance ne se libère qu'en la fermant
    if (f) { if (f.morte || t.lourde || f.mo > 150 || etat.pause) f.ferme(); else libres.push(f); }
    planifie();
  }
  function pause(oui) {
    etat.pause = oui;
    try { localStorage.setItem('pause', oui ? '1' : '0'); } catch { /* sans mémoire locale */ }
    if (oui) for (const [id, x] of etat.actives) { x.jetee = true; x.fil?.ferme(); etat.actives.delete(id); }
    if (oui && donnees) dem('en_cours', null);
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
      if (chemin === 'reglages' && corps) { Object.assign(reglages, corps); range('divers', 'reglages', reglages); envoieReglages(); planifie(); }
      return r;
    },
    importe, colle, pause, etat, fils: FILS,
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
        clearTimeout(delai); lot = [];
        await file;
        try {
          for (const c of ['textes', 'analyses', 'divers']) for (const d of (await nuage[c].get()).docs) await nuage[c].doc(d.id).delete();
          // les autres appareils effacent aussi leur copie à leur prochaine ouverture
          await nuage.divers.doc('efface').set({ quand });
        } catch { return dire('Effacement en ligne impossible pour l’instant : rien n’a été supprimé ici, réessaie'); }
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
      const r = await local('divers', 'readonly', (s) => s.get('reglages'));
      if (r) await appliqueReglages(r);
      const noms = await local('textes', 'readonly', (s) => s.getAllKeys()) || [], vals = await local('textes', 'readonly', (s) => s.getAll()) || [];
      if (noms.length) { noms.forEach((n, i) => textes.set(n, vals[i])); await dem('ajoute', { textes: noms.map((n, i) => [n, vals[i]]) }); }
      await relitAnalyses();
      if (document.readyState === 'loading') await new Promise((r) => addEventListener('DOMContentLoaded', r, { once: true }));
      pret();
      route();
      planifie();
      relie();
    } catch (e) {
      document.querySelector('#page').textContent = 'Le moteur n’a pas pu démarrer sur cet appareil (' + (e.message || e) + '). Il faut iOS 16.4 ou plus récent.';
    }
  })();
}

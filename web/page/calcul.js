// Fil de calcul : une instance du moteur (WebAssembly). La page en ouvre un pour les données et
// plusieurs autres, jetables, pour résoudre les mains.
'use strict';
let x = null;
const texte = (p, n) => new TextDecoder().decode(new Uint8Array(x.memory.buffer, p, n));
let panique = '';
onmessage = async ({ data }) => {
  const { n, octets, chemin, corps } = data;
  try {
    if (octets) {
      const r = await WebAssembly.instantiate(octets, { page: { horloge: () => Date.now(), journal: (p, l) => { panique = texte(p, l); } } });
      x = r.instance.exports;
      x.demarre();
      return postMessage({ n, ok: true });
    }
    const b = new TextEncoder().encode(JSON.stringify({ chemin, corps }));
    const p = x.reserve(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    const l = x.requete(p, b.length);
    const r = JSON.parse(texte(x.reponse(), l));
    postMessage({ n, ok: r.ok, erreur: r.erreur, mo: x.memory.buffer.byteLength >> 20 });
  } catch (e) {
    // mémoire refusée ou erreur interne : cette instance n'est plus fiable
    postMessage({ n, erreur: panique || String(e && e.message || e), morte: true });
  }
};

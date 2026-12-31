// Écrans propres à la version téléphone : import, état du calcul, réglages.
'use strict';
ONGLETS.splice(ONGLETS.findIndex(([k]) => k === 'labo'), 1);
delete PAGES.labo;
const CHEMIN_MAC = '~/Library/Application Support/winamax/documents/accounts';

function choixFichiers(props, texte, fort) {
  const i = h('input', { type: 'file', multiple: true, hidden: true, onchange: () => { moteur.importe(i.files); i.value = ''; }, ...props });
  return [i, h('button' + (fort ? '.fort' : ''), { onclick: () => i.click() }, texte)];
}
function import_() {
  const t = h('textarea', { rows: 4, id: 'colle', placeholder: 'Winamax Poker - Tournament …' });
  const bureau = !matchMedia('(pointer: coarse)').matches;
  return [
    h('div.actions', {}, choixFichiers({ accept: '.txt,text/plain' }, 'Choisir des fichiers', !bureau), bureau && choixFichiers({ webkitdirectory: true }, 'Choisir le dossier « history »', true)),
    h('details', {}, h('summary', {}, 'Où sont mes fichiers sur le Mac ?'),
      h('ol', {}, h('li', {}, 'Sur le Mac, ouvre cette même page dans Safari ou Chrome, avec ton compte Claude.'),
        h('li', {}, 'Touche « Choisir le dossier », puis tape Cmd + Maj + G et colle ce chemin :', h('br'), h('code', {}, CHEMIN_MAC), ' ', h('button.lien', { onclick: () => navigator.clipboard.writeText(CHEMIN_MAC).then(() => dire('Chemin copié'), () => dire('Copie refusée, recopie-le à la main')) }, 'Copier')),
        h('li', {}, 'Ouvre le dossier à ton pseudo, puis choisis « history ».'), h('li', {}, 'Tes mains apparaissent ici, sur le téléphone aussi.')),
      h('p.petit.doux', {}, 'Si ce dossier n’existe pas, essaie « Documents », puis « Winamax Poker », puis « accounts » : l’emplacement change selon la version. Tu peux aussi envoyer les fichiers .txt au téléphone par AirDrop.')),
    h('details', {}, h('summary', {}, 'Coller un historique'), h('label', {}, 'Texte de l’historique', t), h('p', {}, h('button', { onclick: () => moteur.colle(t.value) }, 'Ajouter'))),
  ];
}
function bandeau() {
  const e = h('div.etat', { role: 'status' });
  const peint = () => {
    if (!e.isConnected && e.dataset.vu) return document.removeEventListener('etat', peint);
    e.dataset.vu = '1';
    const s = moteur.etat, n = s.actives.size;
    e.replaceChildren(
      h('span', {}, s.exemple ? 'Tournoi d’exemple, joueurs fictifs.' : s.pause ? 'Calculs en pause.' : n ? `Calcul de ${n} main${n > 1 ? 's' : ''}. Garde la page ouverte.` : 'Calculs à jour.',
        { pleine: ' Espace en ligne plein : tes données restent sur cet appareil.', erreur: ' Synchro interrompue : tes données restent sur cet appareil.', absente: ' Pas de synchro ici : tes données restent sur cet appareil.' }[s.synchro] || ''),
      ...(s.exemple ? [] : [h('button', { onclick: () => moteur.pause(!s.pause) }, s.pause ? 'Reprendre' : 'Pause')]));
  };
  document.addEventListener('etat', peint);
  peint();
  return e;
}
const tournoisBase = PAGES.tournois;
PAGES.tournois = async (a, moi) => {
  const t = await api('tournois');
  if (!t.length) {
    return [h('h1', {}, 'Revois tes tournois Winamax'),
      h('p', {}, 'Donne-lui tes historiques : le solver rejoue chaque main et te montre ce que la théorie aurait fait, avec les primes et l’ICM.'),
      import_(), h('p', {}, h('button.lien', { onclick: () => moteur.exemple() }, 'Voir un exemple d’abord')),
      h('div.alerte', {}, 'À utiliser après tes parties, jamais pendant. Un tournoi n’est analysé qu’une fois terminé.')];
  }
  const v = await tournoisBase(a, moi);
  return [v[0], bandeau(), v.slice(1), h('h2', {}, 'Ajouter des tournois'), import_()];
};
PAGES.reglages = async () => {
  const r = await api('reglages');
  const jours = h('input', { id: 'jours', type: 'number', min: 0, value: r.jours_auto }), part = h('input', { id: 'part', type: 'number', step: 'any', value: Math.round(r.structure.part_payee * 1000) / 10 }), mini = h('input', { id: 'mini', type: 'number', step: 'any', value: r.structure.min_cash });
  const envoi = async () => { try { await api('reglages', { jours_auto: +jours.value || 0, structure: { part_payee: +part.value / 100, min_cash: +mini.value } }); dire('Réglages enregistrés'); } catch (e) { dire(e.message); } };
  const sur = h('button', { hidden: true, onclick: () => moteur.efface() }, 'Oui, tout effacer');
  return [h('h1', {}, 'Réglages'),
    h('div.champs', {}, h('label', {}, 'Analyser d’office les tournois des derniers (jours)', jours), h('label', {}, 'Joueurs payés par défaut (%)', part), h('label', {}, 'Gain minimal (× part prix du buy-in)', mini)),
    h('p', {}, h('button.fort', { onclick: envoi }, 'Enregistrer')),
    h('h2', {}, 'Tes données'), h('p', {}, 'Tes historiques et tes analyses sont gardés sur cet appareil et dans l’espace privé de cette page, lié à ton compte Claude. C’est ce qui relie ton Mac et ton téléphone.'),
    h('div.actions', {}, h('button', { onclick: () => { sur.hidden = false; } }, 'Effacer mes données'), sur),
    h('h2', {}, 'Règles d’utilisation'), h('p', {}, 'Le règlement de Winamax interdit les solvers pendant le jeu, y compris sur un autre appareil. Cette page ne voit pas si Winamax est ouvert : ferme-la avant de jouer.')];
};

// Écrans propres à la version téléphone : import, état du calcul, réglages.
'use strict';
ONGLETS.splice(ONGLETS.findIndex(([k]) => k === 'labo'), 1);
delete PAGES.labo;
const CHEMIN_MAC = '~/Library/Application Support/winamax/documents/accounts';

function choixFichiers(props, texte, fort) {
  const i = h('input', { type: 'file', multiple: true, hidden: true, onchange: () => { moteur.importe(i.files); i.value = ''; }, ...props });
  return [i, h('button' + (fort ? '.fort' : ''), { onclick: () => i.click() }, texte)];
}
/** Liaison avec Winamax : le bloc dépend de l'endroit où la page est ouverte. */
function liaison() {
  const e = h('div.liaison', {});
  let cle = null;
  const peint = () => {
    if (!e.isConnected && cle !== null) return document.removeEventListener('etat', peint);
    const a = moteur.etat.app, k = JSON.stringify(a && [a.installe, a.relie, a.souci, a.aveugle, a.fichiers, a.cherche, a.lu && Math.floor(a.lu / 60000)]);
    if (k === cle || e.contains(document.activeElement) && document.activeElement.matches('input')) return;
    cle = k;
    e.replaceChildren(h('div', {}, contenuLiaison(a)));
  };
  document.addEventListener('etat', peint);
  peint();
  return e;
}
function contenuLiaison(a) {
  if (!a) {
    return h('details', {}, h('summary', {}, 'Récupérer tous mes tournois automatiquement'),
      h('ol', {}, h('li', {}, 'Sur ton Mac, ouvre l’app Claude (celle qu’on installe, pas le site).'),
        h('li', {}, 'Ouvre cette page dedans, puis choisis « Installer comme app » (« Install as app ») dans son menu.'),
        h('li', {}, 'Dans l’app Labo Poker, clique sur « Relier Winamax » et accepte l’autorisation.')),
      h('p.petit.doux', {}, 'L’app lit alors tous les tournois enregistrés sur ce Mac, puis les nouveaux. Ils arrivent ici tout seuls.'));
  }
  if (a.installe) {
    const ouvre = a.installe === 'installed';
    return [h('p', {}, ouvre ? 'L’app Labo Poker est installée : elle lit tes tournois toute seule.' : 'Installe l’app : elle lira tous les tournois enregistrés sur ce Mac, puis les nouveaux.'),
      h('div.actions', {}, h('button.fort', { onclick: () => a.demande().then((r) => { if (r === 'unavailable' || r === 'failed') dire('Impossible depuis cette fenêtre. Essaie depuis le menu de la page.'); }, (e) => dire(e.message)) }, ouvre ? 'Ouvrir l’app' : 'Installer l’app'))];
  }
  const c = h('input', { id: 'chemin', value: a.chemin, placeholder: '/Users/…/history', autocapitalize: 'off', spellcheck: false });
  const autre = h('details', { open: a.souci === 'absent' }, h('summary', {}, 'Indiquer un autre dossier'), h('label', {}, 'Chemin du dossier « history »', c), h('p', {}, h('button', { onclick: () => moteur.relieWinamax(c.value) }, 'Utiliser ce dossier')));
  if (!a.relie) {
    return [h('p', {}, 'L’app peut lire toute seule les tournois que Winamax a enregistrés sur cet ordinateur. Claude va te demander une autorisation large, l’accès complet à l’ordinateur. Labo Poker s’en sert seulement pour lire ces fichiers et vérifier que tu n’es pas en train de jouer.'),
      h('div.actions', {}, h('button.fort', { onclick: () => moteur.relieWinamax() }, 'Relier Winamax')), autre];
  }
  return [h('p', {}, a.souci === 'absent' ? 'Aucun dossier d’historique trouvé. Joue une main sur Winamax, ou indique le dossier.'
    : a.souci === 'refus' ? `Une partie du dossier n’a pas pu être lue (${a.detail}).`
      : a.lu ? `Relié à Winamax : ${fmt(a.fichiers, 0)} fichiers de tournoi, vérifiés à ${new Date(a.lu).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}.` : 'Relié à Winamax. Première lecture en cours.'),
  a.aveugle && h('div.alerte', {}, 'L’app n’arrive pas à voir si tu joues sur Winamax. Ferme-la avant de jouer.'),
  h('div.actions', {}, h('button', { disabled: !!a.cherche, onclick: () => moteur.chercheAilleurs() }, a.cherche ? 'Recherche en cours…' : 'Chercher dans tout l’ordinateur')), autre];
}
function import_() {
  const t = h('textarea', { rows: 4, id: 'colle', placeholder: 'Winamax Poker - Tournament …' });
  const bureau = !matchMedia('(pointer: coarse)').matches;
  return [liaison(),
    h('details', { id: 'annee' }, h('summary', {}, 'Il te manque des mains ? Demande-les à Winamax'),
      h('p', {}, 'Ton ordinateur ne garde que les mains jouées dessus. Pour avoir aussi celles du téléphone, il faut demander ton historique à Winamax.'),
      h('ol', {}, h('li', {}, 'Sur winamax.fr, connecte-toi et ouvre la page « Historique de mains » de ton compte.'),
        h('li', {}, 'Choisis les tournois et une semaine, le maximum par demande. Commence par les plus récentes.'),
        h('li', {}, 'Télécharge les fichiers reçus par mail et ajoute-les ici sans les ouvrir, un par un ou tous à la fois.')),
      h('div.actions', {}, choixFichiers({}, 'Ajouter les fichiers de Winamax', true))),
    h('details', {}, h('summary', {}, 'Ajouter des fichiers à la main'),
      h('div.actions', {}, choixFichiers({ accept: '.txt,.zip,text/plain,application/zip' }, 'Choisir des fichiers'), bureau && choixFichiers({ webkitdirectory: true }, 'Choisir le dossier « history »')),
      h('p.petit', {}, 'Sur Mac, dans la fenêtre de choix, tape Cmd + Maj + G et colle ce chemin, puis ouvre le dossier à ton pseudo :', h('br'), h('code', {}, CHEMIN_MAC), ' ', h('button.lien', { onclick: () => navigator.clipboard.writeText(CHEMIN_MAC).then(() => dire('Chemin copié'), () => dire('Copie refusée, recopie-le à la main')) }, 'Copier')),
      h('p.petit.doux', {}, 'Sur une ancienne version, c’est « Documents », « Winamax Poker », « accounts ».'),
      h('label', {}, 'Ou colle le texte d’un historique', t), h('p', {}, h('button', { onclick: () => moteur.colle(t.value) }, 'Ajouter ce texte'))),
  ];
}
/** `discret` : ne montre que les transferts en cours. */
function bandeau(discret) {
  const e = h('div.etat', { role: 'status' });
  const peint = () => {
    if (!e.isConnected && e.dataset.vu) return document.removeEventListener('etat', peint);
    e.dataset.vu = '1';
    const s = moteur.etat, n = s.actives.size;
    e.hidden = !!discret && !s.avance;
    const [tout, auto] = s.reste || [0, 0], reste = tout && !auto && !n && !s.pause && !s.exemple;
    e.replaceChildren(
      h('span', {}, s.exemple ? 'Tournoi d’exemple, joueurs fictifs.' : s.avance ? `${s.avance.quoi} : ${fmt(s.avance.fait, 0)} sur ${fmt(s.avance.total, 0)}.` : s.pause ? 'Calculs en pause.' : n && s.muettes ? `Premières réponses : encore ${fmt(s.muettes, 0)} main${s.muettes > 1 ? 's' : ''}. Le calcul complet suit.` : n ? `Calcul en cours${auto ? ` : encore ${fmt(auto, 0)} main${auto > 1 ? 's' : ''} sur ${fmt(s.mains, 0)}` : ''}. Garde la page ouverte.`
        : reste ? `Tes tournois récents sont faits. ${fmt(tout, 0)} main${tout > 1 ? 's' : ''} plus ancienne${tout > 1 ? 's' : ''} pas encore analysée${tout > 1 ? 's' : ''}.` : 'Tout est analysé.',
        { pleine: ' Espace en ligne plein : tes données restent sur cet appareil.', erreur: ' Synchro interrompue : tes données restent sur cet appareil.', absente: ' Pas de synchro ici : tes données restent sur cet appareil.' }[s.synchro] || ''),
      ...(s.exemple ? [] : reste ? [h('button', { onclick: () => moteur.toutAnalyser() }, 'Tout analyser')] : [h('button', { onclick: () => moteur.pause(!s.pause) }, s.pause ? 'Reprendre' : 'Pause')]));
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
      h('p', {}, 'Le solver rejoue chaque main et te montre ce que la théorie aurait fait, avec les primes et l’ICM.'),
      bandeau(true), import_(), h('p', {}, h('button.lien', { onclick: () => moteur.exemple() }, 'Voir un exemple d’abord')),
      h('div.alerte', {}, 'À utiliser après tes parties, jamais pendant. Un tournoi n’est analysé qu’une fois terminé.')];
  }
  const v = await tournoisBase(a, moi);
  return [v[0], bandeau(), v.slice(1), h('h2', {}, 'Ajouter des tournois'), import_()];
};
PAGES.reglages = async () => {
  const r = await api('reglages');
  const jours = h('select', { id: 'jours' }, [[0, 'Aucun'], [30, 'Les 30 derniers jours'], [90, 'Les 3 derniers mois'], [365, 'La dernière année'], [36500, 'Tous']].map(([v, t]) => h('option', { value: v, selected: v === r.jours_auto }, t))), part = h('input', { id: 'part', type: 'number', step: 'any', value: Math.round(r.structure.part_payee * 1000) / 10 }), mini = h('input', { id: 'mini', type: 'number', step: 'any', value: r.structure.min_cash });
  const envoi = async () => { try { await api('reglages', { jours_auto: +jours.value, structure: { part_payee: +part.value / 100, min_cash: +mini.value } }); dire('Réglages enregistrés'); } catch (e) { dire(e.message); } };
  const sur = h('button', { hidden: true, onclick: () => moteur.efface() }, 'Oui, tout effacer');
  return [h('h1', {}, 'Réglages'),
    h('div.champs', {}, h('label', {}, 'Tournois à analyser d’office sur cet appareil', jours), h('label', {}, 'Joueurs payés par défaut (%)', part), h('label', {}, 'Gain minimal (× part prix du buy-in)', mini)),
    h('p', {}, h('button.fort', { onclick: envoi }, 'Enregistrer')),
    moteur.etat.niveau && [h('h2', {}, 'Ce que le solver a appris'), h('p', {}, `${fmt(moteur.etat.niveau.flops, 0)} flops étudiés, dont ${fmt(moteur.etat.niveau.tiens, 0)} sur tes appareils. Chaque flop résolu en entier corrige ses réponses rapides.`,
      moteur.etat.niveau.ecart != null && ` Sur les derniers, il s’était trompé en moyenne de ${fmt(100 * moteur.etat.niveau.ecart, 0)} % du pot en estimant la suite d’une main.`)],
    h('h2', {}, 'Tes données'), h('p', {}, 'Tes historiques et tes analyses sont gardés sur cet appareil et dans l’espace privé de cette page, lié à ton compte Claude. C’est ce qui relie ton Mac et ton téléphone.'),
    h('div.actions', {}, h('button', { onclick: () => { sur.hidden = false; } }, 'Effacer mes données'), sur),
    h('h2', {}, 'Règles d’utilisation'), h('p', {}, 'Le règlement de Winamax interdit les solvers pendant le jeu, y compris sur un autre appareil. Quand l’app de ton ordinateur est ouverte, elle ferme aussi cette page pendant que tu joues : elle le voit aux mains que Winamax enregistre, donc à partir de la première main finie. Le reste du temps, tu peux garder Winamax ouvert pour revoir ton historique, mais Winamax peut regarder quels programmes tournent à côté du sien. Le plus sûr reste de quitter Labo Poker avant de jouer. Sans l’app, la page ne voit rien : ferme-la avant de jouer.')];
};
// Rien ne s'affiche tant qu'une partie est en cours sur l'ordinateur
for (const [k, f] of Object.entries(PAGES)) {
  PAGES[k] = async (...a) => moteur.etat.verrou ? [h('h1', {}, 'Partie en cours'), h('p', {}, moteur.etat.app?.relie ? 'Labo Poker se met en pause pendant que tu joues : leur règlement interdit les solvers. Il reprend tout seul quand ton tournoi est fini, ou tout de suite si tu quittes Winamax.' : 'Ton ordinateur signale que tu joues sur Winamax. Leur règlement interdit les solvers pendant le jeu, y compris sur le téléphone. Labo Poker se rouvre ici après la fin de ta partie.')] : f(...a);
}

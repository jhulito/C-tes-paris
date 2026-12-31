// Comprend une situation de poker dite ou tapée en français : « je suis au bouton avec as roi,
// 25 blindes, UTG relance à 2 ». Rend de quoi remplir une question pour le moteur.
'use strict';
const ecoute = (() => {
  const RANG = { as: 'A', ace: 'A', a: 'A', roi: 'K', rois: 'K', king: 'K', k: 'K', dame: 'Q', dames: 'Q', reine: 'Q', reines: 'Q', queen: 'Q', q: 'Q', valet: 'J', valets: 'J', jack: 'J', j: 'J', t: 'T', 10: 'T', 9: '9', 8: '8', 7: '7', 6: '6', 5: '5', 4: '4', 3: '3', 2: '2' };
  const COULEUR = { pique: 's', piques: 's', coeur: 'h', coeurs: 'h', carreau: 'd', carreaux: 'd', trefle: 'c', trefles: 'c', treffe: 'c' };
  const NOMBRE = { zero: 0, un: 1, une: 1, deux: 2, trois: 3, quatre: 4, cinq: 5, six: 6, sept: 7, huit: 8, neuf: 9, dix: 10, onze: 11, douze: 12, treize: 13, quatorze: 14, quinze: 15, seize: 16, vingt: 20, trente: 30, quarante: 40, cinquante: 50, soixante: 60, cent: 100 };
  const POS = { utg: 'UTG', hj: 'HJ', mp: 'HJ', co: 'CO', btn: 'BTN', sb: 'SB', bb: 'BB' };
  const VERBE = [
    [/^(folde?s?|foldent|passe|passent|couche|couchent|jette|jettent)$/, 'fold'],
    [/^(checke?s?|checkent|check|cheque|cheques|chequent|tcheke?|tchek|parole)$/, 'check'],
    [/^(calle?s?|callent|call|colle|caule|paie|paient|paye|payent|payer|suis?t|suivent|limpe?s?|limpent|limp|complete)$/, 'call'],
    [/^(relance|relances|relancent|raise|raises|raisent|open|opens|openent|ouvert|relancer|ouvre|ouvres|ouvrent|ouverture|surrelance|surrelancent|3bet|3bets|3betent|3bette|4bet|4bets|5bet|isole|squeeze|miniraise)$/, 'relance'],
    [/^(mise|mises|misent|bet|bets|bette|cbet|cbets|cbette|parie|barrel|barrelle|barrele|donk|donkbet)$/, 'mise'],
    [/^(allin|shove|shoves|push|pushe|pousse|boite|envoie)$/, 'tapis'],
  ];
  const VIDE = new Set(('je j suis moi on ai a au aux en la le les l de du des d un une et avec il elle lui qui que qu quoi qoi est c ce ca avais avait avaient etais m min se s sur dans par pour puis ensuite apres alors donc me m mon ma mes son sa ses y nous n ne pas environ '
    + 'tour position main mains cartes carte flop turn river preflop tapis stack stacks blindes blinde bb pot fait fais faire font fois joueur joueurs vilain adversaire tout tous monde derriere devant jusqu ici la-bas situation spot poker question dis dit moi-meme voila bon alors euh ben bah ok tombe arrive tient tiens tenant touche ouais oui aussi encore toujours encore ete ont sont etait '
    + 'effectif effectives effective effectifs profondeur profond relances taille taux reste restant restants restent inscrits paye payes payees places place argent icm bulle finale table debut milieu tournoi space ko prime bounty euros euro buyin start contre face vs villain mais comme quand si suite suites assorti assortis assortie suited depareille depareilles depareillee off offsuit petite grosse taille plus moins').split(' '));

  const nettoie = (t) => ' ' + t.toLowerCase().replace(/œ/g, 'oe').normalize('NFD').replace(/[\u0300-\u036f]/g, '')
    .replace(/♠/g, ' pique ').replace(/♥/g, ' coeur ').replace(/♦/g, ' carreau ').replace(/♣/g, ' trefle ')
    .replace(/[’'`]/g, ' ').replace(/(\d),(\d)/g, '$1.$2').replace(/%/g, ' % ')
    .replace(/[;:!?()"«»\n]/g, ' , ').replace(/[,.](?!\d)/g, ' , ')
    .replace(/(\d)\s*\/\s*(\d)/g, '$1/$2').replace(/(?<!\d)\/|\/(?!\d)/g, ' ').replace(/-/g, ' ')
    .replace(/\s+/g, ' ') + ' ';

  // Ce que la dictée du téléphone écrit à la place des mots de poker : [mots entendus, mot voulu]
  const BET = '(?:bets?|bett?ee?s?|bett?ent|bett?er|beth|bed|bec|baites?)', BLIND = '(?:blinde?r?s?|blaind?e?s?|bleinde?s?|blaines?|blende?s?|blin|brand|blank)';
  const RANGS = '(?:roi|rois|king|dame|reine|queen|valet|jack|dix|neuf|huit|sept|six|cinq|quatre|trois|deux|10|[2-9])', NB = '(\\d+(?:\\.\\d+)?|deux|trois|quatre|cinq|six|sept|huit|neuf|dix|onze|douze|treize|quatorze|quinze|seize|vingt|trente|quarante|cinquante|soixante|cent)';
  const ABIME = [
    ['(?:under|anders?|undeur|onder) (?:the |de |ze |zeu )?(?:gun|gunn|gonne|gone|ganne|gan)|undergun|u ?t ?[gj]|ut[cd]|vtg|(?:hu|eu|u) ?te ?(?:ge|j)|utege|ute ?ge?', 'utg'],
    ['(?:cut|cutt?e|cute|cote|cotes|coupe|coupes|kate?|cate?|cats|kut|cap|coute|couteau|caught) (?:of|off|offe|hof|hoff|oeufs?|ove)|[ck](?:u|a|o|ou)t{1,2}h?off?e?s?', 'co'],
    ['(?:hi|high|hai|haie|ai|aie|ail|aille|hey|ey) ?(?:jacks?|jacques|jaques?|jacque|jake|jac)|h j', 'hj'],
    ['boutt?ons?|moutons?|b t n', 'btn'],
    [`${NB} (?:bebes?|b b|bibi|bbs?)`, '$1 blindes'],
    [`(?:big|bigue|bigg|bic|bique|pig|beg) ${BLIND}|bebe|b b`, 'big blind'],
    [`(?:small|smol|smoll|smal|smalle|mall|smart) ${BLIND}|esbe|es be`, 'small blind'],
    [`(grosses?|petites?) ${BLIND}`, '$1 blindes'],
    [`${NB} ${BLIND}`, '$1 blindes'],
    [`(?:3|trois|tri|trie|tris|tree|try|three|treize) ?${BET}|tribu[ts]*|trebet`, '3bet'],
    [`(?:4|quatre|four|fort|for) ?${BET}`, '4bet'],
    [`(?:c est|c|ce|se|si|six|ci|sea|cie|say|continuation) ?${BET}`, 'cbet'],
    ['(?:all?|ol|hall|hol|oh|o) ?(?:in|ine|inn|line|lin)|on ?line|aul?ine|h?oll?ine?', 'allin'],
    ['flop+e?s|floppe|flope|flotte?s?|flaupe|flock|clope?', 'flop'],
    ['teurne?|turne|turns|terne?|tarn|thorne|tune', 'turn'],
    ['rivers|riveurs?|riveure|ryver|rivere|rivet|reveur|hiver', 'river'],
    ['tapi|tapie|tapisse|tapies', 'tapis'],
    ['vallee|valait|vallet|ballet', 'valet'],
    ['(?:pocket|poquette|pocquet|poket)(?: paires?| pair)?(?: de)?', 'paire de'],
    ['(?:pere|perd|pair|paires) de(?= (?:as|' + RANGS.slice(3) + ')', 'paire de'],
    ['assis', 'as six'], ['assette?', 'as sept'],
    ['(avec|ai|main) (?:ca|sa|asse?|has|hasse|haas|hache|ace)(?= ' + RANGS + ' )', '$1 as'],
    ['(?:ca|asse|has|hasse|haas|ass)(?= (?:roi|king|dame|reine|queen|valet|jack) )', 'as'],
    ['(as|roi|dame|valet) dis', '$1 dix'],
    ['offshoot|offsuite?s?|(?:of|off|offe|hof|oeuf) (?:suite?e?s?|suitede?|suited|soute|sweet|shoot)', 'offsuit'],
    ['soutides?|soutied|souted|swited|suitede?|suitide|sweetede?|sous titree?s?', 'suited'],
    ['(?:heads?|hedge?s?|aides?|ed) ?(?:up|zup|zap|hop)', 'heads up'],
    ['versus|versusse', 'vs'],
  ].map(([a, b]) => [new RegExp(` (?:${a})(?= )`, 'g'), ' ' + b]);
  // Verbes abîmés : seulement juste après celui qui agit, ce sont aussi des mots courants
  const ACTES = [
    ['call', 'cols?|coles?|colles?|cool|coule|kohl|khol|kol|cales?|calles?|carl|colt|caule'],
    ['fold', 'fol|folles?|faulde|fould|fault|faute|fonde?|full|faux|forde?|fort|vole?|volde'],
    ['check', 'chek|checks|chec|tchecs?|tcheck|tchek|chaque|chic|shake|cheik|cheikh|echecs?|tech|teck|chequer?|checker|jacques'],
    ['raise', 'rez|reze|rese|reise|rases?|rise|raize|race|res'],
    ['open', 'opene|ope|hopen|opaine|opine|opin|(?:o|au|eau) pen'],
    ['shove', 'chauves?|chove|shov|chauffes?|show|chaud|choff'],
    ['limp', 'lymphe|lampe|nymphe|limbe?|lipe'],
    ['bet', 'betes?|bettes|beth|bed|baite'],
    ['paie', 'pays|paix|pet|pai|paies|page'],
    ['mise', 'mize|miz|mises|mise'],
  ].map(([b, a]) => [new RegExp(` (je|j|il|elle|on|vilain|co|btn|sb|bb|utg|hj|monde|qui) (?:${a})(?= )`, 'g'), ' $1 ' + b]);

  function mots(t) {
    let s = nettoie(t);
    const r = (a, b) => { s = s.replace(a, b); };
    for (const [a, b] of ABIME) r(a, b);
    // la moyenne du tournoi n'est le tapis de personne
    r(/ (la |le |l )?(moyenne|average|tapis moyen|stack moyen)( du tournoi| de la table| des tapis| des stacks)?( est| etait| c est)?( a| de| d)?( environ)? \d+(\.\d+)?( blindes?| b b| bb)? /g, ' , ');
    // la question elle-même
    r(/ (qu est ce que|c est quoi|que|quoi|quelle|quel) (je |il |est |on )*(dois |doit |faut |faudrait |peux |devrais )*(je |faire|fais|jouer|joue|la solution|le mieux|la theorie|le meilleur coup|la meilleure action)( je| faire)*( ici| la| maintenant)? /g, ' , ');
    r(/ (je (fais|dois faire|joue|peux faire)|on fait|dois je faire|fais je|faut faire|je dois) (quoi|comment)( ici| la| maintenant)? /g, ' , ');
    r(/ (comment )?je (dois |devrais )(faire|jouer|repondre|reagir) /g, ' , ');
    // positions
    r(/ (under the gun|premier de parole|premiere position) /g, ' utg ');
    r(/ (hi ?jack|high ?jack|i ?jack|middle|milieu de parole|mp) /g, ' hj ');
    r(/ (cut ?off?|cutof|cat ?off|cute ?off|cutoffs?) /g, ' co ');
    r(/ (bouton|button|boutons|dealer|donneur|btn|bu) /g, ' btn ');
    r(/ (big blinds|grosses? blindes?|big blindes?|big blind|bigue blinde?|b b)(?= )/g, (m, x, i) => /[\d.] $/.test(s.slice(0, i + 1)) || /(vingt|trente|quarante|cinquante|dix|quinze|douze|cent|huit|sept|six|cinq) $/.test(s.slice(0, i + 1)) ? ' blindes' : ' bb');
    r(/ (petites? blindes?|small blindes?|small blind|small|s b)(?= )/g, ' sb');
    r(/ big (?=(relance|paie|paye|check|mise|call|3|fait|passe|fold))/g, ' bb ');
    r(/(\d)(bb|b) /g, '$1 blindes ');
    r(/ (\d+(?:\.\d+)?) bbs? /g, ' $1 blindes ');
    for (const [a, b] of ACTES) r(a, b);
    r(/ (check|checke|cheque) (rez|reze|rese|reise|rases?|rise|raize|race|res) /g, ' check raise ');
    r(/ check (back|bac|bag|behind) /g, ' check ');
    // actions en plusieurs mots
    r(/ (3|trois|tri|tree|three) ?(bets?|bete|bette|betes|bettes|bettent|betent|better) /g, ' 3bet ');
    r(/ (4|quatre|four) ?(bets?|bete|bette|betes|bettes|bettent) /g, ' 4bet ');
    r(/ (c|ce|se|si|continuation) ?(bets?|bete|bette|bettent) /g, ' cbet ');
    r(/ (mini|min|mine) ?(raise|relance)s? /g, ' relance 2 blindes ');
    r(/ (all ?in|ol ?in|oline|olline|all ?ine|hall ?in) /g, ' allin ');
    r(/ (fait|font|pars|part|partent|met|mets|suis|est|envoie|pousse|mise|relance|va|vais|fais|passe) (a |son |ses |mon |tout |le |les |pour )*(tapis|allin|boite) /g, ' allin ');
    r(/ (check|checke|cheque|tcheck) (raise|relance|shove|allin)s? /g, (m, a, b) => b === 'raise' || b === 'relance' ? ' relance ' : ' allin ');
    r(/ (folds?|passe) (jusqu|to) (a |au )?/g, ' tout le monde passe ');
    r(/ avec (deux|2) (trois|quatre|cinq|six|sept|huit|neuf|dix|as|[3-9]|10)(?! blindes)(?= )/g, ' avec paire de $2');
    r(/ (envoie|pousse|met) (tout|la boite) /g, ' allin ');
    r(/ se couchent? /g, ' fold '); r(/ me couche /g, ' fold ');
    r(/ (tete a tete|heads? ?up|hu|en duel) /g, ' 2 joueurs ');
    r(/ (arc en ciel|rainbow|tricolore|toutes? differentes?|depareille au flop) /g, ' TEXa ');
    r(/ (bicolore|two ?tone|deux tons|avec tirages? couleurs?|avec flush ?draw) /g, ' TEXb ');
    r(/ (monocolore|monotone|unicolore|toutes? de la meme couleur) /g, ' TEXm ');
    r(/ (non|pas) (suitee?s?|assorti(e|s|es)?|suited) /g, ' off ');
    // tailles
    r(/ (la |a |le |une? )?(moitie|demi|1\/2) (du |de |le )?pot /g, ' 0.5 POT '); r(/ (la |a )moitie /g, ' 0.5 POT ');
    r(/ (un |le |a |1 )?(tiers|1\/3) (du |de |le )?pot /g, (m, a, b, c, i) => / (deux|2) $/.test(s.slice(0, i + 1)) ? m : ' 0.33 POT '); r(/ (deux|2|les deux) (tiers) (du |de |le )?(pot )?/g, ' 0.67 POT '); r(/ 2\/3 (du |de |le )?(pot )?/g, ' 0.67 POT '); r(/ (un |1 )tiers /g, ' 0.33 POT '); r(/ 1\/3 /g, ' 0.33 POT ');
    r(/ (trois|3) quarts? (du |de |le )?(pot )?/g, ' 0.75 POT '); r(/ 3\/4 (du |de |le )?(pot )?/g, ' 0.75 POT ');
    r(/ (un |1 )quart (du |de |le )?(pot )?/g, ' 0.25 POT '); r(/ 1\/4 (du |de |le )?(pot )?/g, ' 0.25 POT ');
    r(/ (\d+(?:\.\d+)?) ?(%|pour ?cents?) (du |de |le )?(pot )?/g, (m, x) => ` ${x / 100} POT `);
    r(/ (taille |a hauteur du |le |la taille du )pot /g, ' 1 POT '); r(/ (mise|bet|cbet) pot /g, ' $1 1 POT ');
    r(/ x ?(\d+(?:\.\d+)?) /g, ' $1 FOIS '); r(/ (\d+(?:\.\d+)?) ?(x|fois) /g, ' $1 FOIS ');
    // nombres en lettres (« vingt cinq », « deux et demi »)
    r(/ (vingt|trente|quarante|cinquante|soixante)( et)? (un|deux|trois|quatre|cinq|six|sept|huit|neuf|\d)(?= (blindes|joueurs|euros))/g, (m, a, b, c) => ' ' + (NOMBRE[a] + (NOMBRE[c] ?? +c)));
    r(/ (un|deux|trois|quatre|cinq|\d+) (blindes? )?et demie? /g, (m, a) => ` ${(NOMBRE[a] ?? +a) + 0.5} `);
    r(/ (deux|trois|quatre|\d) (virgule|point) (deux|cinq|\d) /g, (m, a, b, c) => ` ${NOMBRE[a] ?? a}.${NOMBRE[c] ?? c} `);
    s = s.split(' ').map((m) => m in NOMBRE && !['un', 'une'].includes(m) ? String(NOMBRE[m]) : m).join(' ');
    // cartes écrites : AhKd, AKs, A5o, JT
    const v = [];
    for (const m of s.trim().split(' ')) {
      let x;
      if ((x = /^((?:10|[2-9tjqka])[cdhs]){2,5}$/.exec(m)) && !/^(as|ad|ah|ac){1}$/.test(m)) { for (const c of m.match(/(10|[2-9tjqka])[cdhs]/g)) v.push({ k: 'carte', r: RANG[c.slice(0, -1)], c: c.slice(-1) }); } else if ((x = /^([2-9tjqka])([2-9tjqka])([so])$/.exec(m)) && !['as', 'ako'].includes(m)) { v.push({ k: 'carte', r: RANG[x[1]] }, { k: 'carte', r: RANG[x[2]] }, { k: x[3] === 's' ? 'suite' : 'off' }); } else if (/^[tjqka2-9]{2,5}$/.test(m) && /[tjqk]/.test(m) && !['ka', 'aka'].includes(m)) { for (const c of m) v.push({ k: 'carte', r: RANG[c] }); } else if (/^(10|[2-9tjqka])[cdhs]$/.test(m) && m !== 'as') v.push({ k: 'carte', r: RANG[m.slice(0, -1)], c: m.slice(-1) });
      else v.push({ k: 'mot', m });
    }
    return v;
  }

  const num = (x) => x && x.k === 'mot' && /^\d+(\.\d+)?$/.test(x.m) ? +x.m : null;
  const est = (x, ...l) => !!x && x.k === 'mot' && l.includes(x.m);
  const verbe = (x) => x && x.k === 'mot' ? VERBE.find(([r]) => r.test(x.m))?.[1] : undefined;

  /** Lit des cartes à partir de `i`. Rend { cartes: [{r, c}], fin, assorti } */
  function lisCartes(v, i, max) {
    const l = [];
    let assorti = null, j = i, fin = i;
    while (j < v.length && l.length <= max) {
      const x = v[j];
      if (x.k === 'carte') { if (l.length === max) break; l.push({ r: x.r, c: x.c }); fin = ++j; continue; }
      if (x.k !== 'mot') { if (x.k === 'suite' || x.k === 'off') { assorti = x.k === 'suite'; fin = ++j; } break; }
      const n = num(x), suivant = v[j + 1];
      if (n != null && (est(suivant, 'blindes', 'joueurs', 'euros', 'POT', 'FOIS', 'places', 'restants', 'inscrits') || est(v[j + 2], 'blindes') && est(suivant, 'grosses'))) break;
      // « deux cœurs » après les cartes : une texture, pas un deux
      if (l.length >= 2 && n === 2 && suivant?.k === 'mot' && /s$/.test(suivant.m) && COULEUR[suivant.m] && l.length >= max) break;
      if (x.m in RANG && !(x.m === 'a' && (l.length === 0 || !(v[j + 1]?.m in RANG)))) { if (l.length === max) break; l.push({ r: RANG[x.m] }); fin = ++j; continue; }
      if (n != null && l.length < max && /^\d{2,6}$/.test(x.m)) {
        const c = x.m.match(/10|[2-9]/g);
        if (c && c.join('') === x.m && l.length + c.length <= max) { c.forEach((y) => l.push({ r: RANG[y] })); fin = ++j; continue; }
      }
      if (x.m in COULEUR && l.length) {
        const c = COULEUR[x.m];
        // « as roi de cœur » : les deux ; « as de pique roi de cœur » : chacune la sienne
        if (max === 2 && l.length === 2 && !l[0].c && !l[1].c) l[0].c = l[1].c = c; else if (!l.at(-1).c) l.at(-1).c = c;
        fin = ++j; continue;
      }
      if (est(x, 'suite', 'suites', 'suitee', 'suitees', 'assorti', 'assortis', 'assortie', 'assorties', 'suited') && l.length) { assorti = true; fin = ++j; continue; }
      if (est(x, 'off', 'offsuit', 'depareille', 'depareilles', 'depareillee', 'depareillees', 'of') && l.length) { assorti = false; fin = ++j; continue; }
      if (est(x, 'de', 'd', 'du', 'et', 'le', 'la', 'l', 'un', 'une', ',')) { if (l.length === max && x.m === ',') break; j++; continue; }
      break;
    }
    return { cartes: l, fin, assorti };
  }

  return function ecoute(texte) {
    const v = mots(texte), q = { heros: '', cartes: '', tapis: {}, primes: {}, plateau: [], coups: [], moment: '' };
    const restes = [];
    let rue = 'preflop', sujets = [], vilain = null, doute = false, heros = null, pris = new Set();
    let precedent = null, troisBet = null; // dernier à avoir agi
    const nomme = (p) => { if (p !== 'moi' && p !== '?') vilain = p; };
    const relache = () => { // des positions citées sans action
      for (const s of sujets) if (s.pos && !s.agi && !s.contre) { if (!heros && s.pos !== 'moi') heros = s.pos; else nomme(s.pos); }
      sujets = [];
    };
    const montant = (i) => {
      let j = i;
      while (est(v[j], 'a', 'de', 'pour', 'environ', 'la', 'le', 'du', 'd', 'une', 'un', 'fait')) j++;
      const n = num(v[j]);
      if (n == null) return null;
      if (est(v[j + 1], 'POT')) return { x: n, u: 'pot', fin: j + 2 };
      if (est(v[j + 1], 'FOIS')) return { x: n, u: 'x', fin: j + 2 };
      if (est(v[j + 1], 'blindes')) return { x: n, u: 'bb', fin: j + 2 };
      if (est(v[j + 1], 'joueurs', 'euros')) return null;
      return { x: n, u: 'bb', fin: j + 1 };
    };
    for (let i = 0; i < v.length;) {
      const x = v[i];
      // ---- cartes
      if (rue === 'preflop' && !q.cartes) {
        if (est(x, 'paire', 'paires')) {
          let j = i + 1;
          while (est(v[j], 'de', 'd', 'des', 'l')) j++;
          const c = lisCartes(v, j, 1);
          if (c.cartes.length) { q.cartes = c.cartes[0].r + c.cartes[0].r; relache(); i = c.fin; continue; }
        }
        if (x.k === 'mot' && ['as', 'rois', 'dames', 'valets'].includes(x.m) && est(v[i - 1], 'les', 'des') || x.k === 'mot' && ['rois', 'dames', 'valets'].includes(x.m)) { q.cartes = RANG[x.m].repeat(2); relache(); i++; continue; }
        const c = !est(x, 'a', 'de', 'd', 'la', 'le', 'l', 'un', 'une', 'et', ',') || x.k === 'carte' || est(x, 'a') && v[i + 1]?.m in RANG && !(num(v[i + 1]) != null && !est(v[i - 1], 'avec', 'ai', 'main', ',')) ? lisCartes(v, i, 2) : { cartes: [] };
        if (c.cartes.length === 2 && !(verbe(v[i - 1]) || est(v[i - 1], 'a') && verbe(v[i - 2]))) {
          const [a, b] = c.cartes;
          if (a.c && b.c) q.cartes = a.r + a.c + b.r + b.c;
          else { q.cartes = a.r + b.r + (a.r === b.r ? '' : c.assorti ? 's' : 'o'); q.incertain = a.r !== b.r && c.assorti == null; }
          relache(); i = c.fin; continue;
        }
      }
      if (x.k !== 'mot') { if (x.k === 'carte') { restes.push(x.r); doute = true; } i++; continue; }
      // ---- rues
      if (est(x, 'flop') || est(x, 'turn', 'tournant', 'teurn', 'tourne') || est(x, 'river', 'riviere')) {
        const r = x.m === 'flop' ? 'flop' : /^t/.test(x.m) ? 'turn' : 'river', deja = { flop: 0, turn: 3, river: 4 }[r], nb = r === 'flop' ? 3 : 1;
        relache();
        rue = r;
        let j = i + 1;
        while (est(v[j], 'vient', 'est', 'arrive', 'tombe', 'c', 'on', 'a', 'avec', 'sur', 'un', 'une', 'le', 'la', 'les', 'l', 'de', 'd', ',', 'donne', 'ouvre', 'sort', 'ca', 'touche', 'en', 'dit')) j++;
        const c = lisCartes(v, j, nb);
        if (c.cartes.length === nb && q.plateau.length === deja) { q.plateau.push(...c.cartes.map((y) => y.r + (y.c || ''))); i = c.fin; } else { doute = true; i++; }
        continue;
      }
      if (/^TEX/.test(x.m)) { q.texture = { TEXa: 'arc-en-ciel', TEXb: 'bicolore', TEXm: 'monocolore' }[x.m]; i++; continue; }
      if (num(x) != null && v[i + 1]?.k === 'mot' && COULEUR[v[i + 1].m] && rue === 'flop') {
        const n = num(x), c = COULEUR[v[i + 1].m];
        if (n === 2 || n === 3) {
          q.texture = n === 3 ? 'monocolore' : 'bicolore';
          let k = 0;
          q.plateau = q.plateau.map((y) => y.length === 1 && k < n ? (k++, y + c) : y);
          i += 2; continue;
        }
      }
      // ---- le tournoi autour
      if (est(x, 'bulle')) { q.moment = 'bulle'; i++; continue; }
      if (est(x, 'finale')) { q.moment = 'finale'; i++; continue; }
      if (est(x, 'debut')) { q.moment = 'debut'; i++; continue; }
      if (est(x, 'argent', 'itm') || est(x, 'places') && est(v[i + 1], 'payees')) { q.moment = 'places'; i++; continue; }
      if (est(x, 'jetons', 'chipev', 'cash') || est(x, 'sans') && est(v[i + 1], 'icm')) { q.moment = 'jetons'; i += est(x, 'sans') ? 2 : 1; continue; }
      if (est(x, 'sans') && est(v[i + 1], 'prime', 'primes', 'bounty', 'ko')) { q.sans_prime = true; i += 2; continue; }
      const n = num(x);
      if (n != null) {
        const s = v[i + 1];
        if (est(s, 'joueurs', 'left', 'restants') || est(s, 'inscrits')) {
          if (est(s, 'inscrits') || est(v[i + 2], 'inscrits')) q.inscrits = n; else if (n <= 6 && !est(v[i + 2], 'restants')) q.joueurs = n; else q.restants = n;
          i += 2; while (est(v[i], 'restants', 'inscrits', 'left')) i++; continue;
        }
        if (est(s, 'euros', 'euro', '€')) {
          const avant = v.slice(Math.max(0, i - 5), i).some((y) => est(y, 'prime', 'bounty')), apres = v.slice(i + 2, i + 5).some((y) => est(y, 'prime', 'bounty'));
          if (avant || apres) { const p = sujets.at(-1)?.pos ?? precedent ?? 'moi'; q.primes[p === 'moi' ? 'moi' : p] = n; } else q.buyin = n;
          i += 2; continue;
        }
        if (est(s, 'blindes')) { // un tapis
          const phrase = (l) => { const k = l.findIndex((y) => est(y, ',')); return k < 0 ? l : l.slice(0, k); };
          const tous = phrase(v.slice(i + 2, i + 6)).concat(phrase(v.slice(Math.max(0, i - 6), i).reverse())).some((y) => est(y, 'effectif', 'effectifs', 'effective', 'effectives', 'chacun', 'monde', 'tous', 'partout'));
          let j = i + 2;
          while (est(v[j], 'de', 'tapis', 'stack', 'profond', 'profondeur', 'effectif', 'effectifs', 'effective', 'effectives', 'chacun', 'et', ',', 'devant', 'lui')) j++;
          const p = sujets.at(-1)?.pos, agit = verbe(v[j]) && p && p !== 'moi';
          const qui = tous || sujets.at(-1)?.contre ? 'tous' : p && p !== 'moi' && (agit || heros || est(v[i - 1], 'a')) ? p : 'moi';
          q.tapis[qui] = n;
          if (!agit && qui !== p) relache();
          i = agit ? j : i + 2; continue;
        }
        if (est(v[i - 1], 'tapis', 'stack', 'de') && v.slice(Math.max(0, i - 3), i).some((y) => est(y, 'tapis', 'stack'))) { q.tapis[sujets.at(-1)?.pos ?? 'moi'] = n; i++; continue; }
        if (est(s, 'POT', 'FOIS')) { // taille donnée après coup : « il mise, un tiers du pot »
          const c = q.coups.at(-1);
          if (c && c.montant == null && (c.coup === 'mise' || c.coup === 'relance')) { c.montant = n; c.unite = s.m === 'POT' ? 'pot' : 'x'; } else doute = true;
          i += 2; continue;
        }
        restes.push(x.m); doute = true; i++; continue;
      }
      // ---- qui
      if (x.m in POS) {
        const av = v.slice(Math.max(0, i - 4), i), p = POS[x.m];
        const dernier = av.map((y) => y.m).lastIndexOf(','), pres = av.slice(dernier + 1);
        if (pres.some((y) => est(y, 'suis')) && !pres.some((y) => verbe(y) && y.m !== 'suis') || est(v[i - 1], 'moi')) { heros = p; sujets = []; } else if (est(v[i - 1], 'contre', 'vs') || est(v[i - 1], 'le', 'la', 'l', 'a', 'au', 'du') && est(v[i - 2], 'contre', 'vs', 'face')) { relache(); sujets = [{ pos: p, contre: true }]; nomme(p); } else {
          if (!est(v[i - 1], 'et') && !(est(v[i - 1], 'le', 'la', 'l') && est(v[i - 2], 'et'))) relache();
          sujets.push({ pos: p });
        }
        i++; continue;
      }
      if (est(x, 'je', 'j', 'moi')) { if (!sujets.some((s) => s.pos === 'moi')) { relache(); sujets = [{ pos: 'moi' }]; } i++; continue; }
      if (est(x, 'il', 'elle', 'vilain', 'villain', 'adversaire', 'lui')) { relache(); sujets = [{ pos: vilain || '?' }]; i++; continue; }
      if (est(x, 'monde', 'personne', 'autres') || est(x, 'ca') && verbe(v[i + 1]) === 'fold') { sujets = [{ pos: null }]; i++; continue; }
      if (est(x, 'suis') && !est(v[i + 1], 'le', 'la', 'sa', ',') && !(precedent && precedent !== 'moi')) { i++; continue; }
      // « tapis » tout seul : l'action, sauf s'il s'agit du montant d'un tapis
      const tapisAgi = est(x, 'tapis') && sujets.length > 0 && !est(v[i - 1], 'de', 'mon', 'son', 'un', 'le') && !est(v[i + 1], 'de');
      const coup = tapisAgi ? 'tapis' : verbe(x);
      if (coup) {
        let qui = sujets.filter((s) => s.pos), j = i + 1, m = null;
        const personne = sujets.some((s) => s.pos === null);
        const par = est(v[j], 'du', 'de', 'd', 'par') ? (est(v[j + 1], 'la', 'le', 'l') ? j + 2 : j + 1) : -1;
        const passif = v.slice(Math.max(0, i - 3), i).some((y) => est(y, 'me')) && (sujets.at(-1)?.pos === 'moi');
        if (par > 0 && v[par]?.m in POS) { qui = [{ pos: POS[v[par].m] }]; j = par + 1; } else if (passif) qui = [{ pos: vilain || '?' }];
        if (['relance', 'mise', 'tapis'].includes(coup)) {
          m = montant(j);
          if (m) j = m.fin;
        }
        if (personne) { i = j; continue; } // « tout le monde passe »
        if (!qui.length) {
          // sujet non dit : l'autre joueur du coup
          const h = heros || 'moi', ordre = q.joueurs === 2 ? ['BB', 'SB'] : ['SB', 'BB', 'UTG', 'HJ', 'CO', 'BTN'];
          const dernier = q.coups.at(-1)?.rue === rue ? precedent : null;
          const premier = heros && vilain && ordre.indexOf(h) < ordre.indexOf(vilain) ? 'moi' : vilain || '?';
          qui = [{ pos: rue !== 'preflop' && !dernier ? premier : dernier === 'moi' ? vilain || '?' : 'moi' }];
          if (!vilain || rue === 'preflop' && !dernier) doute = true;
        }
        for (const s of qui) {
          const p = s.pos;
          nomme(p);
          if (coup === 'tapis' && m) q.tapis[p] = m.x;
          q.coups.push({ rue, qui: p, coup, ...(m && coup !== 'tapis' ? { montant: m.x, unite: m.u } : {}) });
          if (/^3bet/.test(x.m)) troisBet = q.coups.at(-1);
          precedent = p;
          s.agi = true;
        }
        for (const s of sujets) s.agi = true;
        // le même sujet peut enchaîner (« il check et je mise » remplace le sujet)
        sujets = [];
        i = j; continue;
      }
      if (!VIDE.has(x.m) && x.m !== ',' && !/^(POT|FOIS)$/.test(x.m)) restes.push(x.m);
      i++;
    }
    relache();
    pris = null;
    q.heros = heros || '';
    // Le héros cité par sa position dans une action est bien le héros
    for (const c of q.coups) if (c.qui === heros) c.qui = 'moi';
    // « le bouton 3-bet » sans relance avant : c'est le héros qui avait ouvert, s'il parle avant lui
    if (troisBet && troisBet.qui !== 'moi' && q.coups.filter((c) => c.rue === 'preflop' && ['relance', 'tapis'].includes(c.coup)).length === 1) {
      const ordre = Object.values(POS).filter((p, i, l) => l.indexOf(p) === i);
      if (heros && ordre.indexOf(heros) < ordre.indexOf(troisBet.qui)) q.coups.unshift({ rue: 'preflop', qui: 'moi', coup: 'relance' }); else doute = true;
    }
    for (const m of ['tapis', 'primes']) if (heros && q[m][heros] != null) { q[m].moi = q[m][heros]; delete q[m][heros]; }
    if (vilain && q.tapis['?'] != null) { q.tapis[vilain] = q.tapis['?']; delete q.tapis['?']; }
    const manque = [];
    if (!q.heros) manque.push('ta position');
    if (!q.cartes) manque.push('tes cartes');
    return { q, manque, restes, doute: doute || manque.length > 0 || restes.length > 1 };
  };
})();
if (typeof module !== 'undefined') module.exports = { ecoute };

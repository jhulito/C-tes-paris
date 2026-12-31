# Labo Poker

Ton solver personnel pour les tournois 6-max de Winamax, surtout les Space KO. Il lit les tournois **terminés** enregistrés sur ton PC, rejoue tes décisions avec un solver et te dit ce que la théorie aurait préféré. Tu lis le résultat sur ton PC ou sur ton téléphone.

> **Jamais pendant que tu joues.** Le règlement de Winamax classe les solvers et les outils ICM parmi les logiciels interdits et prévoit l'inspection des processus quand son logiciel est ouvert. Labo Poker refuse donc de démarrer si Winamax tourne et se ferme dès que tu l'ouvres. Il n'y a pas d'option pour l'éviter. N'utilise pas non plus le labo ou les ranges sur ton téléphone pendant une partie. En cas de doute, relis les conditions en vigueur ou écris à leur équipe intégrité.

## Démarrer

1. Ferme Winamax et lance `labo-poker.exe` sur le PC. Une page s'ouvre dans le navigateur.
2. Windows peut afficher « Windows a protégé votre ordinateur », parce que le programme n'est pas signé : *Informations complémentaires*, puis *Exécuter quand même*. S'il demande l'accès au réseau, accepte pour les réseaux **privés** ; le téléphone en a besoin.
3. Les historiques sont cherchés aux emplacements habituels de Winamax. S'il n'en trouve pas, colle le chemin du dossier `history` dans **Réglages**.
4. Téléphone : sur le même Wi-Fi, scanne le QR code de l'onglet **Réglages**, puis « Ajouter à l'écran d'accueil ».

Le PC doit être allumé avec Labo Poker lancé. Pour y accéder hors de chez toi, installe [Tailscale](https://tailscale.com) sur les deux appareils : l'adresse Tailscale du PC apparaît alors aussi dans Réglages. N'ouvre pas le port sur ta box, la liaison n'est pas chiffrée.

## Ce que ça fait

| Onglet | Contenu |
|---|---|
| Tournois | Chaque main, le coût de tes erreurs en bb, la solution avec sa grille 13×13 et une explication |
| Bilan | Tes erreurs les plus coûteuses par type de situation, et ta progression |
| Ranges | Le cadre préflop 6-max, de 10 à 100 bb : ouvrir, face à une ouverture, face à un 3-bet |
| Labo | Invente un spot préflop (tapis, primes, joueurs restants) et résous-le |

Pour chaque main, le calcul tient compte de la position, du tapis de chacun, de la prime de chaque joueur, de l'ICM (joueurs restants et places payées) et du niveau suivant s'il commence avant la prochaine main.

## Comment c'est calculé

- **Préflop** : un solver (Discounted CFR) résout chaque spot avec les vrais tapis. La valeur de « voir un flop » vient d'un modèle ajusté sur 84 solutions du solver postflop. Sur 12 solutions de flops qu'il n'avait pas vus, son erreur type est de 0,095 pot par main, contre 0,149 avec l'équité brute.
- **Postflop en tête-à-tête** : [postflop-solver](https://github.com/b-inary/postflop-solver), modifié pour que les gains intègrent primes et ICM. Chaque rue est résolue à partir des ranges préflop. Si l'adversaire joue un coup que la théorie ne joue jamais, on lui attribue une range plausible et on résout de nouveau.
- **ICM** : Malmuth-Harville, exact même à plusieurs milliers de joueurs.
- **Space KO** : la prime tirée au sort vaut en moyenne la valeur du token. C'est donc cette valeur qui sert, avec la moitié gagnée tout de suite et l'autre ajoutée à ta tête.

## Limites à connaître

- **Pots à 3 joueurs ou plus après le flop** : un second solver (`src/multi.rs`) donne une solution approchée : peu de tailles de mise, mains regroupées par force après la rue étudiée. À plus de deux joueurs, la théorie n'a de toute façon pas de réponse unique. L'écran le signale.
- **Temps de calcul** : quelques secondes pour une main jouée préflop, 5 à 60 s par rue postflop selon le PC et la profondeur. Un tournoi se traite en tâche de fond en 15 à 40 minutes.
- **Tailles de mise** : le solver en propose quelques-unes par rue, pas toutes.
- **Paliers de gains** : l'historique ne les contient pas, ils sont estimés. Par défaut 15 % de payés et un gain minimal de 1,5 × la part prix. À corriger dans Réglages.
- **Joueurs restants** : l'historique ne les donne pas non plus. Ils sont estimés entre le départ et ta place finale. Si tu les connais à un moment donné, touche « Corriger » sur la page d’une main.
- **Format Space KO** : le lecteur est testé sur des tournois KO classiques. À confirmer avec tes vrais fichiers.
- La théorie suppose des adversaires qui jouent bien. Elle ne cherche pas à exploiter les erreurs des tiens.

## Pour développer

```sh
cargo run --release                     # l'application
cargo test --release --lib              # les tests
python3 tests/genere_tournoi.py /tmp/h 60 1   # faux Space KO pour essayer
cargo run --release -- --dossier /tmp/h
cargo build --release --target x86_64-pc-windows-gnu   # exe Windows depuis Linux (gcc-mingw-w64)
```

`cargo run --release --bin atelier -- …` régénère les données embarquées : `equites`, `calibre <csv>`, `ranges`, `position 20`. Augmente `VERSION` dans `src/analyse.rs` quand le moteur change : les mains déjà analysées seront recalculées.

Tes données restent sur ton PC, dans `%APPDATA%\LaboPoker` (ou `~/.labo-poker`). Rien n'est envoyé ailleurs.

## Licence

AGPL-3.0, comme `postflop-solver` (Wataru Inariba), copié dans `vendor/` avec des modifications : table de gains par combinaison de tapis, arrêt de l'arbre à la fin du flop avec valeurs estimées, EV absolues, correctifs de compilation. Les exemples de `tests/donnees` dérivent de [fpdb-3](https://github.com/jejellyroll-fr/fpdb-3), pseudos changés.

## Version téléphone

`outils/page.sh` assemble dans `dist/page` une page web où le solver tourne dans le navigateur (WebAssembly, iOS 16.4 ou plus récent) : aucun ordinateur à laisser allumé. On y dépose les fichiers d'historique ; ils sont gardés sur l'appareil et, si l'hébergeur le propose (`claude.use("db")`), dans un espace privé partagé entre les appareils.

Installée comme app depuis l'app Claude pour ordinateur (`claude.use("desktop")`), la page lit elle-même les dossiers « history » de Winamax, au démarrage puis chaque minute. Elle ne fait que lister et lire les `.txt`, et lancer `ps -axo comm=` pour savoir si Winamax est ouvert. S'il l'est et qu'une partie est en cours, tout s'arrête et rien ne s'affiche : un historique a changé depuis moins de 15 minutes sans que le résumé de fin de tournoi ait suivi, ou bien les fichiers sont illisibles. Limite : la toute première main d'un tournoi n'est pas encore enregistrée, donc pas détectée. Aucune connexion au compte Winamax. Le bouton « Chercher dans tout l'ordinateur » lance une recherche (`find`) des fichiers `*_holdem_*.txt` dans le dossier personnel, sans rien modifier.

Winamax n'enregistre sur l'ordinateur que les mains qui y sont jouées. Pour celles du téléphone, il faut demander l'historique depuis son compte sur winamax.fr ; le fichier reçu s'ajoute tel quel, même en `.zip`. Essayé avec 30 000 mains.

Différences avec la version ordinateur :

- au flop, seule une partie des combos est résolue pour tenir en mémoire : les écarts d'environ 0,1 bb ne sont pas significatifs, et les verdicts en tiennent compte ;
- la page doit rester ouverte pendant les calculs ;
- pas de labo, mais un écran « Question » : on décrit une situation à voix haute ou au clavier, la solution s'affiche et peut être lue. La phrase est comprise sur l'appareil (`web/page/oreille.js`, testé par `node tests/oreille.js`) ; si elle est confuse, elle seule est envoyée à Claude quand l'hébergeur le propose. Pour des mains déjà jouées, jamais pendant une partie : l'app sur ordinateur signale qu'une partie est en cours, et la page se ferme alors aussi sur le téléphone. Si l'app n'est pas ouverte, rien ne peut le détecter.

### Réponses rapides et apprentissage

Résoudre un flop en entier demande une minute ou plus. Chaque main reçoit donc d'abord une réponse rapide : les enchères du flop sont résolues, et la suite (turn, river) est estimée par un modèle appris (`src/instinct.rs`). Le calcul complet passe ensuite et la remplace. Chaque flop résolu en entier donne une leçon qui s'ajoute au modèle, sur l'appareil puis entre les appareils.

Le modèle connaît l'équité de la main, sa place dans sa range, la forme des deux ranges et la profondeur. Il ne sait donc pas tout : au-delà de quelques centaines de flops, en ajouter ne change plus rien de mesurable.

Mesuré sur 45 décisions réelles, tenues à l'écart de l'apprentissage, contre un calcul complet : la réponse rapide perd en moyenne 0,5 % du pot (0,7 % avec la première version du modèle), et un calcul complet allégé 0,3 %. L'incertitude est du même ordre que l'écart entre deux versions voisines. Une mesure antérieure sur 26 flops, plus flatteuse, ne s'est pas confirmée.

Le modèle livré (`data/instinct.bin`) n'a vu que des flops tirés au hasard : `atelier ecole <graine> <nombre> <relevé.csv>`, puis `atelier apprend data/instinct.bin <relevés…>`. Pour apprendre des flops de ses propres historiques : `INSTINCT=<savoir> atelier relit <historiques> <dossier> 0 1`, puis `atelier apprend`. Le résultat, en base 64 dans `tes-mains.json` (`{"z": "…"}`) à côté de la page, s'ajoute au modèle livré ; il n'a pas sa place dans le dépôt.

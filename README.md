# C-tes-paris

Deux jeux mobiles de machine à sous pour s'amuser, avec des pièces fictives et sans argent réel. Univers, personnages et dessins originaux. À ouvrir dans un navigateur.

## Ça mijote !

`ca-mijote/index.html` et ses images dans `ca-mijote/img` : la cuisine du chef Armand. Les symboles gagnants remplissent trois marmites en verre. Une fois l'une pleine, le chef ferme le couvercle et un second jeu commence : une grille vide de 5 × 3 où tombent des têtes du chef.

- 3 coups au départ ; chaque tête qui tombe remet les coups au maximum.
- Une colonne complète verse ses montants dans la cagnotte, libère ses cases et allume sa cloche. Les têtes restantes sont comptées à la fin.
- Les cinq cloches d'une grille allumées donnent le super jackpot, 1 000 fois la mise.
- Upsized (rouge) : deux grilles. Yummy (verte) : 4 coups. Spicy (violette) : des piments distribuent leur montant à toutes les têtes. Les effets s'additionnent quand plusieurs marmites sont servies ensemble.

L'accueil donne accès aux thèmes, à la boutique de pièces (gratuite, avec un délai) et aux coffres. Prix, délais et lots sont dans `TH`, `SHOP` et `CHEST`, au début du script d'affichage.

Les images sont des rendus 3D originaux, produits avec Blender (`pip install bpy scikit-image pillow`) par les scripts de `tools/rendu`.

Équilibre : `node tools/rtp-mijote.mjs 1000000`. Le retour moyen est d'environ 96 %.

## Pizz'Éruption

`index.html` : la pizzeria au pied du volcan.

Équilibre : `node tools/rtp.mjs 2000000`. Le retour moyen est d'environ 96 %.

## Réglages

Les probabilités et les gains sont en haut du bloc `<script id="engine">` de chaque jeu. Après un changement, relancer la simulation et corriger le pourcentage affiché dans les règles.

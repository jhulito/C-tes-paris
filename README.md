# C-tes-paris

Deux jeux mobiles de machine à sous pour s'amuser, avec des pièces fictives et sans argent réel. Univers, personnages et dessins originaux. À ouvrir dans un navigateur.

## Ça mijote !

`ca-mijote/index.html` et ses images dans `ca-mijote/img` : la cuisine du chef Armand. Les symboles gagnants remplissent quatre marmites en verre. Une fois l'une pleine, le chef ferme le couvercle et un second jeu commence : une grille vide de 5 × 3 où tombent des têtes du chef.

- 3 coups au départ ; chaque tête qui tombe remet les coups au maximum.
- Une colonne ou une rangée complète verse ses montants dans la cagnotte et libère ses cases. Les têtes restantes sont comptées à la fin.
- Double : deux grilles. Rab : 4 coups. Poivre : des moulins augmentent toutes les têtes. Crescendo : les lignes paient de ×2 à ×5. Les effets s'additionnent quand plusieurs marmites sont servies ensemble.

Les images sont des rendus 3D originaux, produits avec Blender (`pip install bpy scikit-image pillow`) par les scripts de `tools/rendu`.

Équilibre : `node tools/rtp-mijote.mjs 1000000`. Le retour moyen est d'environ 95 %.

## Pizz'Éruption

`index.html` : la pizzeria au pied du volcan.

Équilibre : `node tools/rtp.mjs 2000000`. Le retour moyen est d'environ 96 %.

## Réglages

Les probabilités et les gains sont en haut du bloc `<script id="engine">` de chaque jeu. Après un changement, relancer la simulation et corriger le pourcentage affiché dans les règles.

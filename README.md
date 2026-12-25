# C-tes-paris

Deux jeux mobiles de machine à sous pour s'amuser, avec des pièces fictives et sans argent réel. Univers, personnages et dessins originaux. À ouvrir dans un navigateur.

## Ça mijote !

`ca-mijote/index.html` et ses images dans `ca-mijote/img` : la cuisine du chef Armand. Les symboles gagnants remplissent quatre marmites en verre. Une fois pleine, le chef ferme le couvercle et la marmite lance son bonus.

Les images sont des rendus 3D originaux, produits avec Blender (`pip install bpy scikit-image pillow`) par les scripts de `tools/rendu`.

Équilibre : `node tools/rtp-mijote.mjs 1000000`. Le retour moyen est d'environ 95 %.

## Pizz'Éruption

`index.html` : la pizzeria au pied du volcan.

Équilibre : `node tools/rtp.mjs 2000000`. Le retour moyen est d'environ 96 %.

## Réglages

Les probabilités et les gains sont en haut du bloc `<script id="engine">` de chaque jeu. Après un changement, relancer la simulation et corriger le pourcentage affiché dans les règles.

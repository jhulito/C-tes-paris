# C-tes-paris

## Pizz'Éruption

Jeu mobile de machine à sous pour s'amuser, avec des pièces fictives et sans argent réel. Univers, personnage et dessins originaux.

- `index.html` : le jeu complet, à ouvrir dans un navigateur.
- `tools/rtp.mjs` : simule le moteur du jeu pour vérifier son équilibre (`node tools/rtp.mjs 2000000`). Le retour moyen visé est d'environ 96 %.

Les probabilités et les gains se règlent en haut du bloc `<script id="engine">`. Après un changement, relancer la simulation et corriger le pourcentage affiché dans les règles.

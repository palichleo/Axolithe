-- Format 20 (28/12/2026) : sans dossier choisi, Axolithe n'écrit librement que dans ses travaux (Léo). « Écrire sur tout
-- l'ordinateur », demandé une fois aux conversations sans projet et gardé pour toutes, est oublié : sans cela, rien ne changerait
-- chez qui l'a donné. Les autres accords, et ceux des projets qui ont un nom, restent.
DELETE FROM accords WHERE projet = 'inbox' AND genre = 'ecriture-partout';

-- Format 19 (27/12/2026) : hors d'un projet, le dossier où l'agent travaille est à chaque conversation. Une table à part : il se
-- choisit dans une conversation neuve, qui n'a pas encore de ligne. Dans un projet, il reste commun (`projets.workspace`).
CREATE TABLE dossiers (conversation TEXT PRIMARY KEY, chemin TEXT NOT NULL, choisi_le TEXT NOT NULL) STRICT, WITHOUT ROWID;

-- Celles d'avant gardent toutes le dossier qu'elles partageaient, à la corbeille aussi : rien ne change en silence.
INSERT INTO dossiers (conversation, chemin, choisi_le)
SELECT conversations.id, projets.workspace, conversations.modifie_le FROM conversations, projets
WHERE projets.id = 'inbox' AND trim(coalesce(projets.workspace, '')) <> ''
    AND conversations.projet = 'inbox' AND conversations.parent IS NULL;
UPDATE projets SET workspace = NULL WHERE id = 'inbox';

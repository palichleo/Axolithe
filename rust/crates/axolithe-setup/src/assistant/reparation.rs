//! Avec quel paquet réparer : le sien, ou celui d'une version plus récente, la seule que le canal ait encore.

use std::path::Path;

use axolithe_core::Annulation;

use super::Options;
use crate::canal;
use crate::source;
use crate::version::Version;

/// Ce qui répare la version `version`.
#[derive(Debug)]
pub enum Remede {
    /// Son propre paquet : ce qui manque se remet.
    Sien(source::SourcePaquet),
    /// Celui d'une version plus récente, la seule que le canal ait encore : elle prend sa place.
    PlusRecent(source::SourcePaquet),
}

/// Celui de cette version : donné, porté, posé à côté ; sinon le dernier du canal (téléchargé et vérifié dans le dossier
/// temporaire, `avancee` en octets).
pub async fn remede(
    options: &Options,
    version: &str,
    temporaire: &Path,
    mut avancee: impl FnMut(u64, u64),
) -> Option<Remede> {
    if let Some(locale) = source::locale(&options.installeur(), options.paquet.as_deref())
        && source::manifeste(&locale).is_ok_and(|m| m.version == version)
    {
        return Some(Remede::Sien(locale));
    }
    let (adresse, signature) = options.adresses();
    let annulation = Annulation::new();
    let lu = source::lire_canal((&adresse, &signature), &options.canal, &annulation, |_| {})
        .await
        .ok()?;
    let sorte = du_canal(&lu, version)?;
    let paquet = lu.paquet()?.clone();
    let vers = temporaire.join(source::nom_du_paquet(&lu.version));
    source::telecharger(&paquet, &vers, &annulation, |nouvelle| {
        if let source::Nouvelle::Avance(fait, total) = nouvelle {
            avancee(fait, total);
        }
    })
    .await
    .ok()?;
    Some(sorte(source::SourcePaquet::Fichier(vers)))
}

/// Ce que la version du canal est pour `version` ; rien si elle est plus ancienne.
fn du_canal(lu: &canal::Canal, version: &str) -> Option<fn(source::SourcePaquet) -> Remede> {
    let (publiee, posee) = (lu.version()?, Version::lire(version)?);
    match publiee.cmp(&posee) {
        std::cmp::Ordering::Equal => Some(Remede::Sien),
        std::cmp::Ordering::Greater => Some(Remede::PlusRecent),
        std::cmp::Ordering::Less => None,
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un antivirus retire un fichier alors qu'une version plus récente est sortie : le canal n'a plus qu'elle, elle répare.
    #[test]
    fn une_version_plus_recente_repare_celle_qui_n_est_plus_publiee() {
        let lu: canal::Canal = serde_json::from_value(serde_json::json!({
            "format": 1, "canal": "stable", "numero": 9, "version": "0.7.10", "paquets": []
        }))
        .unwrap();
        let sorte = |posee: &str| du_canal(&lu, posee).map(|remede| remede(source::SourcePaquet::Fichier("p".into())));
        assert!(matches!(sorte("0.7.10"), Some(Remede::Sien(_))));
        assert!(matches!(sorte("0.7.9"), Some(Remede::PlusRecent(_))));
        assert!(sorte("0.7.11").is_none(), "jamais en arrière");
    }
}

//! Une image lue par l'agent est montrée au modèle comme une image, non comme un fichier binaire (Agentix la
//! refusait : « Cannot read binary file »). Sa copie réduite est celle qu'Axolithe fait déjà pour une image jointe
//! (`axolithe_media::copie::copie_reduite` : 1024 pixels au plus, PNG ou JPEG, le plus léger) ; elle est donnée de
//! l'extérieur (`Images`), seulement quand le modèle voit les images.

use std::path::Path;

use axolithe_core::{Annulation, Probleme};
use futures_util::future::BoxFuture;

/// Ce qui fait d'un fichier image une adresse `data:` que le modèle voit.
pub trait Images: Send + Sync {
    fn copie<'a>(&'a self, chemin: &'a Path, annulation: &'a Annulation) -> BoxFuture<'a, Result<String, Probleme>>;
}

/// Ce qu'un site donne comme une image en a-t-il le début ? Aussi les AVIF, HEIC et icônes, courants sur le web. Sinon, rien n'en est
/// donné à FFmpeg, qui prendrait une liste de lecture pour ce qu'elle est.
pub(crate) fn est_une_image_du_web(debut: &[u8]) -> bool {
    let marque = debut.get(4..12).unwrap_or_default();
    est_une_image(debut)
        || [&b"ftypavif"[..], b"ftypavis", b"ftypheic", b"ftypheix", b"ftypmif1"].contains(&marque)
        || debut.starts_with(&[0, 0, 1, 0])
}

/// Le fichier commence-t-il comme une image (PNG, JPEG, GIF, WebP, BMP) ?
pub fn est_une_image(debut: &[u8]) -> bool {
    debut.starts_with(b"\x89PNG\r\n\x1a\n")
        || debut.starts_with(&[0xFF, 0xD8, 0xFF])
        || debut.starts_with(b"GIF87a")
        || debut.starts_with(b"GIF89a")
        || (debut.starts_with(b"RIFF") && debut.get(8..12) == Some(b"WEBP"))
        || debut.starts_with(b"BM")
}

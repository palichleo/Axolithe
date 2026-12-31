//! L'icône près de l'horloge : le logo sans tuile, ivoire sur une barre des tâches sombre, noir sur une claire ; il
//! suit le « mode Windows » de l'utilisateur. Sous Linux et Mac : l'ivoire. Chaque taille est calée sur les pixels
//! (`icons/horloge/`, faits par `rust/outils/icones.mjs`).

use axolithe_machine::icones;
use tauri::image::Image;
use tauri::{AppHandle, include_image};

pub(super) const ICONE: &str = "axolithe";

static SOMBRE: [Image<'static>; 6] = [
    include_image!("icons/horloge/barre-sombre-16.png"),
    include_image!("icons/horloge/barre-sombre-20.png"),
    include_image!("icons/horloge/barre-sombre-24.png"),
    include_image!("icons/horloge/barre-sombre-32.png"),
    include_image!("icons/horloge/barre-sombre-40.png"),
    include_image!("icons/horloge/barre-sombre-48.png"),
];
static CLAIRE: [Image<'static>; 6] = [
    include_image!("icons/horloge/barre-claire-16.png"),
    include_image!("icons/horloge/barre-claire-20.png"),
    include_image!("icons/horloge/barre-claire-24.png"),
    include_image!("icons/horloge/barre-claire-32.png"),
    include_image!("icons/horloge/barre-claire-40.png"),
    include_image!("icons/horloge/barre-claire-48.png"),
];

/// Le dessin pour une barre claire ou sombre, sur un écran à cette échelle (16 px à 100 %) : celui de cette taille,
/// sinon le suivant, que Windows réduit.
pub(super) fn dessin(claire: bool, echelle: f64) -> Image<'static> {
    let dessins = if claire { &CLAIRE } else { &SOMBRE };
    let voulu = (16.0 * echelle).round();
    dessins
        .iter()
        .find(|dessin| f64::from(dessin.width()) >= voulu)
        .unwrap_or(&dessins[dessins.len() - 1])
        .clone()
}

/// L'échelle de l'écran de la barre des tâches. Sous Linux et Mac, le système réduit lui-même : le plus grand.
fn echelle(app: &AppHandle) -> f64 {
    if !cfg!(windows) {
        return 3.0;
    }
    app.primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |ecran| ecran.scale_factor())
}

/// Le dessin de maintenant.
pub(super) fn dessin_du_moment(app: &AppHandle) -> Image<'static> {
    dessin(icones::barre_claire(), echelle(app))
}

/// L'icône posée suit ensuite le mode de la barre des tâches.
pub(super) fn suivre(app: &AppHandle) {
    let app = app.clone();
    icones::suivre_la_barre(move |claire| {
        if let Some(icone) = app.tray_by_id(ICONE)
            && let Err(erreur) = icone.set_icon(Some(dessin(claire, echelle(&app))))
        {
            tracing::warn!("l'icône près de l'horloge n'a pas changé de dessin : {erreur}");
        }
    });
}

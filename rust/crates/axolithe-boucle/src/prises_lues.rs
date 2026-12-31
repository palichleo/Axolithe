//! Les prises et les images jointes, lues pour la boucle : ce que la base fait seule, sans aucun moteur, avec ou sans le
//! Studio (`creations` : ce qui crée).

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use serde_json::Value;

use crate::creations::SansCreations;

/// Les prises et les pièces jointes du serveur.
pub trait PrisesLues: Send + Sync {
    /// Les prises rangées pour cet appel dans cette conversation, la plus ancienne d'abord.
    fn prises_de_l_appel<'a>(&'a self, conversation: &'a str, appel: &'a str) -> BoxFuture<'a, Vec<Value>>;
    /// Les résultats de créations de cette conversation arrivés pendant qu'une réponse s'y fait, `(appel, contenu)`, le
    /// plus récent en dernier : écrits à la fin de cette réponse, mais lus par le modèle dès maintenant.
    fn resultats_arrives(&self, _conversation: &str) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Les copies réduites d'une prise d'une session d'avant, refaites d'après ses fichiers (`remakeOutputCopy`).
    fn refaire_les_copies<'a>(&'a self, conversation: &'a str, id: &'a str) -> BoxFuture<'a, ()>;
    /// Les copies réduites des images que l'utilisateur a jointes, par nom de fichier, quand aucune page ne les donne : un tour
    /// lancé par le serveur.
    fn copies_jointes<'a>(
        &'a self,
        _conversation: &'a str,
        _messages: &'a [Value],
    ) -> BoxFuture<'a, serde_json::Map<String, Value>> {
        async { serde_json::Map::new() }.boxed()
    }
    /// Plusieurs prises sur une image, chacune sous son numéro (`contactSheet`) : `(« PRISE n », sa copie)`. Rien
    /// quand elle ne se dessine pas.
    fn planche(&self, prises: Vec<(String, String)>) -> BoxFuture<'_, Option<String>>;
}

/// Les essais qui n'ont aucune prise à lire.
impl PrisesLues for SansCreations {
    fn prises_de_l_appel<'a>(&'a self, _conversation: &'a str, _appel: &'a str) -> BoxFuture<'a, Vec<Value>> {
        async { Vec::new() }.boxed()
    }

    fn refaire_les_copies<'a>(&'a self, _conversation: &'a str, _id: &'a str) -> BoxFuture<'a, ()> {
        async {}.boxed()
    }

    fn planche(&self, _prises: Vec<(String, String)>) -> BoxFuture<'_, Option<String>> {
        async { None }.boxed()
    }
}

//! « Animer » une image : où elle est, et ce que la création en reçoit.

use serde_json::{Map, Value, json};

/// La conversation qui garde l'image, et l'image comme la création de la vidéo la nomme.
pub(super) struct Image {
    pub conversation: String,
    pub source: Value,
}

/// L'image `id` (sortie `rang`) d'une demande d'« Animer » dont la vidéo se crée dans `conversation`. Elle est là aussi,
/// sauf quand la demande nomme la sienne (`conversation` : une prise d'une autre conversation, ouverte depuis le
/// Studio, qui reste où il est). `None` : ce ne sont pas des identifiants.
pub(super) fn image_a_animer(demande: &Map<String, Value>, conversation: &str, id: &str, rang: usize) -> Option<Image> {
    let sienne = demande
        .get("conversation")
        .and_then(Value::as_str)
        .unwrap_or(conversation);
    if [conversation, sienne, id]
        .iter()
        .any(|un| !axolithe_store::js::est_uuid(un))
    {
        return None;
    }
    let mut source = Map::new();
    source.insert("output".into(), json!(id));
    if rang > 0 {
        source.insert("index".into(), json!(rang));
    }
    if sienne != conversation {
        source.insert("conversation".into(), json!(sienne));
    }
    Some(Image {
        conversation: sienne.to_string(),
        source: Value::Object(source),
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    const ICI: &str = "00000000-0000-4000-8000-00000000000a";
    const AILLEURS: &str = "00000000-0000-4000-8000-00000000000b";
    const PRISE: &str = "00000000-0000-4000-8000-000000000001";

    fn lue(demande: Value, rang: usize) -> Option<(String, Value)> {
        image_a_animer(demande.as_object().unwrap(), ICI, PRISE, rang).map(|image| (image.conversation, image.source))
    }

    #[test]
    fn une_image_d_une_autre_conversation_se_lit_la_et_la_video_se_cree_ici() {
        assert_eq!(lue(json!({}), 0), Some((ICI.into(), json!({ "output": PRISE }))));
        assert_eq!(
            lue(json!({ "conversation": AILLEURS }), 2),
            Some((
                AILLEURS.into(),
                json!({ "output": PRISE, "index": 2, "conversation": AILLEURS })
            ))
        );
        assert_eq!(
            lue(json!({ "conversation": ICI }), 0),
            Some((ICI.into(), json!({ "output": PRISE })))
        );
        assert_eq!(lue(json!({ "conversation": "ailleurs" }), 0), None);
    }
}

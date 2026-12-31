/**
 * Un modèle pris à la main devient le choix de l'utilisateur pour cet usage : dans le Chat, le Studio et la Bobine. Le serveur dit
 * lequel (`capabilities/chosen`) et comment le dire ; la page le montre, avec de quoi annuler.
 */
export function choixDuModele({ api, notice }) {
  const poser = async (chemin, corps) => (await api(chemin, corps)).json();
  /** `roles` : les entrées données (`start_image`…) ; `suite` : ce qui se relit après, choix gardé ou annulé. */
  return async function retenir({ verbe, roles = [], modele }, suite = () => {}) {
    const { usage, said, before = null } = await poser('capabilities/chosen', { verb: verbe, roles, model: modele });
    if (!said) return;
    suite();
    notice(said, {
      mot: 'Annuler',
      action: () => poser('capabilities/default', { usage, model: before }).then(suite, error => notice(error.message)),
    });
  };
}

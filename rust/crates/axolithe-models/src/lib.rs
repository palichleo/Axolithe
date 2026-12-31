//! Axolithe, les modèles : ce qui est sur le disque, ce que chaque fichier est, où le mettre.
//!
//! - `gguf` : les en-têtes des LLM (lib/gguf.mjs, lib/gguf-layout.mjs, l'en-tête de lib/llm-profiles.mjs).
//! - `fichiers` : ce qu'un fichier de modèle est, et quelle famille il sert (lib/model-files.mjs).
//! - `placement`, `moe`, `profils` : où vont les poids d'un LLM, ce que son architecture demande
//!   (lib/moe-placement.mjs, lib/llm-profiles.mjs).
//! - `faits` : ce que « Vos LLM » dit d'un LLM (lib/llm-facts.mjs).
//! - `conseil` : le LLM conseillé pour cette carte (lib/llm-advice.mjs).
//! - `accords` : les licences à conditions déjà acceptées, et le texte qui l'a été.
//! - `poids` : ce que pèse chaque version d'un modèle de création, et ce que l'effacer rend.
//! - `arbre`, `familles` : les dossiers d'un dossier de modèles, les familles (lib/model-tree.mjs, lib/families.mjs).
//! - `workflows` : les modes de création, leur vérification, leur travail et leur catalogue (lib/native-workflows.mjs).
//! - `effort` : la force de réflexion des modèles dont le gabarit lit `reasoning_effort`.
//! - `reglages` : les mots devinés et le tirage (température, top P, top K), réglés pour un LLM.
//! - `loras` : les LoRA de l'utilisateur, d'après la fiche d'une famille, et leurs moitiés.
//! - `loras_llm` : les LoRA ajoutés à un LLM, vérifiés par leur en-tête avant de l'ouvrir.
//! - `registre` : les fichiers des modèles d'une création, vérifiés par leur en-tête (lib/generation-assets.mjs).
//! - `reunis` : un modèle en plusieurs fichiers, ou livré en dossier entier, réuni en un seul.
//! - `rangement` : les noms qu'un fichier donne à ses poids, ramenés à ceux du moteur, et ce qu'une fiche en attend.
//! - `reseaux` : les agrandisseurs que le moteur lit par une bibliothèque, reconnus aux noms de leurs poids.
//! - `torchao` : le rangement des fichiers quantifiés par torchao, ramené à celui du moteur.
//! - `origine` : de quel original vient une version convertie.
//! - `pickle` : ce qu'un fichier `.pth` tient, lu sans rien exécuter.
//! - `noms` : le nom de chaque réglage tel que la page le montre (public/setting-names.mjs).
//! - `dossiers` : où chaque sorte de fichier est rangée (foldersOf de lib/generation-service.mjs).
//! - `sources` : runner/downloads.json et les licences (lib/model-license-list.mjs).
//! - `telechargements` : les fichiers des modèles livrés (lib/model-downloads.mjs).
//! - `bibliotheque` : « Vos LLM » (lib/models.mjs, lib/relocate.mjs).
//! - `besoin` : la mémoire qu'un modèle demande à ses cartes, comptée par son moteur.
//! - `leger` : ouvrir un modèle sans que l'ordinateur en garde une copie en mémoire vive.
//! - `propose` : le contexte plus petit à proposer quand celui réglé ralentit un modèle.
//! - `copies` : les copies de modèles des versions d'avant, qu'Axolithe n'ouvre plus.
//!
//! - `llama` : les builds officiels de llama.cpp, choisis, téléchargés, vérifiés, essayés (lib/llama-builds.mjs).
//! - `visual_cpp` : Microsoft Visual C++, dont les moteurs ont besoin, posé quand il manque.
//!
//! - `versions` : les versions d'un modèle, celle qui sert, et le workflow fait avec elle (lib/model-versions.mjs).
//!
//! Dépend d'`axolithe-core` et `axolithe-machine`.

pub mod accords;
pub mod arbre;
pub mod besoin;
pub mod bibliotheque;
pub mod conseil;
pub mod contexte;
pub mod conversion;
pub mod copies;
pub mod dossiers;
pub mod effort;
mod etroits;
pub mod faits;
pub mod familles;
pub mod fichiers;
pub mod gguf;
pub mod lab;
pub mod leger;
pub mod llama;
pub mod loras;
pub mod loras_llm;
pub mod moe;
pub mod noms;
pub mod origine;
pub mod pickle;
pub mod placement;
pub mod poids;
pub mod profils;
pub mod propose;
pub mod rangement;
pub mod registre;
pub mod reglages;
pub mod reseaux;
pub mod reunis;
pub mod sortie;
pub mod sources;
pub mod telechargements;
pub mod torchao;
pub mod versions;
pub mod visual_cpp;
pub mod workflows;

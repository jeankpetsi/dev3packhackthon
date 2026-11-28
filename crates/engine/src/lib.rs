//! Moteur d'analyse ProofNews. Les modules d'extraction et de recherche
//! sont isolés derrière `LlmClient` et `RechercheWeb`.

#[allow(dead_code)]
mod chain;
mod ingest;
mod llm;
mod pipeline;
mod search;

use llm::LlmClient;
use search::RechercheWeb;

pub use pipeline::{analyser_texte, extraire_et_rechercher, ErreurMoteur, PaquetPreuves};

pub async fn demarrer() {
    let llm = llm::depuis_env();
    let recherche = search::depuis_env();
    pipeline::run(llm.nom(), recherche.nom()).await;
}

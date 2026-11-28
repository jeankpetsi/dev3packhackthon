//! Rust. Processus worker `proofnews-engine`.
//! Node.js crée le job dans `analysis_jobs` puis n'intervient plus dans le traitement.
//! Ce binaire prend le verrou, enchaîne les modules et écrit le résultat.

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    // Les clés LLM, recherche et relayeur restent dans ce processus.
    proofnews_engine::demarrer().await;
}

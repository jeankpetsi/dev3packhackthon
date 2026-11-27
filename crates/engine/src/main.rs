//! Rust. Processus worker `proofnews-engine`.
//! Node.js crée le job dans `analysis_jobs` puis n'intervient plus dans le traitement.
//! Ce binaire prend le verrou, enchaîne les modules ci-dessous et écrit le résultat.

#[allow(dead_code)]
mod chain;
#[allow(dead_code)]
mod ingest;
#[allow(dead_code)]
mod llm;
mod pipeline;
#[allow(dead_code)]
mod search;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    // Les clés LLM, recherche et relayeur restent dans ce processus.
    pipeline::run().await;
}

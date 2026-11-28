//! Rust. Processus worker `proofnews-engine`.
//! Node.js crée le job dans `analysis_jobs` puis n'intervient plus dans le traitement.
//! Ce binaire prend le verrou, normalise le contenu (M3) et écrit le résultat.

#[allow(dead_code)]
mod chain;
mod db;
mod ingest;
#[allow(dead_code)]
mod llm;
mod pipeline;
#[allow(dead_code)]
mod search;
mod ssrf;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    pipeline::run().await;
}

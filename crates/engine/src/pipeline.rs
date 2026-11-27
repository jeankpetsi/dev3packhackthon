//! Rust. Enchaîne normalisation, extraction, recherche, règles et ancrage.
//! Les fonctions sont vides tant que le pipeline n'est pas branché à PostgreSQL.

use proofnews_canonical::analysis_hash;
use proofnews_verdict::VerdictCode;
use serde_json::json;

pub async fn run() {
    let _empreinte = analysis_hash(&json!({ "status": "pret" }));
    let _verdict = VerdictCode::V6;
    println!("proofnews-engine prêt. En attente de jobs analysis_jobs.");
}

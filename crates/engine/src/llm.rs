//! Rust. Client LLM : extraire, confronter, rédiger.
//! Aucun identifiant utilisateur ne part dans la requête. La clé API ne quitte pas ce module.

#[allow(dead_code)]
pub struct LlmClient {
    _http: reqwest::Client,
}

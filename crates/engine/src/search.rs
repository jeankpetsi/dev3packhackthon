//! Rust. Recherche documentaire et lecture des pages sources.
//! Le niveau N1–N4 vient de la table `trusted_domains`, jamais du modèle.

#[allow(dead_code)]
pub struct SearchClient {
    _http: reqwest::Client,
}

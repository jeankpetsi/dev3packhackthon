//! Rust. Normalisation des contenus (BF-006, BF-007, et plus tard BF-008 / BF-009).
//! La garde SSRF (adresses internes, schémas, redirections) s'écrit ici, pas dans l'API Node.

#[allow(dead_code)]
pub struct NormalizedText {
    pub texte: String,
    pub langue: Option<String>,
}

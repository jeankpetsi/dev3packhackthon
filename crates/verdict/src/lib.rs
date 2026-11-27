//! Rust. Règles de verdict RG-011 à RG-014 et score de confiance RG-013.
//! Seul le moteur (`crates/engine`) appelle cette caisse.
//! L'API Node valide le JSON avec Zod ; elle ne recalcule pas le verdict.

/// Codes V1 à V6. Le libellé affiché reste du côté de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerdictCode {
    V1,
    V2,
    V3,
    V4,
    V5,
    V6,
}

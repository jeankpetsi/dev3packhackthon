//! Rust. Règles de verdict RG-011 à RG-014 et score de confiance RG-013.
//! Seul le moteur (`crates/engine`) appelle cette caisse.
//! L'API Node valide le JSON avec Zod ; elle ne recalcule pas le verdict.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Codes V1 à V6. Le libellé affiché reste du côté de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VerdictCode {
    V1, // Soutenu
    V2, // Soutenu avec réserves
    V3, // Nuancé
    V4, // Contredit
    V5, // Contredit fermement
    V6, // Non vérifiable / insuffisant
}

impl std::fmt::Display for VerdictCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            VerdictCode::V1 => "V1",
            VerdictCode::V2 => "V2",
            VerdictCode::V3 => "V3",
            VerdictCode::V4 => "V4",
            VerdictCode::V5 => "V5",
            VerdictCode::V6 => "V6",
        };
        write!(f, "{}", s)
    }
}

impl VerdictCode {
    /// Libellé court pour l'interface
    pub fn label(&self) -> &'static str {
        match self {
            VerdictCode::V1 => "Soutenu",
            VerdictCode::V2 => "Soutenu avec réserves",
            VerdictCode::V3 => "Nuancé",
            VerdictCode::V4 => "Contredit",
            VerdictCode::V5 => "Contredit fermement",
            VerdictCode::V6 => "Non vérifiable",
        }
    }

    /// Couleur suggérée (pour info, jamais seule porteuse de sens)
    pub fn color_hint(&self) -> &'static str {
        match self {
            VerdictCode::V1 => "#16a34a", // green-600
            VerdictCode::V2 => "#84cc16", // lime-500
            VerdictCode::V3 => "#eab308", // yellow-500
            VerdictCode::V4 => "#f97316", // orange-500
            VerdictCode::V5 => "#dc2626", // red-600
            VerdictCode::V6 => "#6b7280", // gray-500
        }
    }
}

/// Relation preuve (RG-011, RG-012)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceRelation {
    Soutient,
    Contredit,
    Nuance,
    SansRapport,
    NonEvaluee,
}

/// Score de confiance (RG-013)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfidenceScore {
    pub value: u8,      // 0-100
    pub label: String,  // "Faible" | "Moyen" | "Élevé"
}

impl ConfidenceScore {
    pub fn new(value: u8) -> Self {
        let label = match value {
            0..=39 => "Faible",
            40..=69 => "Moyen",
            _ => "Élevé",
        };
        Self { value: value.min(100), label: label.to_string() }
    }
}

/// Résultat de verdict par affirmation ou global
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictResult {
    pub claim_id: Option<Uuid>,     // None = verdict global
    pub code: VerdictCode,
    pub explication: String,
    pub limites: Vec<String>,
}

/// Règle RG-011 : Relation source par source
/// Déjà gérée dans le moteur via LLM + validation d'extrait

/// Règle RG-012 : Extrait vérifié dans le texte source
/// Validation faite dans le moteur : rejet si extrait absent

/// Règle RG-013 : Score de confiance 0-100
/// Calculé dans le moteur via `compute_confidence`

/// Règle RG-014 : Verdict global par agrégation
/// V1 si toutes V1, V5 si toutes V5, sinon selon règles précises

/// Calcule le verdict global à partir des verdicts par affirmation (RG-014)
pub fn compute_global_verdict(claim_verdicts: &[VerdictCode]) -> VerdictCode {
    if claim_verdicts.is_empty() {
        return VerdictCode::V6;
    }

    // Toutes V1 -> V1
    if claim_verdicts.iter().all(|v| *v == VerdictCode::V1) {
        return VerdictCode::V1;
    }

    // Toutes V5 -> V5
    if claim_verdicts.iter().all(|v| *v == VerdictCode::V5) {
        return VerdictCode::V5;
    }

    // Au moins une V5 -> V5 (contredit fermement)
    if claim_verdicts.iter().any(|v| *v == VerdictCode::V5) {
        return VerdictCode::V5;
    }

    // Au moins une V4 et aucune V1/V2 -> V4
    if claim_verdicts.iter().any(|v| *v == VerdictCode::V4)
        && !claim_verdicts.iter().any(|v| matches!(v, VerdictCode::V1 | VerdictCode::V2)) {
        return VerdictCode::V4;
    }

    // Au moins une V1 ou V2 et aucune V4/V5 -> V2
    if claim_verdicts.iter().any(|v| matches!(v, VerdictCode::V1 | VerdictCode::V2))
        && !claim_verdicts.iter().any(|v| matches!(v, VerdictCode::V4 | VerdictCode::V5)) {
        return VerdictCode::V2;
    }

    // Mélange V1/V2 et V4 -> V3 (nuancé)
    if claim_verdicts.iter().any(|v| matches!(v, VerdictCode::V1 | VerdictCode::V2))
        && claim_verdicts.iter().any(|v| matches!(v, VerdictCode::V4)) {
        return VerdictCode::V3;
    }

    // Présence de V3 -> V3
    if claim_verdicts.iter().any(|v| *v == VerdictCode::V3) {
        return VerdictCode::V3;
    }

    // Défaut : V6
    VerdictCode::V6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_global_verdict_all_v1() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V1]), VerdictCode::V1);
    }

    #[test]
    fn test_compute_global_verdict_all_v5() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V5, VerdictCode::V5]), VerdictCode::V5);
    }

    #[test]
    fn test_compute_global_verdict_v5_dominates() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V5]), VerdictCode::V5);
    }

    #[test]
    fn test_compute_global_verdict_v4_no_v1() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V4, VerdictCode::V3]), VerdictCode::V4);
    }

    #[test]
    fn test_compute_global_verdict_v2_no_v4_v5() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V2]), VerdictCode::V2);
    }

    #[test]
    fn test_compute_global_verdict_mixed_v3() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V4]), VerdictCode::V3);
    }

    #[test]
    fn test_confidence_score() {
        let c = ConfidenceScore::new(25);
        assert_eq!(c.value, 25);
        assert_eq!(c.label, "Faible");

        let c = ConfidenceScore::new(50);
        assert_eq!(c.label, "Moyen");

        let c = ConfidenceScore::new(80);
        assert_eq!(c.label, "Élevé");

        let c = ConfidenceScore::new(150); // clamp à 100
        assert_eq!(c.value, 100);
    }
}
//! Module 6 — confrontation, verdict et confiance.
//!
//! BF-012 rejette un extrait absent du texte stocké.
//! BF-013 et BF-015 appliquent RG-010 à RG-014 hors du LLM : la proposition
//! du modèle est conservée seulement si elle est identique au code produit ici.
//!
//! Le classement « plus défavorable » (RG-012), non chiffré dans le cahier, est :
//! V5, V4, V3, V6, V2, V1. Une affirmation centrale V1/V2 et une autre V4/V5
//! divergent fortement : le verdict global devient V6.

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
        write!(f, "{s}")
    }
}

impl VerdictCode {
    /// Libellé court pour l'interface. La couleur ne porte jamais le sens seule.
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

    pub fn color_hint(&self) -> &'static str {
        match self {
            VerdictCode::V1 => "#16a34a",
            VerdictCode::V2 => "#84cc16",
            VerdictCode::V3 => "#eab308",
            VerdictCode::V4 => "#f97316",
            VerdictCode::V5 => "#dc2626",
            VerdictCode::V6 => "#6b7280",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reliability {
    N1,
    N2,
    N3,
    N4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Relation {
    Soutient,
    Contredit,
    /// Réserve ou imprécision, sans inversion du sens.
    Nuance,
    /// Éléments réels, mais contexte, date, lieu ou chiffre altérés (RG-011, V3).
    ContexteAltere,
    SansRapport,
    NonEvaluee,
}

pub type EvidenceRelation = Relation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfidenceLabel {
    Faible,
    Moyen,
    Eleve,
    /// BF-015 : le score ne s'affiche pas quand le verdict global est V6.
    SansObjet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingReason {
    OpinionOuPrevision,
    LangueNonSupportee,
    ServiceCritique,
    AucuneAffirmationVerifiable,
    AucuneSourceN1N2,
    SourcesInsuffisantes,
    ContradictionNonTranchee,
    ExtraitsNonVerifies,
}

impl MissingReason {
    pub fn message(self) -> &'static str {
        match self {
            Self::OpinionOuPrevision => "affirmation d'opinion ou de prévision",
            Self::LangueNonSupportee => "langue non prise en charge sans traduction fiable",
            Self::ServiceCritique => "échec partiel d'un service critique",
            Self::AucuneAffirmationVerifiable => "aucune affirmation vérifiable",
            Self::AucuneSourceN1N2 => "aucune source N1 ou N2 pertinente",
            Self::SourcesInsuffisantes => "moins de deux sources indépendantes N1 ou N2",
            Self::ContradictionNonTranchee => "sources N1 ou N2 contradictoires sans moyen de trancher",
            Self::ExtraitsNonVerifies => "extraits justificatifs absents du texte des sources",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Evidence {
    pub source_id: String,
    pub domain: String,
    /// Même valeur pour deux reprises d'une même dépêche (RG-010).
    pub dispatch_id: Option<String>,
    pub level: Reliability,
    pub relation: Relation,
    pub excerpt: String,
    pub source_text: String,
}

#[derive(Debug, Clone)]
pub struct ClaimInput {
    pub id: String,
    pub verifiable: bool,
    pub centrale: bool,
    pub opinion_or_prediction: bool,
    pub language_unsupported: bool,
    pub critical_service_failed: bool,
    pub evidences: Vec<Evidence>,
    pub llm_proposal: Option<VerdictCode>,
}

/// K et R sont fournis par l'appelant (couverture des éléments, fraîcheur).
/// En leur absence : K vaut 1 s'il reste une source retenue, sinon 0 ; R vaut 1.
#[derive(Debug, Clone)]
pub struct AnalysisInput {
    pub claims: Vec<ClaimInput>,
    pub indirect_media: bool,
    pub coverage: Option<f64>,
    pub freshness: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedEvidence {
    pub source_id: String,
    pub relation: Relation,
    pub accepted: bool,
}

#[derive(Debug, Clone)]
pub struct ClaimResult {
    pub id: String,
    pub centrale: bool,
    pub code: VerdictCode,
    pub llm_proposal: Option<VerdictCode>,
    pub diverged: bool,
    pub missing: Vec<MissingReason>,
    pub evidences: Vec<CheckedEvidence>,
}

#[derive(Debug, Clone)]
pub struct Confidence {
    pub raw_score: u8,
    pub label: ConfidenceLabel,
}

#[derive(Debug, Clone)]
pub struct AnalysisResult {
    pub claims: Vec<ClaimResult>,
    pub global: VerdictCode,
    pub confidence: Confidence,
    pub missing: Vec<MissingReason>,
}

/// BF-012 : l'extrait doit être présent tel quel dans le texte stocké.
pub fn excerpt_found(excerpt: &str, source_text: &str) -> bool {
    let excerpt = excerpt.trim();
    !excerpt.is_empty() && source_text.contains(excerpt)
}

pub fn evaluate(analysis: &AnalysisInput) -> AnalysisResult {
    let claims: Vec<ClaimResult> = analysis.claims.iter().map(evaluate_claim).collect();
    let global = global_verdict(&claims);
    let missing = global_missing(&claims, global);
    let confidence = confidence_for(analysis, &claims, global);
    AnalysisResult {
        claims,
        global,
        confidence,
        missing,
    }
}

fn evaluate_claim(claim: &ClaimInput) -> ClaimResult {
    let checked: Vec<CheckedEvidence> = claim
        .evidences
        .iter()
        .map(|evidence| {
            let accepted = acceptable(evidence);
            CheckedEvidence {
                source_id: evidence.source_id.clone(),
                relation: if accepted {
                    evidence.relation
                } else {
                    Relation::NonEvaluee
                },
                accepted,
            }
        })
        .collect();

    let (code, mut missing) = rule_verdict(claim, &checked);
    if checked.iter().any(|item| !item.accepted) && code == VerdictCode::V6 {
        missing.push(MissingReason::ExtraitsNonVerifies);
    }
    let diverged = claim.llm_proposal.is_some_and(|proposal| proposal != code);
    ClaimResult {
        id: claim.id.clone(),
        centrale: claim.centrale,
        code,
        llm_proposal: claim.llm_proposal,
        diverged,
        missing,
        evidences: checked,
    }
}

fn acceptable(evidence: &Evidence) -> bool {
    matches!(
        evidence.relation,
        Relation::Soutient | Relation::Contredit | Relation::Nuance | Relation::ContexteAltere
    ) && excerpt_found(&evidence.excerpt, &evidence.source_text)
}

fn rule_verdict(claim: &ClaimInput, checked: &[CheckedEvidence]) -> (VerdictCode, Vec<MissingReason>) {
    if claim.opinion_or_prediction || !claim.verifiable {
        return (VerdictCode::V6, vec![MissingReason::OpinionOuPrevision]);
    }
    if claim.language_unsupported {
        return (VerdictCode::V6, vec![MissingReason::LangueNonSupportee]);
    }
    if claim.critical_service_failed {
        return (VerdictCode::V6, vec![MissingReason::ServiceCritique]);
    }

    let groups = independent_groups(claim, checked);
    let n1n2 = groups.iter().filter(|group| group.n1_n2).collect::<Vec<_>>();
    let support = n1n2.iter().filter(|group| group.soutient && !group.contredit).count();
    let contradict = n1n2.iter().filter(|group| group.contredit).count();
    let nuance = n1n2.iter().filter(|group| group.nuance).count();
    let contexte = n1n2.iter().filter(|group| group.contexte).count();

    if contradict >= 2 && support == 0 && nuance == 0 && contexte == 0 {
        return (VerdictCode::V5, Vec::new());
    }
    if contradict >= 2 && support == 0 {
        return (VerdictCode::V4, Vec::new());
    }
    if contexte >= 1 && support >= 1 && contradict < 2 {
        return (VerdictCode::V3, Vec::new());
    }
    if support >= 1 && contradict >= 1 {
        return (VerdictCode::V6, vec![MissingReason::ContradictionNonTranchee]);
    }
    if support >= 2 && nuance == 0 {
        return (VerdictCode::V1, Vec::new());
    }
    if support >= 2 {
        return (VerdictCode::V2, Vec::new());
    }
    if n1n2.is_empty() {
        return (VerdictCode::V6, vec![MissingReason::AucuneSourceN1N2]);
    }
    (VerdictCode::V6, vec![MissingReason::SourcesInsuffisantes])
}

struct Group {
    n1_n2: bool,
    soutient: bool,
    contredit: bool,
    nuance: bool,
    contexte: bool,
    weight: f64,
}

fn independent_groups(claim: &ClaimInput, checked: &[CheckedEvidence]) -> Vec<Group> {
    let mut keys: Vec<String> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for (evidence, check) in claim.evidences.iter().zip(checked) {
        if !check.accepted {
            continue;
        }
        let key = evidence
            .dispatch_id
            .clone()
            .unwrap_or_else(|| evidence.domain.trim().to_lowercase());
        let group = if let Some(index) = keys.iter().position(|existing| existing == &key) {
            &mut groups[index]
        } else {
            keys.push(key);
            groups.push(Group {
                n1_n2: false,
                soutient: false,
                contredit: false,
                nuance: false,
                contexte: false,
                weight: 0.0,
            });
            groups.last_mut().expect("groupe inséré")
        };
        let weight = level_weight(evidence.level);
        if weight > group.weight {
            group.weight = weight;
        }
        if !is_n1_n2(evidence.level) {
            continue;
        }
        group.n1_n2 = true;
        match evidence.relation {
            Relation::Soutient => group.soutient = true,
            Relation::Contredit => group.contredit = true,
            Relation::Nuance => group.nuance = true,
            Relation::ContexteAltere => group.contexte = true,
            Relation::SansRapport | Relation::NonEvaluee => {}
        }
    }
    groups
}

fn is_n1_n2(level: Reliability) -> bool {
    matches!(level, Reliability::N1 | Reliability::N2)
}

fn level_weight(level: Reliability) -> f64 {
    match level {
        Reliability::N1 => 1.0,
        Reliability::N2 => 0.75,
        Reliability::N3 => 0.4,
        Reliability::N4 => 0.1,
    }
}

fn global_verdict(claims: &[ClaimResult]) -> VerdictCode {
    if claims.is_empty() {
        return VerdictCode::V6;
    }
    let scope = central_claims(claims);
    if scope.is_empty() {
        return VerdictCode::V6;
    }
    let codes: Vec<VerdictCode> = scope.iter().map(|claim| claim.code).collect();
    let support_side = codes.iter().any(|code| matches!(code, VerdictCode::V1 | VerdictCode::V2));
    let contradict_side = codes.iter().any(|code| matches!(code, VerdictCode::V4 | VerdictCode::V5));
    if support_side && contradict_side {
        return VerdictCode::V6;
    }
    codes
        .into_iter()
        .max_by_key(|code| unfavorability(*code))
        .unwrap_or(VerdictCode::V6)
}

fn central_claims(claims: &[ClaimResult]) -> Vec<&ClaimResult> {
    let marked: Vec<_> = claims.iter().filter(|claim| claim.centrale).collect();
    if marked.is_empty() {
        claims.iter().collect()
    } else {
        marked
    }
}

fn unfavorability(code: VerdictCode) -> u8 {
    match code {
        VerdictCode::V5 => 6,
        VerdictCode::V4 => 5,
        VerdictCode::V3 => 4,
        VerdictCode::V6 => 3,
        VerdictCode::V2 => 2,
        VerdictCode::V1 => 1,
    }
}

fn global_missing(claims: &[ClaimResult], global: VerdictCode) -> Vec<MissingReason> {
    if claims.is_empty() {
        return vec![MissingReason::AucuneAffirmationVerifiable];
    }
    if global != VerdictCode::V6 {
        return Vec::new();
    }
    let mut reasons: Vec<MissingReason> = central_claims(claims)
        .into_iter()
        .flat_map(|claim| claim.missing.iter().copied())
        .collect();
    if reasons.is_empty() {
        reasons.push(MissingReason::ContradictionNonTranchee);
    }
    reasons.sort_by_key(|reason| missing_rank(*reason));
    reasons.dedup();
    reasons
}

fn missing_rank(reason: MissingReason) -> u8 {
    match reason {
        MissingReason::OpinionOuPrevision => 0,
        MissingReason::LangueNonSupportee => 1,
        MissingReason::ServiceCritique => 2,
        MissingReason::AucuneAffirmationVerifiable => 3,
        MissingReason::AucuneSourceN1N2 => 4,
        MissingReason::SourcesInsuffisantes => 5,
        MissingReason::ContradictionNonTranchee => 6,
        MissingReason::ExtraitsNonVerifies => 7,
    }
}

fn confidence_for(analysis: &AnalysisInput, claims: &[ClaimResult], global: VerdictCode) -> Confidence {
    let scope_ids: Vec<&str> = central_claims(claims).iter().map(|claim| claim.id.as_str()).collect();
    let groups = merged_groups(analysis, &scope_ids);
    let usable = groups.len();
    let support = groups.iter().filter(|group| group.soutient && !group.contredit).count();
    let contradict = groups.iter().filter(|group| group.contredit).count();
    let agreement = if usable == 0 {
        0.0
    } else if contradict == 0 || support == 0 {
        1.0
    } else {
        support.max(contradict) as f64 / usable as f64
    };
    let reliability = if groups.is_empty() {
        0.0
    } else {
        groups.iter().map(|group| group.weight).sum::<f64>() / usable as f64
    };
    let coverage = analysis
        .coverage
        .unwrap_or(if usable > 0 { 1.0 } else { 0.0 })
        .clamp(0.0, 1.0);
    let freshness = analysis.freshness.unwrap_or(1.0).clamp(0.0, 1.0);
    let independence = (usable as f64 / 3.0).min(1.0);
    let mut score = 100.0
        * (0.35 * agreement + 0.25 * reliability + 0.20 * coverage + 0.10 * freshness + 0.10 * independence);
    if usable == 1 {
        score -= 20.0;
    }
    if support >= 1 && contradict >= 1 {
        score -= 15.0;
    }
    if analysis.indirect_media {
        score -= 10.0;
    }
    let raw_score = score.clamp(0.0, 100.0).round() as u8;
    let label = if global == VerdictCode::V6 {
        ConfidenceLabel::SansObjet
    } else if raw_score >= 70 {
        ConfidenceLabel::Eleve
    } else if raw_score >= 40 {
        ConfidenceLabel::Moyen
    } else {
        ConfidenceLabel::Faible
    };
    Confidence { raw_score, label }
}

fn merged_groups(analysis: &AnalysisInput, scope_ids: &[&str]) -> Vec<Group> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for claim in analysis.claims.iter().filter(|claim| scope_ids.contains(&claim.id.as_str())) {
        let evaluated = evaluate_claim(claim);
        for (evidence, check) in claim.evidences.iter().zip(&evaluated.evidences) {
            if !check.accepted {
                continue;
            }
            let key = evidence
                .dispatch_id
                .clone()
                .unwrap_or_else(|| evidence.domain.trim().to_lowercase());
            let group = if let Some(index) = order.iter().position(|existing| existing == &key) {
                &mut groups[index]
            } else {
                order.push(key);
                groups.push(Group {
                    n1_n2: false,
                    soutient: false,
                    contredit: false,
                    nuance: false,
                    contexte: false,
                    weight: 0.0,
                });
                groups.last_mut().expect("groupe inséré")
            };
            let weight = level_weight(evidence.level);
            if weight > group.weight {
                group.weight = weight;
            }
            if !is_n1_n2(evidence.level) {
                continue;
            }
            group.n1_n2 = true;
            match evidence.relation {
                Relation::Soutient => group.soutient = true,
                Relation::Contredit => group.contredit = true,
                Relation::Nuance => group.nuance = true,
                Relation::ContexteAltere => group.contexte = true,
                Relation::SansRapport | Relation::NonEvaluee => {}
            }
        }
    }
    groups
}

/// Score de confiance exposé au moteur. Le calcul détaillé reste `evaluate`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfidenceScore {
    pub value: u8,
    pub label: String,
}

impl ConfidenceScore {
    pub fn new(value: u8) -> Self {
        let value = value.min(100);
        let label = match value {
            0..=39 => "Faible",
            40..=69 => "Moyen",
            _ => "Élevé",
        };
        Self { value, label: label.to_string() }
    }
}

/// Verdict par affirmation (`claim_id` renseigné) ou verdict global (`claim_id` vide).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictResult {
    pub claim_id: Option<Uuid>,
    pub code: VerdictCode,
    pub explication: String,
    pub limites: Vec<String>,
}

/// Agrège des verdicts déjà tranchés. Même règle que `evaluate` : le plus défavorable,
/// et V6 si un V1/V2 coexiste avec un V4/V5.
pub fn compute_global_verdict(claim_verdicts: &[VerdictCode]) -> VerdictCode {
    if claim_verdicts.is_empty() {
        return VerdictCode::V6;
    }
    let support_side = claim_verdicts.iter().any(|code| matches!(code, VerdictCode::V1 | VerdictCode::V2));
    let contradict_side = claim_verdicts.iter().any(|code| matches!(code, VerdictCode::V4 | VerdictCode::V5));
    if support_side && contradict_side {
        return VerdictCode::V6;
    }
    claim_verdicts
        .iter()
        .copied()
        .max_by_key(|code| unfavorability(*code))
        .unwrap_or(VerdictCode::V6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(id: &str, domain: &str, level: Reliability, relation: Relation, text: &str) -> Evidence {
        Evidence {
            source_id: id.into(),
            domain: domain.into(),
            dispatch_id: None,
            level,
            relation,
            excerpt: text.into(),
            source_text: format!("Préambule. {text} Suite."),
        }
    }

    fn claim(id: &str, evidences: Vec<Evidence>) -> ClaimInput {
        ClaimInput {
            id: id.into(),
            verifiable: true,
            centrale: true,
            opinion_or_prediction: false,
            language_unsupported: false,
            critical_service_failed: false,
            evidences,
            llm_proposal: None,
        }
    }

    fn analysis(claims: Vec<ClaimInput>) -> AnalysisInput {
        AnalysisInput {
            claims,
            indirect_media: false,
            coverage: Some(1.0),
            freshness: Some(1.0),
        }
    }

    #[test]
    fn deux_sources_n1_qui_soutiennent_donnent_v1() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "le pont est ouvert"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "le pont est ouvert"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V1);
        assert_eq!(result.confidence.label, ConfidenceLabel::Eleve);
        assert!(result.claims[0].evidences.iter().all(|item| item.accepted));
    }

    #[test]
    fn une_nuance_avec_deux_soutiens_donne_v2() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "le chiffre est 12"),
                evidence("s2", "lemonde.fr", Reliability::N2, Relation::Soutient, "le chiffre est 12"),
                evidence("s3", "rfi.fr", Reliability::N2, Relation::Nuance, "le chiffre est arrondi"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V2);
    }

    #[test]
    fn meme_domaine_ne_compte_que_pour_une_source() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "fait confirmé"),
                evidence("s2", "afp.com", Reliability::N1, Relation::Soutient, "fait confirmé"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V6);
        assert_eq!(result.missing, vec![MissingReason::SourcesInsuffisantes]);
    }

    #[test]
    fn meme_depeche_ne_compte_que_pour_une_source() {
        let mut first = evidence("s1", "afp.com", Reliability::N1, Relation::Contredit, "le vote a échoué");
        let mut second = evidence("s2", "jeuneafrique.com", Reliability::N2, Relation::Contredit, "le vote a échoué");
        first.dispatch_id = Some("depeche-9".into());
        second.dispatch_id = Some("depeche-9".into());
        let result = evaluate(&analysis(vec![claim("a", vec![first, second])]));
        assert_eq!(result.global, VerdictCode::V6);
    }

    #[test]
    fn deux_contradictions_directes_donnent_v5() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Contredit, "aucun cas déclaré"),
                evidence("s2", "who.int", Reliability::N1, Relation::Contredit, "aucun cas déclaré"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V5);
    }

    #[test]
    fn contradiction_avec_nuance_donne_v4() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Contredit, "le ministre n'a pas signé"),
                evidence("s2", "reuters.com", Reliability::N2, Relation::Contredit, "le ministre n'a pas signé"),
                evidence("s3", "bbc.com", Reliability::N2, Relation::Nuance, "la signature reste en projet"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V4);
    }

    #[test]
    fn contexte_altere_avec_element_reel_donne_v3() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "la photo date de 2019"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::ContexteAltere, "la photo date de 2019"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V3);
    }

    #[test]
    fn extrait_absent_est_rejete() {
        let mut wrong = evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "phrase inventée");
        wrong.source_text = "Le texte stocké ne contient pas cette phrase.".into();
        let kept = evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "phrase présente");
        let result = evaluate(&analysis(vec![claim("a", vec![wrong, kept])]));
        assert!(!result.claims[0].evidences[0].accepted);
        assert_eq!(result.claims[0].evidences[0].relation, Relation::NonEvaluee);
        assert_eq!(result.global, VerdictCode::V6);
        assert!(result.missing.contains(&MissingReason::ExtraitsNonVerifies));
    }

    #[test]
    fn opinion_et_echec_de_service_donnent_v6() {
        let mut opinion = claim("a", vec![]);
        opinion.opinion_or_prediction = true;
        let opinion = evaluate(&analysis(vec![opinion]));
        assert_eq!(opinion.global, VerdictCode::V6);
        assert_eq!(opinion.confidence.label, ConfidenceLabel::SansObjet);

        let mut failed = claim("b", vec![evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "fait")]);
        failed.critical_service_failed = true;
        let failed = evaluate(&analysis(vec![failed]));
        assert_eq!(failed.missing, vec![MissingReason::ServiceCritique]);
    }

    #[test]
    fn sources_contradictoires_nombreuses_donnent_v6() {
        let result = evaluate(&analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "le budget augmente"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "le budget augmente"),
                evidence("s3", "who.int", Reliability::N1, Relation::Contredit, "le budget baisse"),
                evidence("s4", "banquemondiale.org", Reliability::N2, Relation::Contredit, "le budget baisse"),
            ],
        )]));
        assert_eq!(result.global, VerdictCode::V6);
        assert_eq!(result.missing, vec![MissingReason::ContradictionNonTranchee]);
    }

    #[test]
    fn les_regles_priment_sur_la_proposition_du_llm() {
        let mut input = claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Contredit, "l'annonce est fausse"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Contredit, "l'annonce est fausse"),
            ],
        );
        input.llm_proposal = Some(VerdictCode::V1);
        let result = evaluate(&analysis(vec![input]));
        assert_eq!(result.global, VerdictCode::V5);
        assert!(result.claims[0].diverged);
    }

    #[test]
    fn verdict_global_le_plus_defavorable_puis_divergence() {
        let aligned = evaluate(&analysis(vec![
            claim("a", vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "fait un"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "fait un"),
            ]),
            claim("b", vec![
                evidence("s3", "who.int", Reliability::N1, Relation::Soutient, "fait deux"),
                evidence("s4", "unesco.org", Reliability::N2, Relation::Nuance, "fait deux nuancé"),
                evidence("s5", "banquemondiale.org", Reliability::N1, Relation::Soutient, "fait deux confirmé"),
            ]),
        ]));
        assert_eq!(aligned.global, VerdictCode::V2);

        let split = evaluate(&analysis(vec![
            claim("a", vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "fait un"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "fait un"),
            ]),
            claim("b", vec![
                evidence("s3", "who.int", Reliability::N1, Relation::Contredit, "fait deux faux"),
                evidence("s4", "unesco.org", Reliability::N1, Relation::Contredit, "fait deux faux"),
            ]),
        ]));
        assert_eq!(split.global, VerdictCode::V6);
    }

    #[test]
    fn une_affirmation_non_centrale_ne_change_pas_le_global() {
        let mut side = claim(
            "b",
            vec![
                evidence("s3", "blog.test", Reliability::N4, Relation::Contredit, "rumeur"),
                evidence("s4", "forum.test", Reliability::N4, Relation::Contredit, "rumeur"),
            ],
        );
        side.centrale = false;
        let result = evaluate(&analysis(vec![
            claim(
                "a",
                vec![
                    evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "fait central"),
                    evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "fait central"),
                ],
            ),
            side,
        ]));
        assert_eq!(result.global, VerdictCode::V1);
    }

    #[test]
    fn penalites_de_confiance_source_unique_contradiction_et_media() {
        let mut single = analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "un seul appui"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "second appui"),
            ],
        )]);
        let base = evaluate(&single).confidence.raw_score;

        single.claims[0].evidences.pop();
        let one_source = evaluate(&single);
        assert_eq!(one_source.global, VerdictCode::V6);
        assert!(one_source.confidence.raw_score < base);

        let mut media = analysis(vec![claim(
            "a",
            vec![
                evidence("s1", "afp.com", Reliability::N1, Relation::Soutient, "image réelle"),
                evidence("s2", "reuters.com", Reliability::N1, Relation::Soutient, "image réelle"),
            ],
        )]);
        media.indirect_media = true;
        let with_media = evaluate(&media);
        assert_eq!(with_media.global, VerdictCode::V1);
        assert_eq!(with_media.confidence.raw_score, base.saturating_sub(10));
    }

    #[test]
    fn agregat_public_aligne_sur_les_regles() {
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V1]), VerdictCode::V1);
        assert_eq!(compute_global_verdict(&[VerdictCode::V5, VerdictCode::V5]), VerdictCode::V5);
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V2]), VerdictCode::V2);
        assert_eq!(compute_global_verdict(&[VerdictCode::V4, VerdictCode::V3]), VerdictCode::V4);
        assert_eq!(compute_global_verdict(&[VerdictCode::V1, VerdictCode::V5]), VerdictCode::V6);
        let score = ConfidenceScore::new(150);
        assert_eq!(score.value, 100);
        assert_eq!(score.label, "Élevé");
    }
}

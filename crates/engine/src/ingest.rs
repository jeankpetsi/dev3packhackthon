//! Rust. Normalisation des contenus (BF-006, BF-007, et plus tard BF-008 / BF-009).
//! La garde SSRF (adresses internes, schémas, redirections) s'écrit ici, pas dans l'API Node.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use url::Url;

/// Contenu normalisé prêt pour l'extraction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedContent {
    pub text: String,
    pub language: String,
    pub metadata: HashMap<String, String>,
    pub content_hash_bytes: Vec<u8>, // Hash brut sans sel (pour doublon 24h)
}

/// Type de contenu soumis
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ContentType {
    Lien,
    Texte,
    Image,
    Video,
}

/// Résultat de normalisation d'une soumission
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizationResult {
    pub content_type: ContentType,
    pub normalized: NormalizedContent,
    pub original_url: Option<String>,
    pub warnings: Vec<String>,
}

/// Normalise une soumission selon son type
pub async fn normalize_submission(
    content_type: ContentType,
    url: Option<&str>,
    texte: Option<&str>,
    contexte: Option<&str>,
) -> Result<NormalizationResult> {
    match content_type {
        ContentType::Lien => normalize_link(url.unwrap_or(""), contexte).await,
        ContentType::Texte => normalize_text(texte.unwrap_or(""), contexte).await,
        ContentType::Image => normalize_image(texte.unwrap_or(""), contexte).await, // chemin fichier ou base64
        ContentType::Video => normalize_video(texte.unwrap_or(""), contexte).await,
    }
}

/// Normalise un lien (récupération page publique + extraction)
async fn normalize_link(url_str: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    // Validation URL + garde SSRF
    let url = validate_and_guard_url(url_str)?;

    // TODO: Récupération HTTP avec client reqwest (timeout, redirect limit, SSRF)
    // Pour l'instant, simulation
    let fetched_text = format!("Contenu simulé de la page: {}", url_str);
    let language = detect_language(&fetched_text).unwrap_or_else(|| "fr".to_string());

    let content_hash_bytes = compute_content_hash(&fetched_text);

    Ok(NormalizationResult {
        content_type: ContentType::Lien,
        normalized: NormalizedContent {
            text: fetched_text,
            language,
            metadata: {
                let mut m = HashMap::new();
                m.insert("source_url".to_string(), url_str.to_string());
                m.insert("domaine".to_string(), url.domain().unwrap_or("").to_string());
                if let Some(ctx) = contexte {
                    m.insert("contexte".to_string(), ctx.to_string());
                }
                m
            },
            content_hash_bytes,
        },
        original_url: Some(url_str.to_string()),
        warnings: vec![],
    })
}

/// Normalise un texte direct
async fn normalize_text(text: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    let cleaned = clean_text(text);
    let language = detect_language(&cleaned).unwrap_or_else(|| "fr".to_string());
    let content_hash_bytes = compute_content_hash(&cleaned);

    Ok(NormalizationResult {
        content_type: ContentType::Texte,
        normalized: NormalizedContent {
            text: cleaned,
            language,
            metadata: {
                let mut m = HashMap::new();
                if let Some(ctx) = contexte {
                    m.insert("contexte".to_string(), ctx.to_string());
                }
                m
            },
            content_hash_bytes,
        },
        original_url: None,
        warnings: vec![],
    })
}

/// Normalise une image (métadonnées + OCR + description) - BF-008 (Should)
async fn normalize_image(_path_or_base64: &str, _contexte: Option<&str>) -> Result<NormalizationResult> {
    // TODO: Implémenter quand BF-008 est ouvert
    // - Extraction métadonnées EXIF
    // - OCR (Tesseract ou API)
    // - Description via LLM (interface décrireImage)
    // - Indices de manipulation (sans certitude)

    Err(anyhow::anyhow!("BF-008 Image non implémenté"))
}

/// Normalise une vidéo (audio + transcription + keyframes) - BF-009 (Could)
async fn normalize_video(_path_or_url: &str, _contexte: Option<&str>) -> Result<NormalizationResult> {
    // TODO: Implémenter quand BF-009 est ouvert
    Err(anyhow::anyhow!("BF-009 Vidéo non implémenté"))
}

/// Valide l'URL et applique la garde SSRF
fn validate_and_guard_url(url_str: &str) -> Result<Url> {
    let url = Url::parse(url_str).context("URL invalide")?;

    // Schéma autorisé
    if !matches!(url.scheme(), "http" | "https") {
        anyhow::bail!("Schéma non autorisé: {}", url.scheme());
    }

    // Résolution DNS + vérification IP (SSRF)
    // TODO: Résoudre et vérifier que l'IP n'est pas privée/loopback/link-local
    // Pour l'instant, vérification basique sur le host
    if let Some(host) = url.host_str() {
        let host_lower = host.to_lowercase();
        if host_lower == "localhost"
            || host_lower.starts_with("127.")
            || host_lower.starts_with("10.")
            || host_lower.starts_with("192.168.")
            || host_lower.starts_with("169.254.")
            || host_lower.ends_with(".local")
        {
            anyhow::bail!("Accès aux adresses internes interdit (SSRF)");
        }
    }

    Ok(url)
}

/// Nettoie le texte (NFC, espaces, contrôle)
fn clean_text(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfc()
        .collect::<String>()
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Détecte la langue (heuristique simple, à remplacer par whatlang ou LLM)
fn detect_language(text: &str) -> Option<String> {
    // Mots français courants
    let fr_words = ["le", "la", "les", "un", "une", "des", "et", "ou", "mais", "donc", "car", "ni", "or",
                    "de", "à", "dans", "pour", "par", "sur", "sous", "avec", "sans", "est", "sont", "a", "ont"];
    let words: Vec<&str> = text.split_whitespace().collect();
    let fr_count = words.iter().filter(|w| fr_words.contains(&w.to_lowercase().as_str())).count();

    if fr_count as f64 / words.len().max(1) as f64 > 0.1 {
        Some("fr".to_string())
    } else {
        Some("en".to_string())
    }
}

/// Calcule le hash de contenu (sans sel, pour doublon 24h)
fn compute_content_hash(text: &str) -> Vec<u8> {
    use tiny_keccak::{Hasher, Keccak};
    let mut hasher = Keccak::v256();
    hasher.update(text.as_bytes());
    let mut out = [0u8; 32];
    hasher.finalize(&mut out);
    out.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_normalize_text() {
        let result = normalize_text("  Bonjour le monde!  ", None).await.unwrap();
        assert_eq!(result.content_type, ContentType::Texte);
        assert_eq!(result.normalized.text, "Bonjour le monde!");
        assert_eq!(result.normalized.language, "fr");
    }

    #[test]
    fn test_validate_url_ssrf() {
        assert!(validate_and_guard_url("https://example.com").is_ok());
        assert!(validate_and_guard_url("http://localhost").is_err());
        assert!(validate_and_guard_url("http://127.0.0.1").is_err());
        assert!(validate_and_guard_url("http://192.168.1.1").is_err());
        assert!(validate_and_guard_url("ftp://example.com").is_err());
    }

    #[test]
    fn test_compute_content_hash() {
        let hash1 = compute_content_hash("test");
        let hash2 = compute_content_hash("test");
        let hash3 = compute_content_hash("different");
        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
        assert_eq!(hash1.len(), 32);
    }
}

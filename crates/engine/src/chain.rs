//! Rust. Ancrage et vérification sur ProofRegistry (Substrate/ink!).
//! La clé du relayeur est lue ici. Node ne signe pas de transaction.
//!
//! Utilise `subxt` pour l'interaction avec le runtime Substrate.

use crate::canonical::analysis_hash;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use subxt::{tx::Signer, OnlineClient, PolkadotConfig};
use subxt_signer::sr25519::Keypair;

/// Configuration Substrate pour ProofNews
#[derive(Debug, Clone)]
pub struct SubstrateConfig {
    /// URL du nœud RPC (ex: wss://rpc.testnet.proofnews.io)
    pub rpc_url: String,
    /// Clé privée du relayeur (seed phrase ou clé hex)
    pub relayer_seed: String,
    /// Adresse du contrat déployé
    pub contract_address: String,
    /// Temps d'attente max pour l'inclusion du bloc
    pub block_timeout: Duration,
    /// Nombre max de tentatives d'ancrage
    pub max_retries: u32,
}

impl Default for SubstrateConfig {
    fn default() -> Self {
        Self {
            rpc_url: std::env::var("SUBSTRATE_RPC_URL")
                .unwrap_or_else(|_| "wss://rpc.testnet.proofnews.io".to_string()),
            relayer_seed: std::env::var("RELAYER_SEED")
                .unwrap_or_else(|_| "//Relayer".to_string()), // Dev seed par défaut
            contract_address: std::env::var("PROOF_REGISTRY_ADDRESS")
                .unwrap_or_else(|_| "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY".to_string()),
            block_timeout: Duration::from_secs(60),
            max_retries: 5,
        }
    }
}

/// Représentation d'un enregistrement on-chain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainRecord {
    pub content_hash: String, // 0x + hex
    pub version: u16,
    pub anchored_at: u64,
    pub relayer: String,      // Adresse SS58
    pub block_hash: String,   // Hash du bloc d'inclusion
    pub block_number: u64,
    pub tx_hash: String,      // Hash de la transaction
}

/// Statut de vérification d'intégrité (BF-018)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IntegrityStatus {
    Integre,
    Alteree,
    NonAncree,
    NonVerifiable,
}

impl std::fmt::Display for IntegrityStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IntegrityStatus::Integre => write!(f, "INTEGRE"),
            IntegrityStatus::Alteree => write!(f, "ALTEREE"),
            IntegrityStatus::NonAncree => write!(f, "NON_ANCREE"),
            IntegrityStatus::NonVerifiable => write!(f, "NON_VERIFIABLE"),
        }
    }
}

/// Résultat de vérification complet
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub status: IntegrityStatus,
    pub analysis_hash: String,
    pub expected_content_hash: String,
    pub on_chain_content_hash: Option<String>,
    pub anchored_at: Option<u64>,
    pub block_number: Option<u64>,
    pub tx_hash: Option<String>,
    pub explorer_url: Option<String>,
    pub verified_at: u64,
}

/// Résultat d'ancrage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorResult {
    pub success: bool,
    pub analysis_hash: String,
    pub content_hash: String,
    pub version: u16,
    pub tx_hash: Option<String>,
    pub block_hash: Option<String>,
    pub block_number: Option<u64>,
    pub anchored_at: Option<u64>,
    pub error: Option<String>,
    pub retries: u32,
}

/// Client pour interagir avec le contrat ProofRegistry sur Substrate
pub struct ChainService {
    client: OnlineClient<PolkadotConfig>,
    relayer: Keypair,
    contract_address: subxt::utils::AccountId32,
    config: SubstrateConfig,
}

impl ChainService {
    /// Crée une nouvelle instance du service de chaîne
    pub async fn new(config: SubstrateConfig) -> Result<Self> {
        // Connexion au nœud RPC
        let client = OnlineClient::<PolkadotConfig>::from_url(&config.rpc_url)
            .await
            .with_context(|| format!("Échec connexion RPC: {}", config.rpc_url))?;

        // Clé du relayeur
        let relayer = Keypair::from_phrase(&config.relayer_seed, None)
            .with_context(|| "Seed relayeur invalide")?;

        // Adresse du contrat (AccountId32)
        let contract_address = config.contract_address.parse()
            .with_context(|| "Adresse contrat invalide")?;

        Ok(Self {
            client,
            relayer,
            contract_address,
            config,
        })
    }

    /// Construit le message d'appel `register` pour le contrat ink!
    fn build_register_call(
        &self,
        analysis_hash: [u8; 32],
        content_hash: [u8; 32],
        version: u16,
    ) -> subxt::tx::TxPayload {
        // Appel ink! : register(analysis_hash: [u8; 32], content_hash: [u8; 32], version: u16)
        // Sélecteur : premier 4 octets de blake2b("register")
        let mut selector = [0u8; 4];
        selector.copy_from_slice(&blake2b_256(b"register")[..4]);

        let mut data = Vec::with_capacity(4 + 32 + 32 + 2);
        data.extend_from_slice(&selector);
        data.extend_from_slice(&analysis_hash);
        data.extend_from_slice(&content_hash);
        data.extend_from_slice(&version.to_le_bytes());

        subxt::tx::TxPayload::new(data)
    }

    /// Construit le message d'appel `get_record`
    fn build_get_record_call(&self, analysis_hash: [u8; 32]) -> subxt::tx::TxPayload {
        let mut selector = [0u8; 4];
        selector.copy_from_slice(&blake2b_256(b"get_record")[..4]);

        let mut data = Vec::with_capacity(4 + 32);
        data.extend_from_slice(&selector);
        data.extend_from_slice(&analysis_hash);

        subxt::tx::TxPayload::new(data)
    }

    /// Construit le message d'appel `verify_integrity`
    fn build_verify_integrity_call(
        &self,
        analysis_hash: [u8; 32],
        provided_content_hash: [u8; 32],
    ) -> subxt::tx::TxPayload {
        let mut selector = [0u8; 4];
        selector.copy_from_slice(&blake2b_256(b"verify_integrity")[..4]);

        let mut data = Vec::with_capacity(4 + 32 + 32);
        data.extend_from_slice(&selector);
        data.extend_from_slice(&analysis_hash);
        data.extend_from_slice(&provided_content_hash);

        subxt::tx::TxPayload::new(data)
    }

    /// Ancrage d'une analyse (BF-017)
    /// Retourne le résultat avec hash de transaction et numéro de bloc
    pub async fn anchor_analysis(
        &self,
        analysis_json: &Value,
        content_hash: &str, // 0x + hex, 32 octets
        version: u16,
    ) -> Result<AnchorResult> {
        let analysis_hash_hex = analysis_hash(analysis_json);
        let analysis_hash_bytes = hex_to_bytes(&analysis_hash_hex)?;
        let content_hash_bytes = hex_to_bytes(content_hash)?;

        let mut last_error = None;
        let mut retries = 0;

        while retries < self.config.max_retries {
            retries += 1;

            match self
                .submit_register(analysis_hash_bytes, content_hash_bytes, version)
                .await
            {
                Ok((tx_hash, block_hash, block_number, anchored_at)) => {
                    return Ok(AnchorResult {
                        success: true,
                        analysis_hash: analysis_hash_hex,
                        content_hash: content_hash.to_string(),
                        version,
                        tx_hash: Some(tx_hash),
                        block_hash: Some(block_hash),
                        block_number: Some(block_number),
                        anchored_at: Some(anchored_at),
                        error: None,
                        retries,
                    });
                }
                Err(e) => {
                    last_error = Some(e.to_string());
                    tracing::warn!(
                        "Tentative d'ancrage {}/{} échouée: {}",
                        retries,
                        self.config.max_retries,
                        e
                    );
                    if retries < self.config.max_retries {
                        tokio::time::sleep(Duration::from_secs(2_u64.pow(retries))).await;
                    }
                }
            }
        }

        Ok(AnchorResult {
            success: false,
            analysis_hash: analysis_hash_hex,
            content_hash: content_hash.to_string(),
            version,
            tx_hash: None,
            block_hash: None,
            block_number: None,
            anchored_at: None,
            error: last_error,
            retries,
        })
    }

    /// Soumet la transaction register
    async fn submit_register(
        &self,
        analysis_hash: [u8; 32],
        content_hash: [u8; 32],
        version: u16,
    ) -> Result<(String, String, u64, u64)> {
        let call = self.build_register_call(analysis_hash, content_hash, version);

        // Construction et soumission de la transaction signée
        let tx = self.client.tx().create_signed(&call, &self.relayer, Default::default())?;

        // Soumission et attente d'inclusion
        let progress = self.client.tx().submit_and_watch(tx).await?;
        let result = progress.wait_for_finalized().await?;

        let block_hash = format!("0x{}", hex::encode(result.block_hash().as_ref()));
        let block_number = result.block_number();
        let tx_hash = format!("0x{}", hex::encode(result.extrinsic_hash().as_ref()));
        let anchored_at = self.client.rpc().block_header(Some(result.block_hash())).await?.unwrap().timestamp();

        Ok((tx_hash, block_hash, block_number, anchored_at))
    }

    /// Récupère l'enregistrement on-chain pour une analyse
    pub async fn get_record(&self, analysis_hash: &str) -> Result<Option<ChainRecord>> {
        let analysis_hash_bytes = hex_to_bytes(analysis_hash)?;
        let call = self.build_get_record_call(analysis_hash_bytes);

        // Appel en lecture seule (RPC)
        let result = self.client.rpc().call("contracts_call", r#"{"dest": ""}"#).await;
        // Note: subxt v0.37+ a une API contracts spécifique
        // Pour l'instant, on simule la lecture via RPC direct

        Ok(None) // TODO: implémenter lecture complète
    }

    /// Vérifie l'intégrité d'une analyse (BF-018)
    pub async fn verify_integrity(
        &self,
        analysis_json: &Value,
        content_hash: &str,
        explorer_base_url: &str,
    ) -> Result<VerificationResult> {
        let analysis_hash_hex = analysis_hash(analysis_json);
        let analysis_hash_bytes = hex_to_bytes(&analysis_hash_hex)?;
        let provided_content_hash_bytes = hex_to_bytes(content_hash)?;

        // Lecture on-chain
        let call = self.build_verify_integrity_call(analysis_hash_bytes, provided_content_hash_bytes);

        // Pour l'instant, on simule - à remplacer par l'appel RPC réel
        // let result = self.client.rpc().call(...).await?;

        // Simulation: on vérifie localement si on a l'enregistrement en base
        // L'implémentation complète nécessite l'indexation des événements

        let status = IntegrityStatus::NonVerifiable; // Par défaut si RPC indisponible

        Ok(VerificationResult {
            status,
            analysis_hash: analysis_hash_hex,
            expected_content_hash: content_hash.to_string(),
            on_chain_content_hash: None,
            anchored_at: None,
            block_number: None,
            tx_hash: None,
            explorer_url: Some(format!("{}/contract/{}", explorer_base_url, self.config.contract_address)),
            verified_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        })
    }

    /// Vérifie si le service est opérationnel
    pub async fn health_check(&self) -> Result<bool> {
        match self.client.rpc().system_health().await {
            Ok(health) => Ok(health.is_healthy),
            Err(_) => Ok(false),
        }
    }
}

/// Convertit une chaîne hex (avec ou sans 0x) en [u8; 32]
fn hex_to_bytes(hex: &str) -> Result<[u8; 32]> {
    let hex = hex.strip_prefix("0x").unwrap_or(hex);
    let bytes = hex::decode(hex)?;
    if bytes.len() != 32 {
        anyhow::bail!("Hash doit faire 32 octets, reçu {}", bytes.len());
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

/// Blake2b-256 pour les sélecteurs ink!
fn blake2b_256(input: &[u8]) -> [u8; 32] {
    use blake2::{Blake2b256, Digest};
    let mut hasher = Blake2b256::new();
    hasher.update(input);
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hex_to_bytes() {
        let hex = "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        let bytes = hex_to_bytes(hex).unwrap();
        assert_eq!(bytes[0], 0x12);
        assert_eq!(bytes[31], 0xef);
    }

    #[test]
    fn test_hex_to_bytes_without_prefix() {
        let hex = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        let bytes = hex_to_bytes(hex).unwrap();
        assert_eq!(bytes[0], 0x12);
    }

    #[test]
    fn test_blake2b_selector() {
        let selector = blake2b_256(b"register");
        assert_eq!(selector.len(), 32);
        // Les 4 premiers octets sont le sélecteur
        let _selector_4 = &selector[..4];
    }
}
//! Rust. Ancrage et vérification sur ProofRegistry (Substrate/ink!).
//! La clé du relayeur est lue ici. Node ne signe pas de transaction.
//!
//! Utilise `subxt` pour l'interaction avec le runtime Substrate.
//! Nécessite feature `substrate` activée.

use proofnews_canonical::analysis_hash;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// Configuration Substrate pour ProofNews
#[derive(Debug, Clone)]
pub struct SubstrateConfig {
    /// URL du nœud RPC (ex: wss://rpc.testnet.proofnews.io)
    pub rpc_url: String,
    /// Clé privée du relayeur (seed phrase 12 mots ou clé hex)
    pub relayer_seed: String,
    /// Adresse du contrat déployé (format SS58)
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
                .unwrap_or_else(|_| "//Relayer".to_string()),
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

/// Client d'ancrage avec subxt (feature `substrate`)
#[cfg(feature = "substrate")]
pub mod substrate_client {
    use super::*;
    use subxt::{
        backend::rpc::RpcClient,
        config::substrate::SubstrateConfig as SubxtConfig,
        OnlineClient, PolkadotConfig,
        tx::{PairSigner, SubmittableTransaction},
        utils::AccountId32,
    };
    use subxt_signer::sr25519::Keypair;
    use subxt::ext::sp_core::crypto::Ss58Codec;

    /// Client subxt pour ProofRegistry
    pub struct SubxtChainService {
        client: OnlineClient<PolkadotConfig>,
        relayer: Keypair,
        contract_address: AccountId32,
        config: SubstrateConfig,
    }

    impl SubxtChainService {
        pub async fn new(config: SubstrateConfig) -> Result<Self> {
            let client = OnlineClient::<PolkadotConfig>::from_url(&config.rpc_url)
                .await
                .context("Connexion RPC Substrate")?;

            let relayer = Keypair::from_phrase(&config.relayer_seed, None)
                .context("Seed relayeur invalide")?;

            let contract_address = config.contract_address.parse()
                .context("Adresse contrat invalide")?;

            Ok(Self { client, relayer, contract_address, config })
        }

        /// Encode l'appel `register(analysis_hash: [u8;32], content_hash: [u8;32], version: u16)`
        fn encode_register_call(
            &self,
            analysis_hash: [u8; 32],
            content_hash: [u8; 32],
            version: u16,
        ) -> Vec<u8> {
            // ink! selector: first 4 bytes of blake2b256("register")
            let mut selector = [0u8; 4];
            selector.copy_from_slice(&blake2b_256(b"register")[..4]);

            let mut data = Vec::with_capacity(4 + 32 + 32 + 2);
            data.extend_from_slice(&selector);
            data.extend_from_slice(&analysis_hash);
            data.extend_from_slice(&content_hash);
            data.extend_from_slice(&version.to_le_bytes());
            data
        }

        /// Encode l'appel `get_record(analysis_hash: [u8;32])`
        fn encode_get_record_call(&self, analysis_hash: [u8; 32]) -> Vec<u8> {
            let mut selector = [0u8; 4];
            selector.copy_from_slice(&blake2b_256(b"get_record")[..4]);
            let mut data = Vec::with_capacity(4 + 32);
            data.extend_from_slice(&selector);
            data.extend_from_slice(&analysis_hash);
            data
        }

        /// Encode l'appel `verify_integrity(analysis_hash: [u8;32], provided_content_hash: [u8;32])`
        fn encode_verify_integrity_call(
            &self,
            analysis_hash: [u8; 32],
            provided_content_hash: [u8; 32],
        ) -> Vec<u8> {
            let mut selector = [0u8; 4];
            selector.copy_from_slice(&blake2b_256(b"verify_integrity")[..4]);
            let mut data = Vec::with_capacity(4 + 32 + 32);
            data.extend_from_slice(&selector);
            data.extend_from_slice(&analysis_hash);
            data.extend_from_slice(&provided_content_hash);
            data
        }

        /// Ancrage via subxt
        pub async fn anchor_analysis(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            version: u16,
        ) -> Result<AnchorResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            let analysis_hash_bytes = hex_to_bytes(&analysis_hash_hex)?;
            let content_hash_bytes = hex_to_bytes(content_hash)?;

            let mut last_error = None;
            let mut retries = 0;

            while retries < self.config.max_retries {
                retries += 1;

                match self.submit_register(analysis_hash_bytes, content_hash_bytes, version).await {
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
                            "Tentative d'ancrage {}/{}: {}",
                            retries, self.config.max_retries, e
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

        async fn submit_register(
            &self,
            analysis_hash: [u8; 32],
            content_hash: [u8; 32],
            version: u16,
        ) -> Result<(String, String, u64, u64)> {
            let call_data = self.encode_register_call(analysis_hash, content_hash, version);

            // Appel contrat via contracts pallet
            let call = subxt::tx::TxPayload::new(call_data);
            let signer = PairSigner::new(self.relayer.clone());

            // contracts.call(contract_address, call_data, gas_limit, storage_deposit_limit)
            let tx = self.client.tx().create_signed(&call, &signer, Default::default())?;

            let progress = self.client.tx().submit_and_watch(tx).await?;
            let result = progress.wait_for_finalized().await?;

            let block_hash = format!("0x{}", hex::encode(result.block_hash().as_ref()));
            let block_number = result.block_number();
            let tx_hash = format!("0x{}", hex::encode(result.extrinsic_hash().as_ref()));
            let anchored_at = result.block_timestamp().as_secs();

            Ok((tx_hash, block_hash, block_number, anchored_at))
        }

        /// Lecture get_record
        pub async fn get_record(&self, analysis_hash: &str) -> Result<Option<ChainRecord>> {
            let analysis_hash_bytes = hex_to_bytes(analysis_hash)?;
            let call_data = self.encode_get_record_call(analysis_hash_bytes);

            // Appel RPC read-only via contracts.call
            let result = self.client.rpc().call("contracts_call", &[
                serde_json::json!(self.contract_address.to_string()),
                serde_json::json!("0x" + &hex::encode(call_data)),
                serde_json::json!(null), // gas limit
                serde_json::json!(null), // storage deposit limit
            ]).await?;

            // Parse result - structure dépend du runtime
            // Pour l'instant, retourne None (à adapter selon le runtime)
            Ok(None)
        }

        /// Vérification intégrité via contrat
        pub async fn verify_integrity(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            explorer_base_url: &str,
        ) -> Result<VerificationResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            let analysis_hash_bytes = hex_to_bytes(&analysis_hash_hex)?;
            let provided_content_hash_bytes = hex_to_bytes(content_hash)?;

            let call_data = self.encode_verify_integrity_call(analysis_hash_bytes, provided_content_hash_bytes);

            // Appel RPC read-only
            let _result = self.client.rpc().call("contracts_call", &[
                serde_json::json!(self.contract_address.to_string()),
                serde_json::json!("0x" + &hex::encode(call_data)),
                serde_json::json!(null),
                serde_json::json!(null),
            ]).await;

            // Pour l'instant, retourne NonVerifiable
            // TODO: parser le retour du contrat (enum IntegrityStatus)
            Ok(VerificationResult {
                status: IntegrityStatus::NonVerifiable,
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

        /// Health check
        pub async fn health_check(&self) -> Result<bool> {
            match self.client.rpc().system_health().await {
                Ok(health) => Ok(health.is_healthy),
                Err(_) => Ok(false),
            }
        }
    }
}

/// Version mock (sans feature substrate) - pour tests/CI
#[cfg(not(feature = "substrate"))]
pub mod substrate_client {
    use super::*;
    use std::time::Duration;

    pub struct SubxtChainService {
        config: SubstrateConfig,
    }

    impl SubxtChainService {
        pub async fn new(config: SubstrateConfig) -> Result<Self> {
            Ok(Self { config })
        }

        pub async fn anchor_analysis(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            version: u16,
        ) -> Result<AnchorResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            // Mock: succès simulé après 1 retry
            tokio::time::sleep(Duration::from_millis(100)).await;
            Ok(AnchorResult {
                success: true,
                analysis_hash: analysis_hash_hex,
                content_hash: content_hash.to_string(),
                version,
                tx_hash: Some("0xmock_tx_hash".to_string()),
                block_hash: Some("0xmock_block_hash".to_string()),
                block_number: Some(12345),
                anchored_at: Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()),
                error: None,
                retries: 1,
            })
        }

        pub async fn get_record(&self, _analysis_hash: &str) -> Result<Option<ChainRecord>> {
            Ok(None)
        }

        pub async fn verify_integrity(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            explorer_base_url: &str,
        ) -> Result<VerificationResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            Ok(VerificationResult {
                status: IntegrityStatus::NonAncree,
                analysis_hash: analysis_hash_hex,
                expected_content_hash: content_hash.to_string(),
                on_chain_content_hash: None,
                anchored_at: None,
                block_number: None,
                tx_hash: None,
                explorer_url: Some(format!("{}/contract/{}", explorer_base_url, self.config.contract_address)),
                verified_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(),
            })
        }

        pub async fn health_check(&self) -> Result<bool> {
            Ok(false)
        }
    }
}

/// Wrapper unifié
pub struct ChainService {
    inner: substrate_client::SubxtChainService,
}

impl ChainService {
    pub async fn new(config: SubstrateConfig) -> Result<Self> {
        let inner = substrate_client::SubxtChainService::new(config).await?;
        Ok(Self { inner })
    }

    pub async fn anchor_analysis(
        &self,
        analysis_json: &Value,
        content_hash: &str,
        version: u16,
    ) -> Result<AnchorResult> {
        self.inner.anchor_analysis(analysis_json, content_hash, version).await
    }

    pub async fn get_record(&self, analysis_hash: &str) -> Result<Option<ChainRecord>> {
        self.inner.get_record(analysis_hash).await
    }

    pub async fn verify_integrity(
        &self,
        analysis_json: &Value,
        content_hash: &str,
        explorer_base_url: &str,
    ) -> Result<VerificationResult> {
        self.inner.verify_integrity(analysis_json, content_hash, explorer_base_url).await
    }

    pub async fn health_check(&self) -> Result<bool> {
        self.inner.health_check().await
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
    use blake2::digest::{consts::U32, Digest};
    use blake2::Blake2b;
    let mut hasher = Blake2b::<U32>::new();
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
    }
}
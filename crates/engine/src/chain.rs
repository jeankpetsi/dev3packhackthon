//! Rust. Ancrage et vérification sur Solana (programme Anchor `proof-registry`).
//! La clé du relayeur est lue ici. Node ne signe pas de transaction.
//!
//! Feature `solana` : vrai client RPC. Sans la feature : version mock (tests/CI).

use anyhow::Result;
use proofnews_canonical::analysis_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Configuration de la chaîne (lue dans l'environnement).
#[derive(Debug, Clone)]
pub struct ChainConfig {
    /// URL du RPC Solana (ex: https://api.devnet.solana.com)
    pub rpc_url: String,
    /// Clé privée du relayeur : tableau JSON d'octets (format solana-keygen) ou base58
    pub relayer_key: String,
    /// ID du programme Anchor déployé
    pub program_id: String,
    /// devnet | testnet | mainnet-beta (sert aux liens d'explorateur)
    pub cluster: String,
    /// Nombre max de tentatives d'ancrage
    pub max_retries: u32,
}

/// Alias transitoire pour ne pas toucher au pipeline. À supprimer quand tu renommes
/// `SubstrateConfig` en `ChainConfig` dans le pipeline.
pub type SubstrateConfig = ChainConfig;

impl Default for ChainConfig {
    fn default() -> Self {
        Self {
            rpc_url: std::env::var("RPC_URL")
                .unwrap_or_else(|_| "https://api.devnet.solana.com".to_string()),
            relayer_key: std::env::var("RELAYER_PRIVATE_KEY").unwrap_or_default(),
            program_id: std::env::var("CONTRACT_ADDRESS").unwrap_or_default(),
            cluster: std::env::var("SOLANA_CLUSTER").unwrap_or_else(|_| "devnet".to_string()),
            max_retries: 5,
        }
    }
}

/// Représentation d'un enregistrement on-chain.
/// Le compte on-chain ne contient ni tx_hash ni bloc : ces champs restent vides ici,
/// ils vivent dans la table `chain_txs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainRecord {
    pub content_hash: String, // 0x + hex
    pub version: u16,
    pub anchored_at: u64,
    pub relayer: String,    // Adresse base58
    pub block_hash: String, // non applicable sur Solana (vide)
    pub block_number: u64,  // non lu ici (0)
    pub tx_hash: String,    // non lu ici (vide)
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
    pub tx_hash: Option<String>, // signature de transaction Solana (base58)
    pub block_hash: Option<String>,
    pub block_number: Option<u64>, // slot Solana
    pub anchored_at: Option<u64>,
    pub error: Option<String>,
    pub retries: u32,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Client réel (feature `solana`)
#[cfg(feature = "solana")]
mod backend {
    use super::*;
    use anyhow::Context;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use solana_sdk::{
        commitment_config::CommitmentConfig,
        hash::hashv,
        instruction::{AccountMeta, Instruction},
        pubkey::Pubkey,
        signature::{Keypair, Signer},
        system_program,
        transaction::Transaction,
    };
    use std::str::FromStr;
    use std::time::Duration;

    pub struct ChainBackend {
        rpc: RpcClient,
        relayer: Keypair,
        program_id: Pubkey,
        config: ChainConfig,
    }

    fn parse_keypair(raw: &str) -> Result<Keypair> {
        let raw = raw.trim();
        if raw.is_empty() {
            anyhow::bail!("RELAYER_PRIVATE_KEY est vide");
        }
        let bytes: Vec<u8> = if raw.starts_with('[') {
            serde_json::from_str(raw).context("RELAYER_PRIVATE_KEY : JSON invalide")?
        } else {
            bs58::decode(raw)
                .into_vec()
                .context("RELAYER_PRIVATE_KEY : base58 invalide")?
        };
        #[allow(deprecated)]
        Keypair::from_bytes(&bytes).map_err(|e| anyhow::anyhow!("clé relayeur invalide : {e}"))
    }

    impl ChainBackend {
        pub async fn new(config: ChainConfig) -> Result<Self> {
            let rpc = RpcClient::new_with_commitment(
                config.rpc_url.clone(),
                CommitmentConfig::confirmed(),
            );
            let relayer = parse_keypair(&config.relayer_key)?;
            let program_id = Pubkey::from_str(&config.program_id)
                .context("CONTRACT_ADDRESS (ID du programme) invalide ou vide")?;
            Ok(Self { rpc, relayer, program_id, config })
        }

        fn record_pda(&self, analysis_hash: &[u8; 32]) -> Pubkey {
            Pubkey::find_program_address(&[&b"proof"[..], &analysis_hash[..]], &self.program_id).0
        }

        /// Instruction `register(analysis_hash, content_hash, version)` du programme Anchor.
        fn register_ix(
            &self,
            pda: Pubkey,
            analysis_hash: [u8; 32],
            content_hash: [u8; 32],
            version: u16,
        ) -> Instruction {
            // Discriminant Anchor = 8 premiers octets de sha256("global:register")
            let disc = hashv(&[b"global:register"]).to_bytes();
            let mut data = Vec::with_capacity(8 + 32 + 32 + 2);
            data.extend_from_slice(&disc[..8]);
            data.extend_from_slice(&analysis_hash);
            data.extend_from_slice(&content_hash);
            data.extend_from_slice(&version.to_le_bytes());
            Instruction {
                program_id: self.program_id,
                accounts: vec![
                    AccountMeta::new(pda, false),
                    AccountMeta::new(self.relayer.pubkey(), true),
                    AccountMeta::new_readonly(system_program::ID, false),
                ],
                data,
            }
        }

        /// Lit le compte PDA et décode ses octets (après les 8 octets de discriminant).
        async fn read_record(&self, analysis_hash: &[u8; 32]) -> Result<Option<ChainRecord>> {
            let pda = self.record_pda(analysis_hash);
            let resp = self
                .rpc
                .get_account_with_commitment(&pda, CommitmentConfig::confirmed())
                .await?;
            let Some(account) = resp.value else {
                return Ok(None);
            };
            let d = &account.data;
            if d.len() < 115 {
                anyhow::bail!("compte de preuve trop court ({} octets)", d.len());
            }
            let content_hash = format!("0x{}", hex::encode(&d[40..72]));
            let version = u16::from_le_bytes([d[72], d[73]]);
            let mut relayer = [0u8; 32];
            relayer.copy_from_slice(&d[74..106]);
            let anchored_at = i64::from_le_bytes(<[u8; 8]>::try_from(&d[106..114])?);
            Ok(Some(ChainRecord {
                content_hash,
                version,
                anchored_at: anchored_at.max(0) as u64,
                relayer: Pubkey::new_from_array(relayer).to_string(),
                block_hash: String::new(),
                block_number: 0,
                tx_hash: String::new(),
            }))
        }

        async fn submit_register(
            &self,
            analysis_hash: [u8; 32],
            content_hash: [u8; 32],
            version: u16,
        ) -> Result<(String, u64)> {
            let pda = self.record_pda(&analysis_hash);
            let ix = self.register_ix(pda, analysis_hash, content_hash, version);
            let blockhash = self.rpc.get_latest_blockhash().await?;
            let tx = Transaction::new_signed_with_payer(
                &[ix],
                Some(&self.relayer.pubkey()),
                &[&self.relayer],
                blockhash,
            );
            let sig = self.rpc.send_and_confirm_transaction(&tx).await?;
            let slot = self
                .rpc
                .get_signature_statuses(&[sig])
                .await?
                .value
                .into_iter()
                .next()
                .flatten()
                .map(|s| s.slot)
                .unwrap_or(0);
            Ok((sig.to_string(), slot))
        }

        pub async fn anchor_analysis(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            version: u16,
        ) -> Result<AnchorResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            let ah = hex_to_bytes(&analysis_hash_hex)?;
            let ch = hex_to_bytes(content_hash)?;

            let fail = |error: String, retries: u32| AnchorResult {
                success: false,
                analysis_hash: analysis_hash_hex.clone(),
                content_hash: content_hash.to_string(),
                version,
                tx_hash: None,
                block_hash: None,
                block_number: None,
                anchored_at: None,
                error: Some(error),
                retries,
            };

            // Reprise : si le PDA existe déjà (échec partiel d'une tentative précédente),
            // on ne renvoie pas de transaction, on retrouve celle d'origine.
            if let Some(rec) = self.read_record(&ah).await? {
                if rec.content_hash.to_lowercase() != content_hash.to_lowercase() {
                    return Ok(fail("analyse déjà ancrée avec un autre content_hash".into(), 0));
                }
                let pda = self.record_pda(&ah);
                let sigs = self.rpc.get_signatures_for_address(&pda).await?;
                // Résultats du plus récent au plus ancien : la dernière = l'ancrage.
                return Ok(match sigs.last() {
                    Some(first) => AnchorResult {
                        success: true,
                        analysis_hash: analysis_hash_hex.clone(),
                        content_hash: content_hash.to_string(),
                        version,
                        tx_hash: Some(first.signature.clone()),
                        block_hash: None,
                        block_number: Some(first.slot),
                        anchored_at: Some(rec.anchored_at),
                        error: None,
                        retries: 0,
                    },
                    None => fail("compte existant mais signature introuvable".into(), 0),
                });
            }

            let mut last_error = None;
            let mut retries = 0;
            while retries < self.config.max_retries {
                retries += 1;
                match self.submit_register(ah, ch, version).await {
                    Ok((tx_hash, slot)) => {
                        let anchored_at = self
                            .read_record(&ah)
                            .await
                            .ok()
                            .flatten()
                            .map(|r| r.anchored_at)
                            .unwrap_or_else(now_secs);
                        return Ok(AnchorResult {
                            success: true,
                            analysis_hash: analysis_hash_hex.clone(),
                            content_hash: content_hash.to_string(),
                            version,
                            tx_hash: Some(tx_hash),
                            block_hash: None,
                            block_number: Some(slot),
                            anchored_at: Some(anchored_at),
                            error: None,
                            retries,
                        });
                    }
                    Err(e) => {
                        last_error = Some(e.to_string());
                        tracing::warn!(
                            "Tentative d'ancrage {}/{} : {}",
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
            Ok(fail(last_error.unwrap_or_else(|| "échec inconnu".into()), retries))
        }

        pub async fn get_record(&self, analysis_hash: &str) -> Result<Option<ChainRecord>> {
            self.read_record(&hex_to_bytes(analysis_hash)?).await
        }

        pub async fn verify_integrity(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            explorer_base_url: &str,
        ) -> Result<VerificationResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            let ah = hex_to_bytes(&analysis_hash_hex)?;
            let pda = self.record_pda(&ah);
            let explorer_url = Some(format!(
                "{}/address/{}?cluster={}",
                explorer_base_url, pda, self.config.cluster
            ));

            let record = match self.read_record(&ah).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("Lecture on-chain impossible : {e}");
                    return Ok(VerificationResult {
                        status: IntegrityStatus::NonVerifiable,
                        analysis_hash: analysis_hash_hex,
                        expected_content_hash: content_hash.to_string(),
                        on_chain_content_hash: None,
                        anchored_at: None,
                        block_number: None,
                        tx_hash: None,
                        explorer_url,
                        verified_at: now_secs(),
                    });
                }
            };

            let (status, on_chain, anchored_at) = match record {
                None => (IntegrityStatus::NonAncree, None, None),
                Some(r) => {
                    let same = r.content_hash.to_lowercase() == content_hash.to_lowercase();
                    (
                        if same { IntegrityStatus::Integre } else { IntegrityStatus::Alteree },
                        Some(r.content_hash),
                        Some(r.anchored_at),
                    )
                }
            };
            Ok(VerificationResult {
                status,
                analysis_hash: analysis_hash_hex,
                expected_content_hash: content_hash.to_string(),
                on_chain_content_hash: on_chain,
                anchored_at,
                block_number: None,
                tx_hash: None,
                explorer_url,
                verified_at: now_secs(),
            })
        }

        pub async fn health_check(&self) -> Result<bool> {
            Ok(self.rpc.get_health().await.is_ok())
        }
    }
}

/// Version mock (sans feature `solana`) : tests/CI
#[cfg(not(feature = "solana"))]
mod backend {
    use super::*;
    use std::time::Duration;

    pub struct ChainBackend {
        config: ChainConfig,
    }

    impl ChainBackend {
        pub async fn new(config: ChainConfig) -> Result<Self> {
            Ok(Self { config })
        }

        pub async fn anchor_analysis(
            &self,
            analysis_json: &Value,
            content_hash: &str,
            version: u16,
        ) -> Result<AnchorResult> {
            let analysis_hash_hex = analysis_hash(analysis_json);
            tokio::time::sleep(Duration::from_millis(100)).await;
            Ok(AnchorResult {
                success: true,
                analysis_hash: analysis_hash_hex,
                content_hash: content_hash.to_string(),
                version,
                tx_hash: Some("mock_tx_signature".to_string()),
                block_hash: Some("mock_block_hash".to_string()),
                block_number: Some(12345),
                anchored_at: Some(now_secs()),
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
                explorer_url: Some(format!(
                    "{}/address/{}?cluster={}",
                    explorer_base_url, self.config.program_id, self.config.cluster
                )),
                verified_at: now_secs(),
            })
        }

        pub async fn health_check(&self) -> Result<bool> {
            Ok(false)
        }
    }
}

/// Wrapper unifié (même interface qu'avant : le pipeline ne change pas)
pub struct ChainService {
    inner: backend::ChainBackend,
}

impl ChainService {
    pub async fn new(config: ChainConfig) -> Result<Self> {
        let inner = backend::ChainBackend::new(config).await?;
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
        self.inner
            .verify_integrity(analysis_json, content_hash, explorer_base_url)
            .await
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
    fn test_hex_to_bytes_mauvaise_taille() {
        assert!(hex_to_bytes("0x1234").is_err());
    }
}

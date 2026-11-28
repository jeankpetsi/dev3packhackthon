//! ProofNews ProofRegistry - ink! Smart Contract for Polkadot/Substrate
//!
//! Registre d'empreintes d'analyses pour l'intégrité blockchain (BF-017, BF-018).
//! Aucune donnée personnelle n'est stockée on-chain.
//!
//! Fonctions :
//! - `register` : Enregistre l'empreinte d'une analyse (relayeur uniquement)
//! - `get_record` : Lecture publique d'un enregistrement
//! - `verify_integrity` : Vérification d'intégrité (intègre / altérée / non ancrée)
//!
//! Événements : `Anchored`, `RelayerUpdated`

#![cfg_attr(not(feature = "std"), no_std, no_main)]

use ink::{
    prelude::{string::String, vec::Vec},
    storage::Mapping,
};

/// Hash Keccak256 - 32 octets
pub type Hash = [u8; 32];

/// Version du document canonique (uint16)
pub type Version = u16;

/// Horodatage blockchain (uint64)
pub type Timestamp = u64;

/// Adresse du compte (AccountId32 pour Substrate)
pub type AccountId = [u8; 32];

/// Enregistrement d'ancrage
#[derive(scale::Encode, scale::Decode, scale_info::TypeInfo, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "std", derive(ink::storage::traits::StorageLayout))]
pub struct Record {
    /// Hash du contenu (sans sel)
    pub content_hash: Hash,
    /// Version du document canonique
    pub version: Version,
    /// Horodatage du bloc d'ancrage
    pub anchored_at: Timestamp,
    /// Adresse du relayeur ayant soumis la transaction
    pub relayer: AccountId,
}

/// Résultat de vérification d'intégrité
#[derive(scale::Encode, scale::Decode, scale_info::TypeInfo, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "std", derive(ink::storage::traits::StorageLayout))]
pub enum IntegrityStatus {
    /// L'analyse est ancrée et le hash correspond
    Integre,
    /// L'analyse est ancrée mais le hash diffère
    Altere,
    /// L'analyse n'est pas (encore) ancrée
    NonAncree,
    /// Erreur RPC / contrat injoignable (géré côté client)
    NonVerifiable,
}

/// Événement émis lors de l'ancrage
#[ink::event]
pub struct Anchored {
    #[ink(topic)]
    pub analysis_hash: Hash,
    pub content_hash: Hash,
    pub version: Version,
    #[ink(topic)]
    pub relayer: AccountId,
    pub anchored_at: Timestamp,
}

/// Événement émis lors du changement de relayeur
#[ink::event]
pub struct RelayerUpdated {
    #[ink(topic)]
    pub old_relayer: AccountId,
    #[ink(topic)]
    pub new_relayer: AccountId,
}

/// Erreurs du contrat
#[derive(scale::Encode, scale::Decode, scale_info::TypeInfo, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "std", derive(ink::storage::traits::StorageLayout))]
pub enum Error {
    /// Hash d'analyse vide
    EmptyHash,
    /// Analyse déjà ancrée (RG-016 : pas d'écrasement)
    AlreadyAnchored,
    /// Seul le relayeur autorisé peut appeler register
    OnlyRelayer,
    /// Seul le propriétaire peut changer le relayeur
    OnlyOwner,
    /// Relayeur invalide (adresse nulle)
    InvalidRelayer,
}

/// Résultat des fonctions mutantes
pub type Result<T> = core::result::Result<T, Error>;

/// Contrat ProofRegistry pour l'ancrage d'empreintes d'analyses ProofNews
#[ink::contract]
mod proof_registry {
    use super::*;

    #[ink(storage)]
    pub struct ProofRegistry {
        /// Mapping : analysis_hash -> Record
        records: Mapping<Hash, Record>,
        /// Adresse du relayeur autorisé (seul compte pouvant appeler register)
        relayer: AccountId,
        /// Propriétaire du contrat (admin pour changer le relayeur)
        owner: AccountId,
        /// Version du contrat
        contract_version: Version,
    }

    impl ProofRegistry {
        /// Constructeur : initialise avec le relayeur et le propriétaire
        #[ink(constructor)]
        pub fn new(relayer: AccountId) -> Self {
            let caller = Self::env().caller();
            Self {
                records: Mapping::default(),
                relayer,
                owner: caller,
                contract_version: 1,
            }
        }

        /// Enregistre l'empreinte d'une analyse (BF-017)
        /// Seul le relayeur peut appeler cette fonction
        #[ink(message)]
        pub fn register(
            &mut self,
            analysis_hash: Hash,
            content_hash: Hash,
            version: Version,
        ) -> Result<()> {
            // Vérification : seul le relayeur
            let caller = self.env().caller();
            if caller != self.relayer {
                return Err(Error::OnlyRelayer);
            }

            // Vérification : hash non vide
            if analysis_hash == [0u8; 32] {
                return Err(Error::EmptyHash);
            }

            // Vérification : pas d'écrasement (RG-016)
            if self.records.contains(&analysis_hash) {
                return Err(Error::AlreadyAnchored);
            }

            let anchored_at = self.env().block_timestamp();

            let record = Record {
                content_hash,
                version,
                anchored_at,
                relayer: caller,
            };

            self.records.insert(&analysis_hash, &record);

            self.env().emit_event(Anchored {
                analysis_hash,
                content_hash,
                version,
                relayer: caller,
                anchored_at,
            });

            Ok(())
        }

        /// Récupère l'enregistrement d'une analyse (lecture publique)
        #[ink(message)]
        pub fn get_record(&self, analysis_hash: Hash) -> Option<Record> {
            self.records.get(&analysis_hash)
        }

        /// Vérifie l'intégrité d'une analyse (BF-018)
        /// Reconstruit le hash côté client et compare
        #[ink(message)]
        pub fn verify_integrity(&self, analysis_hash: Hash, provided_content_hash: Hash) -> IntegrityStatus {
            match self.records.get(&analysis_hash) {
                Some(record) => {
                    if record.content_hash == provided_content_hash {
                        IntegrityStatus::Integre
                    } else {
                        IntegrityStatus::Altere
                    }
                }
                None => IntegrityStatus::NonAncree,
            }
        }

        /// Met à jour le relayeur (admin uniquement)
        #[ink(message)]
        pub fn update_relayer(&mut self, new_relayer: AccountId) -> Result<()> {
            let caller = self.env().caller();
            if caller != self.owner {
                return Err(Error::OnlyOwner);
            }

            if new_relayer == [0u8; 32] {
                return Err(Error::InvalidRelayer);
            }

            let old_relayer = self.relayer;
            self.relayer = new_relayer;

            self.env().emit_event(RelayerUpdated {
                old_relayer,
                new_relayer,
            });

            Ok(())
        }

        /// Récupère l'adresse du relayeur actuel
        #[ink(message)]
        pub fn get_relayer(&self) -> AccountId {
            self.relayer
        }

        /// Récupère le propriétaire
        #[ink(message)]
        pub fn get_owner(&self) -> AccountId {
            self.owner
        }

        /// Récupère la version du contrat
        #[ink(message)]
        pub fn get_version(&self) -> Version {
            self.contract_version
        }

        /// Vérifie si une analyse est ancrée
        #[ink(message)]
        pub fn is_anchored(&self, analysis_hash: Hash) -> bool {
            self.records.contains(&analysis_hash)
        }

        /// Nombre total d'enregistrements
        #[ink(message)]
        pub fn total_records(&self) -> u64 {
            self.records.count()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use ink::env::test;

        fn default_accounts() -> test::DefaultAccounts<ink::env::DefaultEnvironment> {
            test::default_accounts::<ink::env::DefaultEnvironment>()
        }

        fn set_caller(account: AccountId) {
            test::set_caller::<ink::env::DefaultEnvironment>(account);
        }

        fn new_hash(n: u8) -> Hash {
            let mut h = [0u8; 32];
            h[0] = n;
            h
        }

        #[ink::test]
        fn register_works() {
            let accounts = default_accounts();
            set_caller(accounts.alice);

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.bob);

            let analysis_hash = new_hash(1);
            let content_hash = new_hash(2);

            assert!(contract.register(analysis_hash, content_hash, 1).is_ok());

            let record = contract.get_record(analysis_hash).expect("record exists");
            assert_eq!(record.content_hash, content_hash);
            assert_eq!(record.version, 1);
            assert_eq!(record.relayer, accounts.bob);
        }

        #[ink::test]
        fn register_rejects_non_relayer() {
            let accounts = default_accounts();
            set_caller(accounts.alice);

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.charlie); // pas le relayeur

            let result = contract.register(new_hash(1), new_hash(2), 1);
            assert_eq!(result, Err(Error::OnlyRelayer));
        }

        #[ink::test]
        fn register_rejects_duplicate() {
            let accounts = default_accounts();
            set_caller(accounts.alice);

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.bob);

            let analysis_hash = new_hash(1);
            let content_hash = new_hash(2);

            assert!(contract.register(analysis_hash, content_hash, 1).is_ok());
            let result = contract.register(analysis_hash, content_hash, 1);
            assert_eq!(result, Err(Error::AlreadyAnchored));
        }

        #[ink::test]
        fn verify_integrity_works() {
            let accounts = default_accounts();
            set_caller(accounts.alice);

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.bob);

            let analysis_hash = new_hash(1);
            let content_hash = new_hash(2);

            contract.register(analysis_hash, content_hash, 1).unwrap();

            // Intègre
            assert_eq!(
                contract.verify_integrity(analysis_hash, content_hash),
                IntegrityStatus::Integre
            );

            // Altérée
            let wrong_hash = new_hash(99);
            assert_eq!(
                contract.verify_integrity(analysis_hash, wrong_hash),
                IntegrityStatus::Altere
            );

            // Non ancrée
            assert_eq!(
                contract.verify_integrity(new_hash(99), content_hash),
                IntegrityStatus::NonAncree
            );
        }

        #[ink::test]
        fn update_relayer_works() {
            let accounts = default_accounts();
            set_caller(accounts.alice); // owner

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.alice);

            assert!(contract.update_relayer(accounts.charlie).is_ok());
            assert_eq!(contract.get_relayer(), accounts.charlie);
        }

        #[ink::test]
        fn update_relayer_rejects_non_owner() {
            let accounts = default_accounts();
            set_caller(accounts.alice);

            let mut contract = ProofRegistry::new(accounts.bob);
            set_caller(accounts.bob); // relayeur, pas owner

            let result = contract.update_relayer(accounts.charlie);
            assert_eq!(result, Err(Error::OnlyOwner));
        }
    }
}
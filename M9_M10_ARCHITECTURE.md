# ProofNews — Architecture M9 (Intégrité Blockchain) & M10 (Administration/Contestation)

## Vue d'ensemble

Ce document décrit l'implémentation technique des modules **M9** (BF-017, BF-018) et **M10** (BF-020, BF-021), ainsi que l'intégration de **RTK (Rust Token Killer)** pour l'optimisation des tokens CLI.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         PROOFNEWS ARCHITECTURE                              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌──────────────┐     ┌──────────────┐     ┌──────────────────────────┐   │
│  │   Frontend   │────▶│   API Node   │────▶│   PostgreSQL (Supabase)  │   │
│  │  (React PWA) │     │  (Express)   │     │  - analyses              │   │
│  └──────────────┘     └──────┬───────┘     │  - fingerprints          │   │
│                              │             │  - chain_txs             │   │
│                              │             │  - audit_events          │   │
│                              │             │  - reports, annotations  │   │
│                              ▼             └──────────────────────────┘   │
│                       ┌──────────────┐                                    │
│                       │  proofnews-  │                                    │
│                       │  engine      │                                    │
│                       │  (Rust)      │                                    │
│                       └──────┬───────┘                                    │
│                              │                                            │
│              ┌───────────────┼───────────────┐                           │
│              ▼               ▼               ▼                           │
│       ┌─────────────┐ ┌─────────────┐ ┌─────────────┐                   │
│       │  LLM Client │ │Search Client│ │Chain Service│                   │
│       │ (extraction,│ │ (web search,│ │ (Substrate/ │                   │
│       │  verdict,   │ │  fetch)     │ │  ink!       │                   │
│       │  redaction) │ │             │ │  anchoring) │                   │
│       └─────────────┘ └─────────────┘ └─────────────┘                   │
│                              │                                            │
│                              ▼                                            │
│                       ┌─────────────────────┐                             │
│                       │   Polkadot/Substrate│                             │
│                       │   Testnet           │                             │
│                       │   ProofRegistry     │                             │
│                       │   (ink! contract)   │                             │
│                       └─────────────────────┘                             │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## M9 — Intégrité Blockchain (BF-017, BF-018)

### BF-017 : Ancrage d'empreinte

**Objectif** : Enregistrer l'empreinte keccak256 du document canonique d'une analyse figée sur la blockchain.

**Flux** :
```
Analyse terminée (VERDICT_PRODUIT)
        │
        ▼
Construction document canonique (crates/canonical)
        │
        ▼
analysis_hash = keccak256(canonical_json)
        │
        ▼
ChainService.anchor(analysis_json, content_hash, version=1)
        │
        ├──▶ Soumet transaction `register` au contrat ink!
        │     (signée par clé relayeur SR25519)
        │
        ├──▶ Attend finalisation (bloc finalisé)
        │
        ├──▶ Succès → Écrit chain_txs (tx_hash, block_number, anchored_at)
        │            Met à jour analyses.statut = ANCREE
        │            Audit: AnchorConfirmed
        │
        └──▶ Échec → Statut ANCRAGE_EN_ATTENTE
                  Retry exponentiel (max 5, config)
                  Audit: AnchorFailed
```

**Contrat ink!** : `contracts/ink-proof-registry/lib.rs`

```rust
// Fonctions principales
register(analysis_hash: [u8;32], content_hash: [u8;32], version: u16) -> Result<()>
get_record(analysis_hash: [u8;32]) -> Option<Record>
verify_integrity(analysis_hash: [u8;32], provided_content_hash: [u8;32]) -> IntegrityStatus
update_relayer(new_relayer: AccountId) -> Result<()>  // Admin only
```

**Sécurité** :
- Seul le relayeur (clé serveur) peut appeler `register`
- Pas d'écrasement possible (RG-016) : `require(records[analysis_hash].anchoredAt == 0)`
- Aucune donnée personnelle on-chain (hash seulement)
- Propriétaire (owner) peut changer le relayeur

### BF-018 : Vérification publique d'intégrité

**Objectif** : Permettre à quiconque de vérifier qu'une analyse n'a pas été altérée.

**Flux** :
```
Client (navigateur ou script CLI)
        │
        ▼
GET /api/analyses/:id/verify
        │
        ▼
ChainService.verify_integrity(analysis_json, content_hash)
        │
        ├──▶ Reconstruit document canonique depuis la BDD
        │
        ├──▶ Appel contrat `verify_integrity(analysis_hash, content_hash)`
        │
        ├──▶ INTEGRE     → Hash correspond, ancré
        ├──▶ ALTEREE     → Hash diffère, ancré
        ├──▶ NON_ANCREE  → Pas encore ancré
        └──▶ NON_VERIFIABLE → RPC indisponible
        │
        ▼
Réponse : { status, analysis_hash, on_chain_hash, block_number, tx_hash, explorer_url }
```

**Script de vérification indépendante** (Node.js, sans clé) :
```bash
# Télécharge le fichier de preuve
curl -O https://api.proofnews.example/analyses/:id/preuve

# Recalcule le hash localement
node verify.js preuve.json

# Compare avec l'explorateur
```

---

## M10 — Administration & Contestation (BF-020, BF-021)

### BF-020 : Administration

**Routes API** (`apps/api/src/routes/admin.ts`) :

| Méthode | Route | Rôle | Auth |
|---------|-------|------|------|
| GET | `/admin/quotas` | Liste utilisateurs + quotas jour | ADMIN |
| PATCH | `/admin/utilisateurs/:id` | Modifier quota, statut | ADMIN |
| GET | `/admin/domaines` | Liste domaines de confiance N1-N4 | ADMIN |
| PUT | `/admin/domaines` | Ajouter/MAJ domaine | ADMIN |
| DELETE | `/admin/domaines/:domaine` | Supprimer domaine | ADMIN |
| GET | `/admin/couts` | Stats coûts (LLM, recherche, ancrage) 30j | ADMIN |
| GET | `/admin/audit` | Journal d'audit paginé (12 mois) | ADMIN |
| GET | `/admin/reports` | Signalements en attente | VERIFIER/ADMIN |
| POST | `/admin/reports/:id/annotate` | Annotation vérificateur | VERIFIER |
| POST | `/admin/reports/:id/resolve` | Résoudre + créer version | ADMIN |
| GET | `/admin/stats` | Dashboard stats globales | ADMIN |

**Tables Supabase** (migration `20261127_m10_admin_dispute.sql`) :

```sql
-- Signalements (BF-021)
reports: id, analysis_id, rapporteur_id, reason, category, statut, resolution, resolu_par, resolu_le

-- Annotations vérificateur
annotations: id, report_id, analysis_id, claim_id, verificateur_id, content, type

-- Domaines de confiance (existant)
trusted_domains: domaine (PK), niveau (N1-N4)

-- Audit (existant, étendu)
audit_events: acteur_id, action, cible, details, horodate
```

**RLS** :
- Utilisateur : voit ses propres signalements
- Vérificateur/Admin : voient tous les signalements + annotations
- Admin : peut résoudre, créer nouvelle version d'analyse

### BF-021 : Contestation

**Flux signalement** :
```
Utilisateur (propriétaire analyse ou tiers)
        │
        ▼
POST /analyses/:id/report { reason, category }
        │
        ▼
Création report (statut: EN_ATTENTE)
        │
        ▼
Vérificateur/Admin voit dans /admin/reports
        │
        ▼
POST /admin/reports/:id/annotate { analysis_id, claim_id?, content, type }
        │
        ▼
Annotation créée (CORRECTION | PRECISION | CONTESTATION)
        │
        ▼
Admin décide :
  - REJETE : report.statut = REJETE
  - RESOLU sans nouvelle version : report.statut = RESOLU
  - RESOLU avec nouvelle version :
        ▼
    Crée nouvelle analyse (remplace_id = originale)
    Nouveau job dans analysis_jobs
    Originale INCHANGÉE (empreinte on-chain préservée)
```

**Nouvelle version** : L'analyse originale reste ancrée on-chain. La nouvelle version référence l'originale via `remplace_id` et suit son propre cycle d'ancrage.

---

## Intégration RTK (Rust Token Killer)

### Trois modes d'utilisation

#### 1. CLI Proxy (Hook transparent)
```bash
# Configuration hook dans .claude/settings.json
{
  "hooks": {
    "PreToolUse": [{
      "matcher": "Bash",
      "command": "rtk proxy"
    }]
  }
}

# Résultat : toutes les commandes Bash passent par RTK
# git status → rtk proxy git status (0 token overhead)
# cargo test → rtk proxy cargo test (compression sortie)
```

#### 2. Runtime Library (dans le binaire)
```rust
// crates/engine/src/rtk_integration.rs
let rtk = EngineRtkIntegration::new(RtkConfig {
    enabled: true,
    mode: RtkMode::Runtime,
    ..
});

await rtk.log_engine_event("anchor_confirmed", Some(&analysis_id), &[
    ("tx_hash", "0xabc..."),
    ("block", "12345"),
]);
```

**Fonctionnalités** :
- Logs structurés compressés via RTK
- Comptage tokens en temps réel
- Alerte si seuil dépassé
- Export métriques JSONL

#### 3. Development Tooling
```bash
# Build via RTK
rtk cargo build --release

# Test via RTK
rtk cargo test -- --nocapture

# Docker via RTK
rtk docker build -t proofnews-engine .

# Déploiement via RTK
rtk kubectl apply -f k8s/
```

### Configuration RTK

Variables d'environnement :
```bash
RTK_ENABLED=true              # Activer/désactiver
RTK_BINARY=rtk                # Chemin binaire
RTK_MODE=both                 # cli_proxy | runtime | both | auto
RTK_TOKEN_WARNING=100000      # Seuil alerte tokens
RTK_METRICS_EXPORT=/tmp/rtk_metrics.jsonl
```

### Métriques collectées

| Métrique | Description |
|----------|-------------|
| `tokens_saved` | Tokens économisés vs sortie brute |
| `tokens_used` | Tokens consommés par la commande |
| `duration_ms` | Temps d'exécution |
| `stdout_truncated` | Sortie tronquée |
| `commands_wrapped` | Nombre de commandes wrappées |

---

## Déploiement Substrate/ink!

### Prérequis

```bash
# Installer Rust + target wasm32
rustup target add wasm32-unknown-unknown

# Installer cargo-contract
cargo install cargo-contract --locked

# Node Substrate (testnet local)
docker run -p 9944:9944 parity/substrate:latest \
  --dev --ws-external --rpc-external --rpc-cors all
```

### Build & Deploy

```bash
cd contracts/ink-proof-registry

# Build WASM
cargo contract build --release

# Déploiement (nécessite compte avec fonds)
cargo contract instantiate \
  --url ws://127.0.0.1:9944 \
  --suri "//Alice" \
  --args 0x<relayer_address_32bytes> \
  --constructor new
```

### Variables d'environnement moteur

```bash
SUBSTRATE_RPC_URL=wss://rpc.testnet.proofnews.io
RELAYER_SEED="seed phrase du relayeur"  # ou //Relayer pour dev
PROOF_REGISTRY_ADDRESS=5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY
```

---

## Tests

### Contrat ink! (tests unitaires)
```bash
cd contracts/ink-proof-registry
cargo test
```

### Moteur Rust (tests d'intégration)
```bash
cd crates/engine
cargo test --features mock  # Sans nœud Substrate
cargo test --features substrate  # Avec nœud (nécessite testnet)
```

### API Admin (tests Node.js)
```bash
cd apps/api
npm test -- --grep "admin"
```

### Vérification d'intégrité end-to-end
```bash
# 1. Soumettre analyse
curl -X POST /api/analyses -d '{"type":"TEXTE","texte":"...","consentement":true}'

# 2. Attendre ANCREE
curl /api/analyses/:id/status

# 3. Vérifier intégrité
curl -X POST /api/analyses/:id/verify

# 4. Télécharger preuve
curl /api/analyses/:id/preuve > preuve.json

# 5. Vérification indépendante
node scripts/verify_proof.js preuve.json
```

---

## Checklist de production M9/M10

- [ ] Contrat ink! déployé sur testnet Substrate
- [ ] Clé relayeur générée et stockée de façon sécurisée (HSM/Vault)
- [ ] Nœud RPC Substrate fiable (fallback multi-nœuds)
- [ ] Monitoring ancrage : alerting si `ANCRAGE_EN_ATTENTE` > 10 min
- [ ] Script de vérification indépendante publié (open source)
- [ ] Domaines de confiance seedés (N1-N4)
- [ ] Compte admin créé via `promote_to_admin()`
- [ ] Journal d'audit : rétention 12 mois configurée
- [ ] RTK installé sur machines de déploiement
- [ ] Hooks RTK configurés dans CI/CD
- [ ] Tests de charge : 20 analyses concurrentes avec ancrage

---

## Références

- [architecture.md](./architecture.md) — Architecture globale
- [modules-fonctionnels.md](./modules-fonctionnels.md) — Besoins fonctionnels
- [synthese-fonctionnelle.md](./synthese-fonctionnelle.md) — Synthèse complète
- [RTK.md](../RTK.md) — Documentation RTK
- [Substrate ink! docs](https://use.ink/)
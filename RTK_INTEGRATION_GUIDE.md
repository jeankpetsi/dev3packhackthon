# Guide d'intégration RTK (Rust Token Killer) — ProofNews

## Vue d'ensemble

RTK s'intègre à **trois niveaux** dans ProofNews :

| Niveau | Composant | Usage | Tokens économisés |
|--------|-----------|-------|-------------------|
| **1. Hook CLI** | `.claude/settings.json` | Transparent, toutes commandes Bash | ~90% sortie terminal |
| **2. Runtime** | `crates/engine/src/rtk_integration.rs` | Logs structurés dans `proofnews-engine` | ~70% logs JSON |
| **3. Dev Tooling** | Scripts CI/CD | `rtk cargo build`, `rtk docker`, etc. | ~80% sorties build/test |

---

## 1. Hook CLI (Transparent)

### Installation RTK
```bash
# Via cargo (recommandé)
cargo install rtk-cli

# Ou binaire précompilé
curl -L https://github.com/rtk-team/rtk/releases/latest/download/rtk-x86_64-unknown-linux-gnu.tar.gz | tar xz
sudo mv rtk /usr/local/bin/
```

### Configuration hook Claude Code

Fichier `.claude/settings.json` (projet) ou `~/.claude/settings.json` (global) :

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "command": "rtk proxy"
      }
    ]
  }
}
```

### Effet
Toute commande `Bash` passée par Claude Code est automatiquement wrappée :
```
# Ce que tape Claude
Bash "cargo test --lib"

# Ce qui s'exécute réellement
rtk proxy cargo test --lib
```

### Vérification
```bash
# Test manuel
rtk proxy echo "hello"
# Sortie: hello
# + métriques RTK en fin de sortie (JSON)

# Analytics
rtk gain
# Commande              | Appels | Tokens économisés | % gain
# cargo test            | 47     | 2.3M              | 87%
# cargo build           | 23     | 1.1M              | 82%
# npm run build         | 12     | 890K              | 79%
```

---

## 2. Runtime Library (Dans proofnews-engine)

### Activation
```bash
# Variable d'environnement
export RTK_ENABLED=true
export RTK_MODE=both  # cli_proxy + runtime
export RTK_TOKEN_WARNING=100000
export RTK_METRICS_EXPORT=/var/log/proofnews/rtk_metrics.jsonl
```

### Utilisation dans le code Rust

```rust
use crate::rtk_integration::{EngineRtkIntegration, RtkConfig, RtkMode};

let rtk = EngineRtkIntegration::new(RtkConfig {
    enabled: true,
    mode: RtkMode::Runtime,
    token_warning_threshold: 100_000,
    metrics_export_path: Some("/tmp/rtk_metrics.jsonl".into()),
    ..Default::default()
});

// Initialisation (vérifie disponibilité binaire RTK)
await rtk.initialize().await?;

// Log d'événement moteur (compressé via RTK)
await rtk.log_engine_event("anchor_confirmed", Some(&analysis_id), &[
    ("tx_hash", "0xabc123..."),
    ("block_number", "1234567"),
    ("gas_used", "45000"),
]).await;

// Export métriques périodique
await rtk.export_metrics().await?;
```

### Types de logs supportés

| Événement | Champs | Compression |
|-----------|--------|-------------|
| `anchor_confirmed` | tx_hash, block_number, gas_used | ✅ |
| `anchor_failed` | error, retry_count | ✅ |
| `verdict_computed` | verdict, confidence, claims_count | ✅ |
| `search_completed` | sources_found, queries_used | ✅ |
| `llm_call` | model, tokens_in, tokens_out, latency_ms | ✅ |
| `quota_exceeded` | user_id, current, limit | ✅ |

### Format de sortie RTK (JSONL)
```json
{"timestamp":"2026-11-27T10:30:00Z","level":"INFO","target":"proofnews.engine","message":"anchor_confirmed","fields":{"tx_hash":"0xabc...","block_number":"1234567"},"rtk_compressed":true,"tokens_saved":1247}
```

---

## 3. Development Tooling (CI/CD)

### Scripts utilitaires

**`scripts/rtk_build.sh`**
```bash
#!/usr/bin/env bash
set -euo pipefail

echo "🔨 Build via RTK..."
rtk cargo build --release --workspace

echo "🧪 Tests via RTK..."
rtk cargo test --workspace -- --nocapture 2>&1 | tail -20

echo "📦 Vérification binaire..."
ls -lh target/release/proofnews-engine
```

**`scripts/rtk_docker.sh`**
```bash
#!/usr/bin/env bash
set -euo pipefail

rtk docker build -t proofnews-engine:latest .
rtk docker push proofnews-engine:latest
```

**`scripts/rtk_deploy.sh`**
```bash
#!/usr/bin/env bash
set -euo pipefail

# Déploiement Kubernetes via RTK
rtk kubectl apply -f k8s/namespace.yaml
rtk kubectl apply -f k8s/engine-deployment.yaml
rtk kubectl apply -f k8s/api-deployment.yaml
rtk kubectl rollout status deployment/proofnews-engine -n proofnews
```

### Intégration GitHub Actions

```yaml
# .github/workflows/ci.yml
name: CI with RTK

on: [push, pull_request]

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: wasm32-unknown-unknown
      
      - name: Install RTK
        run: cargo install rtk-cli --locked
      
      - name: Build with RTK
        run: rtk cargo build --release --workspace
      
      - name: Test with RTK
        run: rtk cargo test --workspace
      
      - name: Upload RTK metrics
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: rtk-metrics
          path: rtk_metrics.jsonl
```

---

## Configuration complète

### Variables d'environnement (`.env.engine`)

```bash
# === RTK ===
RTK_ENABLED=true
RTK_BINARY=rtk
RTK_MODE=both
RTK_TOKEN_WARNING=100000
RTK_METRICS_EXPORT=/var/log/proofnews/rtk_metrics.jsonl

# === Substrate ===
SUBSTRATE_RPC_URL=wss://rpc.testnet.proofnews.io
RELAYER_SEED="votre seed phrase relayeur 12 mots"
PROOF_REGISTRY_ADDRESS=5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY

# === LLM ===
LLM_PROVIDER=openai
LLM_API_KEY=sk-...
LLM_MODEL=gpt-4o-mini
LLM_PROMPT_VERSION=v1

# === Search ===
SEARCH_PROVIDER=brave
SEARCH_API_KEY=...

# === Supabase ===
SUPABASE_URL=https://xxx.supabase.co
SUPABASE_SERVICE_ROLE=eyJ...
```

### Fichier de config RTK (optionnel) — `rtk.toml`

```toml
# ~/.config/rtk/rtk.toml ou ./rtk.toml

[global]
enabled = true
binary_path = "rtk"
mode = "both"

[filters]
# Commandes à wrapper automatiquement
auto_wrap = [
    "cargo",
    "npm",
    "node",
    "docker",
    "kubectl",
    "git",
    "curl",
    "wget"
]

# Patterns à exclure (pas de wrapping)
exclude = [
    "rtk *",           # Éviter récursion
    "* --help",        # Aides courtes
    "* --version",     # Versions courtes
]

[thresholds]
token_warning = 100000
token_critical = 500000

[output]
metrics_export = "/var/log/rtk/metrics.jsonl"
compress_logs = true
show_savings = true
```

---

## Dépannage

### RTK non trouvé
```bash
# Vérifier installation
which rtk
rtk --version

# Réinstaller
cargo install --force rtk-cli
```

### Hook ne s'applique pas
```bash
# Vérifier settings.json
cat .claude/settings.json | jq '.hooks.PreToolUse[] | select(.matcher=="Bash")'

# Test manuel
rtk proxy echo "test"
```

### Métriques non exportées
```bash
# Vérifier permissions
ls -la /var/log/proofnews/
# Doit être writable par l'utilisateur du moteur

# Test export manuel
RTK_METRICS_EXPORT=/tmp/test.jsonl rtk proxy echo "test"
cat /tmp/test.jsonl
```

### Mode runtime ne compresse pas
```bash
# Vérifier que le binaire RTK supporte le mode library
rtk --help | grep -i library

# Si pas dispo: fallback logging standard (tracing)
# Les logs passent par tracing-subscriber normalement
```

---

## Monitoring & Alerting

### Dashboard Grafana (requête Prometheus)
```promql
# Tokens économisés par heure
rate(rtk_tokens_saved_total[1h])

# Taux de compression moyen
rtk_tokens_saved_total / rtk_tokens_original_total

# Alertes
# Si tokens économisés < 50% sur 5min
rtk_compression_ratio < 0.5

# Si erreur RTK > 5/min
rate(rtk_errors_total[5m]) > 5
```

### Logs structurés (Loki)
```logql
{job="proofnews-engine"} |= "rtk_compressed" | json | tokens_saved > 1000
```

---

## Références

- [RTK Documentation](../RTK.md)
- [Architecture M9/M10](./M9_M10_ARCHITECTURE.md)
- [ink! Contract](./contracts/ink-proof-registry/lib.rs)
- [Engine Runtime](./crates/engine/src/rtk_integration.rs)
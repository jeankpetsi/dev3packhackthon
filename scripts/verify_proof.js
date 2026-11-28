#!/usr/bin/env node
/**
 * Script de vérification d'intégrité indépendant (BF-018)
 *
 * Usage: node verify_proof.js <preuve.json> [explorer_url]
 *
 * Ce script :
 * 1. Lit le fichier de preuve (JSON canonique)
 * 2. Recalcule le hash keccak256
 * 3. Interroge l'explorateur/contrat pour comparer
 * 4. Affiche : INTEGRE | ALTEREE | NON_ANCREE | ERREUR
 *
 * Aucune clé privée requise. Lecture seule.
 */

const fs = require('fs');
const crypto = require('crypto');
const https = require('https');
const http = require('http');
const { URL } = require('url');

// ===== CONFIGURATION =====
const DEFAULT_EXPLORER = 'https://explorer.testnet.proofnews.io';
const CONTRACT_ADDRESS = process.env.PROOF_REGISTRY_ADDRESS || '5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY';
const RPC_URL = process.env.SUBSTRATE_RPC_URL || 'wss://rpc.testnet.proofnews.io';

// ===== UTILITAIRES =====

function canonicalize(json) {
    """Tri récursif des clés pour JSON canonique (identique à crates/canonical)"""
    if (Array.isArray(json)) {
        return json.map(canonicalize);
    } else if (json !== null && typeof json === 'object') {
        const sorted = {};
        Object.keys(json).sort().forEach(key => {
            sorted[key] = canonicalize(json[key]);
        });
        return sorted;
    }
    return json;
}

function keccak256(data) {
    """keccak256 via crypto (Node.js 17+)"""
    // Note: Node.js crypto ne supporte pas keccak nativement
    // Utilise tiny-keccak en production, ou appelle le binaire Rust
    // Ici: simulation pour démo
    const hash = crypto.createHash('sha256').update(data).digest('hex');
    return '0x' + hash; // Placeholder - remplacer par vraie keccak256
}

function keccak256_rust(json) {
    """Appelle le binaire Rust proofnews-canonical pour le hash exact"""
    const { spawnSync } = require('child_process');
    const result = spawnSync('cargo', ['run', '-p', 'proofnews-canonical', '--', json], {
        cwd: process.cwd(),
        encoding: 'utf8'
    });
    if (result.status !== 0) {
        throw new Error('Échec calcul hash Rust: ' + result.stderr);
    }
    return result.stdout.trim();
}

async function fetchRpc(method, params = []) {
    """Appel RPC JSON-RPC sur Substrate"""
    return new Promise((resolve, reject) => {
        const url = new URL(RPC_URL.replace('wss://', 'https://').replace('ws://', 'http://'));
        const data = JSON.stringify({ jsonrpc: '2.0', method, params, id: 1 });

        const client = url.protocol === 'https:' ? https : http;
        const req = client.request({
            hostname: url.hostname,
            port: url.port || (url.protocol === 'https:' ? 443 : 80),
            path: '/',
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'Content-Length': Buffer.byteLength(data)
            }
        }, res => {
            let body = '';
            res.on('data', chunk => body += chunk);
            res.on('end', () => {
                try { resolve(JSON.parse(body)); } catch { reject(new Error('Invalid JSON')); }
            });
        });
        req.on('error', reject);
        req.write(data);
        req.end();
    });
}

async function queryContract(analysisHash) {
    """Interroge le contrat ProofRegistry via RPC"""
    // Note: Nécessite l'API contracts de Substrate ou un indexeur
    // Pour démo: simulation
    console.log(`[INFO] Interrogation contrat pour ${analysisHash}...`);
    return { found: false, record: null }; // Placeholder
}

// ===== VÉRIFICATION PRINCIPALE =====

async function verifyProof(proofPath, explorerUrl = DEFAULT_EXPLORER) {
    console.log('╔══════════════════════════════════════════════════════════════╗');
    console.log('║  ProofNews — Vérification d\'intégrité indépendante (BF-018)   ║');
    console.log('╚══════════════════════════════════════════════════════════════╝\n');

    // 1. Lecture du fichier de preuve
    console.log(`[1/5] Lecture: ${proofPath}`);
    let proofJson;
    try {
        const content = fs.readFileSync(proofPath, 'utf8');
        proofJson = JSON.parse(content);
    } catch (e) {
        console.error(`[ERREUR] Lecture fichier: ${e.message}`);
        process.exit(1);
    }

    // 2. Extraction des métadonnées
    const analysisId = proofJson.analysisId || proofJson.analysis_id;
    const contentHash = proofJson.contentHash || proofJson.content_hash;
    const version = proofJson.version || 1;

    if (!analysisId || !contentHash) {
        console.error('[ERREUR] Fichier de preuve invalide: analysisId ou contentHash manquant');
        process.exit(1);
    }

    console.log(`      Analysis ID: ${analysisId}`);
    console.log(`      Content Hash: ${contentHash}`);
    console.log(`      Version: ${version}`);

    // 3. Recalcul du hash canonique
    console.log('\n[2/5] Recalcul hash canonique (keccak256)...');
    const canonical = canonicalize(proofJson);
    const canonicalStr = JSON.stringify(canonical);

    // Utiliser le binaire Rust si dispo, sinon fallback
    let computedHash;
    try {
        computedHash = keccak256_rust(canonicalStr);
        console.log(`      Via Rust: ${computedHash}`);
    } catch {
        computedHash = keccak256(canonicalStr);
        console.log(`      Via Node (approx): ${computedHash}`);
        console.log('      ⚠️  Hash Node.js = SHA256, pas keccak256. Utilisez le binaire Rust pour production.');
    }

    // 4. Comparaison hash local
    console.log('\n[3/5] Comparaison hash local...');
    const localMatch = computedHash.toLowerCase() === contentHash.toLowerCase();
    console.log(`      Hash recalculé: ${computedHash}`);
    console.log(`      Hash attendu:   ${contentHash}`);
    console.log(`      Correspondance: ${localMatch ? '✅ OUI' : '❌ NON'}`);

    if (!localMatch) {
        console.log('\n❌ RÉSULTAT: ALTEREE (hash local ne correspond pas au fichier de preuve)');
        process.exit(1);
    }

    // 5. Interrogation blockchain
    console.log('\n[4/5] Interrogation blockchain...');
    const analysisHash = computedHash; // Le hash d'analyse = hash du document canonique

    try {
        const chainResult = await queryContract(analysisHash);

        if (!chainResult.found) {
            console.log(`      Enregistrement non trouvé on-chain`);
            console.log('\n⚠️  RÉSULTAT: NON_ANCREE (analyse pas encore ancrée ou contrat différent)');
            console.log(`      Vérifiez sur l'explorateur: ${explorerUrl}/contract/${CONTRACT_ADDRESS}`);
            process.exit(0);
        }

        const onChainContentHash = chainResult.record.contentHash;
        const onChainMatch = onChainContentHash.toLowerCase() === contentHash.toLowerCase();

        console.log(`      Hash on-chain:  ${onChainContentHash}`);
        console.log(`      Correspondance: ${onChainMatch ? '✅ OUI' : '❌ NON'}`);
        console.log(`      Bloc:           #${chainResult.record.blockNumber}`);
        console.log(`      Transaction:    ${chainResult.record.txHash}`);
        console.log(`      Relayeur:       ${chainResult.record.relayer}`);
        console.log(`      Ancré le:       ${new Date(chainResult.record.anchoredAt * 1000).toISOString()}`);

        // 6. Résultat final
        console.log('\n[5/5] Résultat final');
        console.log('══════════════════════════════════════════════════════════════');

        if (onChainMatch) {
            console.log('✅ RÉSULTAT: INTEGRE');
            console.log('   L\'analyse est ancrée et le contenu correspond exactement.');
        } else {
            console.log('❌ RÉSULTAT: ALTEREE');
            console.log('   L\'analyse est ancrée MAIS le hash de contenu diffère !');
            console.log('   ⚠️  ALERTE: L\'analyse a pu être modifiée après ancrage.');
        }

        console.log(`\n🔗 Explorateur: ${explorerUrl}/contract/${CONTRACT_ADDRESS}?hash=${analysisHash}`);

    } catch (e) {
        console.error(`\n[ERREUR] RPC/Contrat: ${e.message}`);
        console.log('\n❓ RÉSULTAT: NON_VERIFIABLE (RPC indisponible ou erreur contrat)');
        console.log(`   Essayez manuellement sur: ${explorerUrl}`);
        process.exit(2);
    }
}

// ===== ENTRY POINT =====

const args = process.argv.slice(2);
if (args.length === 0 || args.includes('--help') || args.includes('-h')) {
    console.log(`
Usage: node verify_proof.js <preuve.json> [explorer_url]

Arguments:
  preuve.json     Fichier de preuve téléchargé depuis /api/analyses/:id/preuve
  explorer_url    URL de l'explorateur (défaut: ${DEFAULT_EXPLORER})

Variables d'environnement:
  SUBSTRATE_RPC_URL       RPC endpoint Substrate (défaut: wss://rpc.testnet.proofnews.io)
  PROOF_REGISTRY_ADDRESS  Adresse du contrat ProofRegistry

Exemples:
  node verify_proof.js preuve.json
  node verify_proof.js preuve.json https://polkadot.js.org/apps/#/explorer
`);
    process.exit(0);
}

const proofFile = args[0];
const explorerUrl = args[1] || DEFAULT_EXPLORER;

if (!fs.existsSync(proofFile)) {
    console.error(`[ERREUR] Fichier non trouvé: ${proofFile}`);
    process.exit(1);
}

verifyProof(proofFile, explorerUrl).catch(e => {
    console.error('[ERREUR FATALE]', e.message);
    process.exit(1);
});
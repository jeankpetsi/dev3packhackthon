# ProofNews — Architecture logicielle

Document de conception. Il s’appuie sur `synthese-fonctionnelle.md` et sur le choix d’équipe : React (PWA), backend **Node.js + Rust**, Supabase (PostgreSQL, Auth, Storage), LLM, blockchain EVM.

Les exigences viennent du cahier. Les choix de conception sont marqués **AD-** (architecture decision). Ils ne créent aucune fonction hors cahier.

Le texte des sections 9 à 14 du cahier n’est toujours pas disponible. Là où ce texte manque (document canonique §11.4, contrat détaillé, liste d’écrans), le choix est explicite et remplaçable.

---

## 1. Décisions structurantes

| ID | Décision | Motif |
| --- | --- | --- |
| AD-01 | Frontend **React + Vite**, installable (PWA). Backend **Node.js + Rust**. Données, comptes et fichiers dans **Supabase**. | Choix d’équipe. Le cahier 3 autorise React ou Next.js, Python ou Node.js. La figure 8 (Next.js + FastAPI) n’est pas retenue. |
| AD-02 | Le navigateur ne parle qu’à l’API métier pour les analyses. Supabase Auth est utilisé pour l’identité. La clé `service_role` reste sur le serveur. | Les clés LLM, recherche et relayeur, le contrôle SSRF et les règles de verdict ne peuvent pas s’exécuter dans le client (BNF-SEC, SEC-014). |
| AD-03 | File d’analyses dans PostgreSQL (`analysis_jobs`). Node insère le job. Le worker est le processus Rust `proofnews-engine`. | La reprise après redémarrage (BNF-DISP-03) interdit une file seulement en mémoire. Le §18.4 permettait un worker dans le processus de l’API ; l’équipe le sépare pour isoler le pipeline, sans changer la file. |
| AD-04 | Trois ports stables : `LlmClient`, `SearchClient`, `ChainService`. Le métier ne connaît pas le fournisseur. | BNF-MAIN-01 et BNF-MAIN-02. |
| AD-05 | Les règles RG-011 à RG-014 et la formule RG-013 sont du code déterministe, testé sans réseau. Le LLM propose, ce code tranche. | BF-013. |
| AD-06 | Réseau configurable. **Défaut proposé : Sepolia.** Amoy reste un repli. | V-01 et cahier 3. D-01 n’est pas encore signée par l’équipe : un changement de chaîne ne change pas le code métier. |
| AD-07 | PWA = manifeste + service worker de coque applicative. Aucune analyse hors ligne. | Demande d’équipe. Le cahier exige une interface légère et tolérante aux coupures (BNF-NET), pas un mode déconnecté. |
| AD-08 | Schéma de données du MVP **et** des fonctions Should (image, historique, partage, domaines de confiance). Vidéo, signalement et annotation : tables plus tard. | Évite une migration au milieu des 48 h si l’image ou le partage sont gardés. N’engage pas à les développer. |
| AD-09 | **Node.js** sert l’API, l’identité et les lectures métier. **Rust** exécute le pipeline d’analyse (normalisation, IA, recherche, règles, empreinte, ancrage). Les deux processus lisent la même base. Aucun appel LLM ni signature blockchain depuis Node. | Les règles et le hash doivent avoir une seule implémentation (BF-013, RG-006). Les séparer du HTTP évite de les réécrire dans l’API. |

---

## 2. Vue d’ensemble

```text
Navigateur (PWA React)
        |  HTTPS, jeton Supabase
        v
API Node.js                         Moteur Rust (proofnews-engine)
  comptes, quotas, historique         ingestion, LLM, recherche
  partage, admin, lectures            règles de verdict, hash, ancrage
        |                                      |
        +----------- PostgreSQL (analysis_jobs) +
        |                                      |
        +-- Supabase Auth                      +-- SearchClient, LlmClient
        +-- Storage (fichiers)                 +-- RPC testnet --> ProofRegistry
```

Node ne appelle pas Rust en direct. Il crée une ligne `analysis_jobs`. Le moteur prend le verrou, écrit le résultat, puis l’API le relit.

Conteneurs déployables :

| Conteneur | Runtime | Rôle | Ne contient pas |
| --- | --- | --- | --- |
| `web` | navigateur | Écrans, suivi, résultat, vérification, coque PWA | Clé d’API, clé privée, logique de verdict |
| `api` | Node.js | HTTP, autorisation, quotas, dépôt du job, lectures | Pipeline, appel LLM, signature blockchain, session en mémoire |
| `engine` | Rust | Worker : normalisation, IA, recherche, verdict, empreinte, ancrage | Routes publiques, écran, gestion de compte |
| Supabase | — | Utilisateurs Auth, PostgreSQL, fichiers, RLS | Appels LLM, signature blockchain |
| Contrat `ProofRegistry` | EVM | Registre d’empreintes en ajout seulement | Donnée personnelle, contenu, URL en clair |

Hébergement de démo, conforme aux options du §18.4 : site statique, API sur une offre à réveiller avant la démo, Supabase pour la base et les fichiers. Docker Compose en local (BNF-PORT-03) : API, Supabase local ou projet cloud de dev, nœud Hardhat.

---

## 3. Organisation du dépôt

Monorepo proposé. C’est un rangement, pas une exigence du cahier.

```text
hack5000/
  synthese-fonctionnelle.md
  architecture.md
  apps/web/                 React, Vite, React Router
  apps/api/                 Node.js : HTTP, comptes, dépôt des jobs, lectures
  packages/verdict/         Schémas JSON (Zod) pour l’API. Pas le calcul des règles
  packages/canonical/       Forme du document côté TypeScript. Pas le hash de production
  crates/verdict/           Rust : RG-011 à RG-014 et RG-013
  crates/canonical/         Rust : JSON canonique et keccak256
  crates/engine/            Rust : binaire worker
  contracts/                Solidity, Hardhat, tests du registre
  supabase/migrations/      schéma et politiques RLS
```

Les règles et le hash n’existent qu’une fois, en Rust. Les paquets TypeScript décrivent les JSON que l’API valide après coup.

---

## 4. Modules

Chaque module du document fonctionnel a un propriétaire côté serveur. Les flèches sont des appels, pas des accès croisés aux tables.

| Module fonctionnel | Où l’écrire | Module logiciel | Dépend de |
| --- | --- | --- | --- |
| M1 Comptes | Node.js | Supabase Auth + `profiles` + `auth/middleware` | — |
| M2 Soumission, suivi | Node.js pour déposer et lire ; Rust pour traiter | `submission`, `jobs` ; exécution dans `crates/engine` | Auth, quotas |
| M3 Lien, texte, image, vidéo | Rust | `crates/engine` ingest | M2 |
| M4 Extraction | Rust | `LlmClient` dans `crates/engine` | M3 |
| M5 Recherche | Rust | `SearchClient` dans `crates/engine` | M4 |
| M6 Verdict, confiance | Rust | `crates/verdict`, puis rédaction via `LlmClient` | M5 |
| M7 Page de preuves | Node.js + React | routes de lecture, écrans `web` | M6 déjà enregistré |
| M8 Historique, partage | Node.js | `share`, routes historique | M1, analyse terminée |
| M9 Ancrage, vérification | Rust | `ChainService` et `crates/canonical` | M6 figé |
| M10 Admin, contestation | Node.js | routes `admin` | M1 rôle ADMIN |

### Pipeline (worker Rust)

Les étapes ci-dessous s’exécutent dans `crates/engine`. Node se limite à créer le job et à exposer l’état.

États persistés, identiques au cahier : `EN_ATTENTE`, `EN_COURS`, `VERDICT_PRODUIT`, `ANCRAGE_EN_ATTENTE`, `ANCREE`, `ECHEC`.

Étapes affichées au client : `RECEPTION`, `EXTRACTION`, `RECHERCHE`, `CONFRONTATION`, `VERDICT`, `ANCRAGE`, `TERMINE`, `ECHEC`.

```text
job EN_ATTENTE
  -> verrou (FOR UPDATE SKIP LOCKED)
  -> EN_COURS + étape
  -> normaliser (lien ou texte)
  -> LlmClient.extraire()  -> JSON schéma, 2 reprises, sinon ECHEC
  -> si aucune affirmation vérifiable : V6, sauter la recherche
  -> sinon pour chaque affirmation (max 5) :
        SearchClient (2 à 4 requêtes, max 5 sources)
        niveau N1–N4 lu dans trusted_domains (défaut N4)
        LlmClient.confronter()
        rejeter toute relation dont l'extrait n'est pas dans le texte stocké
  -> crates/verdict applique RG-011 à RG-014 et RG-013
  -> LlmClient.rediger() ; si le code et le LLM divergent, le code gagne, journal
  -> VERDICT_PRODUIT
  -> ChainService.anchor()
        confirmé -> ANCREE
        échec -> ANCRAGE_EN_ATTENTE, nouvelle tentative (max 5)
```

Un redémarrage reprend les jobs `EN_ATTENTE` et les analyses `EN_COURS` dont le bail de verrou a expiré.

Services externes : 3 essais, délai croissant (BNF-DISP-02). Quota de recherche épuisé : moins de sources et avertissement, pas un verdict silencieux. Panne totale de recherche ou du LLM : `ECHEC` avec cause lisible et relance.

---

## 5. Frontend

Application React à pages. Routeur côté client. Jeton d’accès Supabase joint à chaque appel API. Renouvellement géré par le client Supabase (BF-002).

| Route | Rôle | Priorité |
| --- | --- | --- |
| `/` | Accueil, entrée texte ou lien, 3 actions maximum jusqu’à l’envoi | Must |
| `/login`, `/register` | Auth Supabase, acceptation des conditions | Must |
| `/analyses/:id` | Suivi puis résultat (preuves, sources, confiance, mentions RG-019) | Must |
| `/analyses/:id/integrite` | Intégrité, lien explorateur, téléchargement du fichier de preuve | Must |
| `/historique` | Liste des analyses du compte | Should |
| `/p/:token` | Lecture seule d’un partage | Should |
| `/admin` | Quotas, domaines, comptes | Should |
| `/compte` | Profil, suppression, export | Should |

Écrans Must, contraintes d’interface : français, libellés externalisés, verdict jamais porté par la seule couleur, avertissements toujours visibles, utilisable dès 360 px, clavier et noms accessibles (WCAG 2.2 AA sur accueil, soumission, résultat).

PWA (AD-07) : `manifest.webmanifest`, icône, service worker qui met en cache la coque (HTML, CSS, JS). Les appels `/api` restent en réseau. Une coupure après l’envoi n’annule pas l’analyse (BNF-NET-02) : au retour, `/analyses/:id` relit l’état.

Le client interroge `GET /analyses/:id` toutes les 2 secondes pendant le suivi, et s’arrête sur un statut terminal. Objectif : l’étape affichée change en moins de 3 secondes après la transition serveur.

---

## 6. API

Préfixe `/api`. Authentification : `Authorization: Bearer` (jeton Supabase). Erreur uniforme : `code`, `message`, `details`, `requestId` (BNF-ERR-01). Pas de pile ni de détail interne (BNF-ERR-02).

Codes déjà fixés par le cahier : 401 identifiants, 403 interdit, 404 inconnu ou jeton de partage invalide, 409 analyse non terminée, 410 lien révoqué, 413 taille, 415 format, 422 validation ou SSRF, 429 quota.

### Must

| Méthode | Chemin | Rôle |
| --- | --- | --- |
| POST | `/analyses` | Corps : `{ type: "LIEN" \| "TEXTE", url? , texte?, contexte?, consentement: true }`. 202 `{ analysisId }` ou 200 si doublon récent proposé |
| GET | `/analyses/:id` | Propriétaire, ou jeton de partage. 409 si non terminée : le client retourne au suivi |
| GET | `/analyses/:id/status` | `{ statut, etape, cause? }` |
| POST | `/analyses/:id/retry` | Relance après `ECHEC` |
| POST | `/analyses/:id/verify` | `{ resultat: "INTEGRE" \| "ALTEREE" \| "NON_VERIFIABLE", hash, explorateur, preuve }` |
| GET | `/analyses/:id/preuve` | JSON canonique téléchargeable |

Inscription, connexion, déconnexion, renouvellement : SDK Supabase Auth, pas une route maison. L’API vérifie le jeton et lit `profiles.role`.

### Should

| Méthode | Chemin | Rôle |
| --- | --- | --- |
| GET | `/analyses?date&verdict&type&q` | Historique paginé |
| DELETE | `/analyses/:id` | Supprime fichiers et liens ; conserve l’empreinte on-chain |
| POST | `/analyses/:id/share` | `{ url }` jeton 128 bits, stocké haché |
| DELETE | `/shares/:id` | Révocation |
| GET | `/p/:token` | Public, sans contenu soumis |
| GET, PATCH | `/me` | Profil |
| DELETE | `/me` | Suppression confirmée par mot de passe |
| GET | `/me/export` | Export des données (SEC-061) |
| GET, PUT | `/admin/domaines` | Liste N1–N4 |
| PATCH | `/admin/utilisateurs/:id` | Quota, suspension |
| GET | `/admin/audit` | Journal |
| POST | `/analyses` multipart | Type `IMAGE` quand BF-008 est construit |

### Hors MVP, non exposées tant que la fonction n’existe pas

Vidéo, signalement, annotation, mode invité. Le mode invité, s’il est décidé (D-04), ajoute un jeton de portée limitée et un compteur par IP hachée, sans les routes `/me` ni l’historique.

OpenAPI est générée depuis les schémas de validation et publiée sur `/api/openapi.json` (BNF-INTER-01).

---

## 7. Modèle de données

PostgreSQL Supabase. Identifiants UUID. Dates en `timestamptz`. Les énumérations reprennent le cahier.

### Tables

**profiles** — 1:1 avec `auth.users`. `role` (`USER`, `VERIFIER`, `ADMIN`), `statut` (`ACTIF`, `SUSPENDU`), `quota_jour` (défaut 20). Créé par déclencheur à l’inscription, rôle `USER`. L’administrateur est promu par script (SEC-008).

**consents** — `user_id`, version de notice, `accepte_le`. Exigé avant la première soumission (SEC-059).

**trusted_domains** — `domaine` (clé), `niveau` (`N1`–`N4`). Lue par le worker. Modifiable par l’admin. Un domaine absent vaut N4 (RG-009).

**submissions** — contenu distinct de l’analyse (re-analyse, versions). `type`, `url_normalisee`, `texte`, `storage_path`, `contexte`, `content_hash`, `content_hash_brut` (hors sel, pour le doublon 24 h), `sel` (16 octets), `recu_le`, `purge_le`. Le texte brut et le fichier sont vidés à 30 jours. `content_hash` est conservé.

**analyses** — `submission_id`, `user_id` (nullable seulement si invité, plus tard), `statut`, `etape`, `langue`, `modele`, `version_invite`, `score_confiance`, `libelle_confiance`, `remplace_id`, `cause_echec`, `jetons_consommes`, `appels_externes`, `creee_le`, `terminee_le`.

**analysis_jobs** — `analysis_id`, `disponible_le`, `tentatives`, `verrou_jusqu_a`. File du worker.

**claims** — `analysis_id`, `texte`, `verifiable`, `rang`, `centrale`.

**sources** — `analysis_id`, `url`, `domaine`, `niveau`, `titre`, `date_publication`, `extrait_conserve`, `empreinte_texte`, `consultee_le`. L’extrait reste après disparition de la page (BF-014).

**evidences** — `claim_id`, `source_id`, `relation` (`SOUTIENT`, `CONTREDIT`, `NUANCE`, `SANS_RAPPORT`, `NON_EVALUEE`), `extrait`.

**verdicts** — `analysis_id`, `claim_id` nullable (null = verdict global), `code` (`V1`–`V6`), `explication`, `limites`.

**fingerprints** — une par analyse figée. `algorithme` (`keccak256`), `analysis_hash`, `content_hash`, `document` (JSON canonique), `calculee_le`.

**chain_txs** — `fingerprint_id`, `reseau`, `chain_id`, `contrat`, `tx_hash`, `bloc`, `horodate_bloc`, `statut`.

**share_links** — `analysis_id`, `jeton_hache`, `cree_le`, `revoque_le`.

**audit_events** — `acteur_id`, `action`, `cible`, `horodate`. 12 mois. Pas de mot de passe, pas de jeton.

**quota_counters** — `user_id`, `jour`, `nombre`.

Reportés (migration ultérieure, Could) : `reports`, `annotations`.

### Relations

- Un utilisateur a plusieurs analyses. Une analyse appartient à un contenu.
- Une analyse a plusieurs affirmations, plusieurs sources, un verdict global et un verdict par affirmation.
- Une preuve relie une affirmation et une source.
- Une analyse figée a une empreinte, qui a au plus une transaction confirmée.
- `analyses.remplace_id` pointe vers l’analyse précédente.
- Un lien de partage et des événements d’audit référencent l’analyse ou l’acteur.

### Accès (RLS)

| Donnée | Politique |
| --- | --- |
| `profiles` | L’utilisateur lit la sienne. Mise à jour du rôle : service role seulement |
| Analyses, contenus, preuves | Le propriétaire lit et supprime les siennes. Le worker écrit avec la clé serveur, qui contourne RLS |
| Partage | Lecture publique limitée à la vue « verdict, affirmations, sources », via l’API, qui vérifie le jeton. Pas de politique anonyme large sur les tables brutes |
| `trusted_domains`, `audit_events` | Lecture admin. Écriture serveur |
| Storage | Écriture serveur. Le navigateur reçoit une URL signée de courte durée seulement pour l’aperçu du propriétaire. Le partage public ne signe pas le fichier soumis |

### Empreinte de contenu (RG-006)

`content_hash = keccak256(sel || octets normalisés)`. Texte : NFC, espaces superflus retirés. Lien : schéma et hôte en minuscules, paramètres de suivi connus retirés. Fichier : octets bruts. Le sel n’est pas mis on-chain. Le hash brut, sans sel, sert uniquement au doublon de 24 h et n’est pas publié.

### Rétention

Tâche quotidienne : vider `submissions.texte` et supprimer l’objet Storage après 30 jours ; supprimer les analyses de plus de 12 mois non conservées par une obligation d’audit encore ouverte ; purger l’audit à 12 mois ; anonymiser un compte inactif 24 mois (e-mail retiré, clés mises à null). Les empreintes déjà ancrées restent. La suppression de compte fait la même dissociation (BF-003).

---

## 8. Intelligence artificielle

`LlmClient` est implémenté dans `crates/engine`. Node ne l’appelle pas. Les schémas JSON de contrôle côté API restent dans `packages/verdict` (Zod). Le moteur valide les mêmes formes avec serde avant d’écrire en base.

| Opération | Entrée | Sortie |
| --- | --- | --- |
| `extraire` | Texte normalisé, langue attendue | Affirmations, drapeau vérifiable, rang, requêtes |
| `confronter` | Affirmation, liste de passages | Relation + extrait par source |
| `rediger` | Verdicts déjà décidés par le code, preuves retenues | Explication qui cite ces sources, et limites |

Le fournisseur est une variable d’environnement (D-02 non tranchée). Un second fournisseur ou un simulateur de tests se branche sans toucher au pipeline (BNF-MAIN-02). Les tests automatiques utilisent le simulateur. Le jeu GS (30 contenus) sert à l’évaluation manuelle, pas à chaque commit.

Garde-fous :

- Aucun identifiant utilisateur dans l’appel (ACT-05).
- Seuls les passages utiles partent au fournisseur (D-17).
- Schéma invalide : 2 reprises, puis `ECHEC` (BF-010).
- Extrait absent du texte stocké : relation rejetée (BF-012).
- Modèle et version d’invite enregistrés sur l’analyse (BNF-TRAC-01).
- Jetons et nombre d’appels enregistrés (BNF-COUT-01). Plafond journalier : au-delà, les nouvelles analyses passent en `ECHEC` « plafond atteint », l’admin est averti (BF-020, scénario coût).

OCR, description d’image et transcription ne sont pas branchés tant que BF-008 et BF-009 ne sont pas ouverts. L’interface prévoit `decrireImage` et `transcrire` pour ne pas rouvrir `LlmClient`.

La confiance et le niveau des domaines ne passent pas par le LLM.

---

## 9. Blockchain

Contrat unique `ProofRegistry` sur un testnet EVM. Portefeuille relayeur côté serveur (D-12). Les utilisateurs n’ont pas de wallet.

Fonctions :

- `register(bytes32 analysisHash, bytes32 contentHash, uint16 version)` — seul le relayeur. Si `analysisHash` existe déjà, la transaction rejoue la lecture, elle n’écrase pas (RG-016).
- `getRecord(bytes32 analysisHash)` — lecture seule. Retourne hash de contenu, version, horodatage, adresse du relayeur.
- Événement `Anchored` pour l’explorateur.

Le contrat ne reçoit ni texte, ni URL, ni e-mail, ni sel (BNF-SEC-03).

### Document canonique (recommandation, le §11.4 manque)

JSON à clés triées, encodage stable, sans sel et sans texte brut :

`analysisId`, `version`, `langue`, `modele`, `versionInvite`, `verdictGlobal`, `score`, affirmations ordonnées par `rang` (texte, vérifiable, code, explication), sources ordonnées par URL (niveau, empreinte du texte), preuves (relation, extrait).  
`analysisHash = keccak256(octets canoniques)`.  
Ce choix est remplaçable le jour où le §11.4 est fourni : seul `crates/canonical` change. Le script de vérification indépendante utilise cette même caisse, pas une seconde implémentation dans l’API Node.

`ChainService.anchor` lit l’analyse figée, construit le document, écrit `fingerprints`, envoie `register`, attend la confirmation, écrit `chain_txs`, passe à `ANCREE`. Échec réseau ou gas : `ANCRAGE_EN_ATTENTE`. Un résultat n’est jamais étiqueté ancré sans `tx_hash` confirmé.

`ChainService.verify` reconstruit le document depuis la base, recalcule, appelle `getRecord`. Identique : `INTEGRE`. Enregistrement présent et hash différent : `ALTEREE`. RPC injoignable : `NON_VERIFIABLE`. Analyse pas encore ancrée : `NON_ANCREE` (correction V-07, pour ne pas la confondre avec une altération). Le client affiche l’avertissement d’intégrité ≠ véracité.

Un script Node public recalcule le hash du fichier de preuve et le compare à l’explorateur. Il ne contient pas de clé.

Tests du contrat avant la démo : enregistrement, second enregistrement refusé, lecture conforme, compte non relayeur refusé, aucun champ texte dans les événements.

---

## 10. Sécurité

| Sujet | Mise en œuvre |
| --- | --- |
| Transport | HTTPS, HSTS, TLS vers Supabase et le RPC |
| Mots de passe | Gérés par Supabase Auth (hachage dédié). Longueur minimale 10 si le projet Auth le permet (SEC-002, Should) |
| Session | Jeton court, renouvellement rotatif, révocation à la déconnexion. Cookie ou stockage selon le client Supabase, jamais de secret dans l’URL |
| Autorisation | Refus par défaut. Chaque lecture d’analyse compare `user_id` au `sub` du jeton, ou le rôle ADMIN. Vérificateur : seulement quand BF-021 existera |
| SSRF | Dans le moteur Rust, avant chaque récupération de page : refus des adresses privées, loopback et lien-local ; 5 redirections maximum ; schéma HTTP(S) seulement |
| Fichiers | Type par signature, taille max, pas de contenu actif. Bucket privé |
| Abus | 5 échecs de connexion : verrouillage Auth. Quota 20/jour/compte. Limitation de débit sur `POST /analyses` et l’inscription |
| Injection d’invite | Le texte soumis est une donnée, pas une instruction. Le simulateur de tests inclut les 2 cas du jeu GS. Les règles de verdict restent hors du modèle |
| Secrets | `.env` hors dépôt. Clé relayeur, clé LLM et clé recherche uniquement dans le moteur Rust. `service_role` sur l’API et sur le moteur, jamais dans le navigateur |
| Journal | Connexion, suppression, action admin, divergence LLM / règles. Mots de passe exclus |
| Données | Consentement enregistré. Notice avant envoi. Pas de profil des tiers mentionnés dans un message. Démo hackathon sur contenus fictifs ou publics tant que D-13 et D-22 ne sont pas closes |
| Contrat | Relayeur unique, pas de fonction de modification ni de suppression, compilation et version figées, test d’appel par un tiers |

---

## 11. Déploiement et exécution locale

```text
npm run dev:web       Vite, port 5173
npm run dev:api       Node, port 4000
cargo run -p proofnews-engine
```

Variables web : `VITE_SUPABASE_URL`, `VITE_SUPABASE_ANON_KEY`. Variables API : `SUPABASE_URL`, `SUPABASE_SERVICE_ROLE`, `PORT`. Variables moteur : `SUPABASE_URL`, `SUPABASE_SERVICE_ROLE`, `LLM_PROVIDER`, `LLM_API_KEY`, `SEARCH_API_KEY`, `RPC_URL`, `CHAIN_ID`, `RELAYER_PRIVATE_KEY`, `CONTRACT_ADDRESS`. `DAILY_ANALYSIS_CAP` est lu par l’API au dépôt du job.

Démo : mêmes briques sur les offres gratuites du cahier. Réveiller l’API avant le passage (mise en veille). Jeu de résultats précalculés chargé en base si un fournisseur tombe (BNF-DISP-01), marqués comme tels à l’écran pour ne pas les présenter comme une analyse en direct.

Charge visée : 20 utilisateurs concurrents (BNF-SCAL-03). L’API est sans état : deux instances pourront partager la même file PostgreSQL plus tard. Une instance suffit pour le MVP.

---

## 12. Ce qui est construit pour le MVP, et ce qui est seulement prévu

À réaliser pour que le parcours Must fonctionne :

- Auth, profils, consentement.
- `POST /analyses` texte et lien, quotas, doublon 24 h, jobs, statuts.
- Ingestion lien (page publique) et texte.
- Extraction, recherche, contrôle d’extraits, règles, confiance, explication.
- Page de résultat et mentions.
- Contrat, ancrage, vérification, fichier de preuve.
- PWA de coque, mobile 360 px, français.

Prévu dans le schéma et les interfaces, développé seulement si le pipeline Must passe le jalon :

- Image (Storage + OCR + description).
- Historique, partage, profil et suppression, export, écran admin.

Non construit : vidéo, signalement, annotation, invité, wallet utilisateur, mainnet, langues locales, deepfake, bot, extension, mode hors ligne des analyses.

---

## 13. Points encore ouverts

Ils ne bloquent pas le squelette ci-dessus. Ils bloquent un choix local.

| Sujet | État | Impact si ça change |
| --- | --- | --- |
| D-01 Sepolia ou Amoy | Défaut proposé Sepolia | `CHAIN_ID` et le faucet |
| D-02 fournisseur LLM | Interface seule | Adaptateur `LlmClient` |
| D-03 API de recherche | Interface seule ; Fact Check non critique | Adaptateur `SearchClient` |
| D-04 invité | Non inclus | Jeton limité + quota IP |
| D-11 liste des domaines | Table vide au départ, fichier de seed à fournir par l’équipe | Qualité des verdicts, pas la structure |
| D-14 confirmation e-mail | Laissée au réglage Supabase, facultative en démo | Parcours d’inscription |
| §11.4 document canonique | Recommandation de la section 9 | Un seul paquet Rust à remplacer, `crates/canonical` |
| D-13 / D-22 juridique | Démo en données fictives | Interdit un déploiement public, pas le développement |

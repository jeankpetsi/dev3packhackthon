# ProofNews — Synthèse fonctionnelle

Version de travail issue des documents fournis le 26 novembre 2026 (brouillon 0.1).  
Sources : *Cahier des charges fonctionnel et technique* (sections 1 à 8), *Diagrammes et vérification du Cahier 2*, *Cahier 3 — Sécurité, Tests, Planning, Coûts, Risques et Livrables* (sections 15 à 20).

Ce document formalise les besoins. Il ne définit ni l’architecture technique, ni le schéma SQL, ni les API, ni le code.

Les priorités MoSCoW ci-dessous reprennent d’abord le champ « Priorité » de chaque BF (§5). Quand le §3.3 ou le plan de coupe §17.5 disent autre chose, l’écart est signalé. Une lecture n’est pas une exigence du cahier.

---

## 1. Présentation synthétique

ProofNews est une plateforme web de vérification assistée de contenus numériques, conçue pour un hackathon (hypothèse H-01 : environ 48 h, équipe de 4). L’utilisateur soumet un lien, un texte, une image ou une vidéo courte. Le système :

1. extrait les affirmations vérifiables ;
2. recherche des sources ;
3. confronte les affirmations à ces sources ;
4. produit un verdict nuancé (6 niveaux), argumenté, sourcé, avec un niveau de confiance ;
5. ancre une empreinte de l’analyse sur une blockchain de test, pour détecter une modification ultérieure du résultat.

Public visé : grand public (WhatsApp, Facebook, TikTok), étudiants et enseignants, journalistes et vérificateurs, organisations. Langue principale du MVP : français ; anglais en second (H-05, D-07). Langues locales hors MVP.

Trois résultats qu’il ne faut pas confondre :

| Notion | Question | Ce que ProofNews produit | Ce que cela ne prouve pas |
| --- | --- | --- | --- |
| Détection de manipulation | Le média a-t-il été altéré ? | Indices (métadonnées, OCR, description), jamais une certitude | Qu’un média non signalé soit authentique, ni que son contenu soit vrai |
| Vérification factuelle | L’affirmation est-elle conforme aux sources disponibles ? | Verdict nuancé daté | Une vérité absolue |
| Preuve cryptographique | L’analyse affichée est-elle celle enregistrée à telle date ? | Hash on-chain et horodatage | La véracité de l’affirmation ou la qualité de l’analyse |

Quatre arbitrages du cahier : parcours bout en bout prioritaire sur l’étendue (texte et lien d’abord) ; pas de détecteur de deepfake promis ; la blockchain ne prouve que l’intégrité et l’horodatage ; aucune donnée personnelle ni contenu soumis n’est écrit on-chain, seulement des empreintes hashées et salées.

Échelle de verdicts (jamais présentée comme une vérité absolue) :

| Code | Libellé | Sens |
| --- | --- | --- |
| V1 | Vrai | Sources fiables disponibles concordantes |
| V2 | Plutôt vrai | Globalement exact, avec imprécision ou réserve |
| V3 | Trompeur ou sorti de son contexte | Éléments réels présentés de façon trompeuse, ou contexte manquant |
| V4 | Plutôt faux | Majoritairement contredit |
| V5 | Faux | Contredit clairement |
| V6 | Non vérifiable avec les éléments disponibles | Sources insuffisantes, contradictoires ou non fiables ; ou opinion / prédiction |

Les analyses sont asynchrones : la soumission renvoie un identifiant, le client suit l’état.

Parcours minimal que le MVP doit démontrer (§3.3) : soumission (texte, lien, image en mode allégé) → validation et file → extraction → recherche et confrontation → verdict et confiance → sauvegarde → ancrage → consultation et vérification d’intégrité. Le §3.3 ajoute aussi inscription, connexion, historique simple et partage par lien. Le §17.5 dit que seuls texte, lien, extraction, sources, verdict, confiance, sauvegarde, ancrage et vérification d’intégrité ne sont jamais coupés.

---

## 2. Acteurs et rôles

### Humains

| ID | Acteur | Responsabilités | Droits |
| --- | --- | --- | --- |
| ACT-01 | Visiteur | Respecter les conditions d’usage | Accueil, pages d’information, résultat partagé, vérification d’intégrité publique. Si D-04 est retenue : 3 analyses/jour sans historique persistant |
| ACT-02 | Utilisateur inscrit | Soumettre des contenus licites, ne pas surcharger le service | Soumettre selon quota, consulter, partager, supprimer ses analyses, gérer son profil, signaler un verdict |
| ACT-03 | Vérificateur / analyste (rôle optionnel) | Relire les signalements, annoter sans modifier l’analyse d’origine | Lire les analyses signalées, annotation versionnée, proposer une re-analyse |
| ACT-04 | Administrateur | Comptes, quotas, liste des sources de confiance, coûts, erreurs | Tous les droits de gestion et journaux d’audit. Aucune modification du contenu d’une analyse finalisée |

Hiérarchie des cas d’utilisation : Utilisateur hérite du Visiteur, Vérificateur et Administrateur héritent de l’Utilisateur.

### Systèmes externes

| ID | Acteur | Attendu du système |
| --- | --- | --- |
| ACT-05 | LLM multimodal, transcription, OCR | Données minimales, pas d’identifiant utilisateur, quotas, délais, reprises |
| ACT-06 | Recherche web, API de vérifications publiées, pages cibles | Respect des conditions, de robots.txt et des quotas ; cache |
| ACT-07 | Réseau de test EVM et nœud RPC | Transaction signée par un relayeur serveur, attente de confirmation, gestion des échecs |
| ACT-08 | PostgreSQL et stockage objet | Accès backend uniquement, chiffrement au repos si disponible, rétention |

### Matrice des droits (§4.3)

| Fonction | Visiteur | Utilisateur | Vérificateur | Administrateur |
| --- | --- | --- | --- | --- |
| Soumettre | Limité, seulement si D-04 | Oui | Oui | Oui |
| Consulter ses analyses | Non | Oui | Oui | Oui |
| Consulter une analyse partagée | Oui | Oui | Oui | Oui |
| Vérifier l’intégrité (page publique) | Oui | Oui | Oui | Oui |
| Signaler un verdict | Non | Oui | Oui | Oui |
| Annoter une analyse signalée | Non | Non | Oui | Oui |
| Gérer utilisateurs, quotas, sources de confiance | Non | Non | Non | Oui |
| Consulter le journal d’audit | Non | Non | Non | Oui |

Rôles techniques cités au Cahier 3 : `USER`, `VERIFIER`, `ADMIN`. Compte administrateur créé par script, jamais par l’API publique (SEC-008). Refus par défaut : un utilisateur ne voit que ses analyses et celles partagées (RG-018).

---

## 3. Modules fonctionnels et fonctionnalités

Regroupement par domaine. Les traitements et règles cités sont ceux du cahier.

### M1 — Comptes et sessions

- **BF-001 Inscription** (Must). E-mail, mot de passe, acceptation des conditions. Mot de passe haché (Argon2id, bcrypt en repli, SEC-001). Rôle « utilisateur ». E-mail déjà utilisé : message neutre, sans dire si le compte existe. Mot de passe faible : règles affichées. Longueur minimale proposée : 10 caractères, refus des mots de passe triviaux (SEC-002, Should). Confirmation par e-mail : non tranchée (D-14, facultative en démo).
- **BF-002 Authentification** (Must). Jeton d’accès court (15 min proposées, revendications `sub`, `role`, `exp`, algorithme imposé, refus de `none`, SEC-003) et jeton de renouvellement opaque, stocké haché, roté, révoqué à la déconnexion et à la suppression (SEC-004). 5 échecs : blocage temporaire et limitation par IP. Session invité : jeton à portée limitée, quotas, pas d’accès aux routes utilisateur (SEC-007) — seulement si D-04.
- **BF-003 Profil et suppression** (Should). Modification du profil ou suppression confirmée par mot de passe. Données personnelles supprimées ou anonymisées, fichiers supprimés, analyses dissociées du compte. Les empreintes déjà ancrées restent on-chain et ne contiennent aucune donnée personnelle. Export des données du compte : Should (SEC-061).

### M2 — Soumission et suivi

- **BF-004 Soumission** (Must). Un seul type principal : `LIEN`, `TEXTE`, `IMAGE` ou `VIDEO` (RG-001). Contexte facultatif (origine, date de réception, canal). Validation du type réel par signature de fichier, pas par l’extension (RG-002). Calcul de `contentHash`, recherche de doublon, création au statut `EN_ATTENTE`.
- **BF-005 Suivi** (Must). Étapes : réception, extraction, recherche, confrontation, verdict, ancrage, terminé ou échec. Interrogation périodique ou évènements. Mise à jour affichée au plus 3 s après le changement (BNF-PERF-04). Analyse longue : l’utilisateur peut quitter ; le traitement continue côté serveur (BNF-NET-02). Échec : cause et relance.

Règles de soumission :

- Formats : texte UTF-8 ; liens HTTP/HTTPS publics ; images JPEG, PNG, WebP ; vidéos MP4, WebM (RG-002).
- Tailles proposées : images ≤ 5 Mo ; vidéos ≤ 50 Mo et ≤ 60 s (RG-003, D-06).
- Texte ≤ 10 000 caractères ; page extraite tronquée au-delà d’un seuil, avec mention (RG-004).
- Doublon exact (empreinte brute hors sel) de moins de 24 h : proposer le résultat existant ; l’utilisateur peut forcer une nouvelle analyse, qui crée une version liée (RG-007). Doublon perceptuel d’image : Could.
- Quotas de démo, ajustables par l’administrateur : 5 affirmations max par analyse ; 5 sources retenues max par affirmation ; 3 analyses/jour/invité (IP hachée) ; 20/jour/utilisateur (RG-005, RG-008). Dépassement : refus avec date de réinitialisation.
- Lien interne, schéma non HTTP/HTTPS, ou adresse privée : rejet (protection SSRF). Redirections suivies au plus à 5 (BF-006).

### M3 — Normalisation selon le type

- **BF-006 Lien ou article** (Must). Normaliser l’URL, récupérer la page (délai, taille max), extraire texte principal, titre, auteur, date, domaine, évaluer la fiabilité du domaine (RG-009), transmettre à l’extraction. Page protégée ou réseau social illisible : demander le texte ou une capture. Pas d’aspiration automatique des plateformes.
- **BF-007 Texte ou message transféré** (Must). Nettoyage, détection de langue, signaux rhétoriques d’alerte (urgence, appel au partage, absence de source) à titre indicatif, sans valeur de preuve, puis extraction. Langue non supportée : analyse tentée avec avertissement. Aucun élément factuel : V6 « opinion ou non factuel ».
- **BF-008 Image, mode allégé** (Should, « MVP allégé »). Métadonnées EXIF/XMP, OCR, description multimodale, indices visuels sans conclure à une manipulation, recherche d’occurrences antérieures si un service existe. Absence de métadonnées : mention que c’est fréquent après un partage, pas un indice en soi. Recherche inversée indisponible : le dire. Le verdict factuel porte sur l’affirmation associée (légende, texte incrusté, contexte), pas sur « l’authenticité » de l’image.
- **BF-009 Vidéo courte** (Could). Audio, transcription, images clés, puis traitement comme texte et image. Pas de parole : images et texte incrusté seulement. Vidéo hébergée : demander le fichier ou la transcription. Échec de transcription : poursuite sur les images avec avertissement. Aucune détection de deepfake annoncée.

Pages non publiques (paywall, groupes privés) : non analysables (H-08). Sites pouvant bloquer la collecte (C-06).

### M4 — Extraction des affirmations

- **BF-010** (Must), module IA. Segmenter, extraire (sujet, prédicat, lieu, date, chiffres), qualifier vérifiable ou non (opinion, prédiction), limiter à 5 affirmations prioritaires, produire 2 à 4 requêtes de recherche par affirmation. Sortie JSON validée par schéma. Sortie non conforme : 2 nouvelles tentatives puis échec. Aucune affirmation vérifiable : V6 motivé. Trop d’affirmations : priorisation et mention de celles non traitées.

### M5 — Recherche documentaire

- **BF-011** (Must). Pour chaque affirmation : API de vérifications déjà publiées et recherche web, filtrage (doublons, domaines interdits, hors sujet), récupération du texte, niveau de fiabilité, conservation de l’URL, de la date de consultation, d’un extrait court et de l’empreinte du texte. Peu de résultats : le dire. Source inaccessible : signalée, non utilisée. Quota de recherche : mode dégradé avec moins de sources et un avertissement. Panne totale : échec et relance.

Niveaux de domaine (RG-009), liste curatée de 30 à 50 domaines (D-11), jamais décidés par le LLM seul. Absent de la liste : N4.

| Niveau | Exemples donnés par le cahier |
| --- | --- |
| N1 | Vérificateurs reconnus, institutions officielles, publications scientifiques |
| N2 | Médias d’information établis, agences |
| N3 | Autres sites identifiés (blogs, organisations) |
| N4 | Inconnus, réseaux sociaux, forums, sites anonymes |

Indépendance (RG-010) : même domaine ou même dépêche = une seule source indépendante.

### M6 — Confrontation, verdict, confiance

- **BF-012 Confrontation** (Must). Pour chaque couple affirmation / source : `SOUTIENT`, `CONTREDIT`, `NUANCE`, `SANS_RAPPORT`, plus un extrait tiré du texte de la source. L’extrait doit exister dans le texte récupéré ; sinon la relation est rejetée (garde anti-hallucination). Sources contradictoires : incohérence signalée, verdict prudent. Sortie non conforme : `NON_EVALUEE` après nouvelle tentative.
- **BF-013 Verdict** (Must). L’IA propose un verdict par affirmation. Les règles RG-011 à RG-014 s’appliquent de façon déterministe en dehors du LLM et prévalent en cas de divergence (divergence journalisée). Verdict global agrégé. Explication dont chaque phrase factuelle renvoie à une source. Statut `VERDICT_PRODUIT`.
- **BF-015 Confiance** (Must). Score 0–100 et libellé Faible / Moyen / Élevé. Ce n’est pas une probabilité que l’affirmation soit vraie, ni un score produit par le LLM. Formule heuristique RG-013, à calibrer (D-16). V6 : confiance affichée « sans objet », avec ce qui manque. Donnée manquante : plafond « Faible ».

Règles de verdict (RG-011, RG-012, RG-014) :

- V1 ou V2 : au moins 2 sources indépendantes N1–N2 qui soutiennent, et aucune source N1–N2 qui contredit.
- V4 ou V5 : au moins 2 sources indépendantes N1–N2 qui contredisent. V5 : contradiction directe et sans nuance.
- V3 : éléments réels, mais contexte, date, lieu ou chiffre altérés.
- Sinon V6.
- Verdict global = le plus défavorable parmi les affirmations centrales. Forte divergence entre affirmations centrales : V3 ou V6. Aucune affirmation vérifiable : V6.
- V6 obligatoire aussi si : aucune source N1–N2 pertinente ; contradiction non tranchable ; opinion ou prévision ; langue hors périmètre sans traduction fiable ; échec partiel d’un service critique. Le système explique ce qui manque.

Confiance (RG-013) : `C = 100 × (0,35·A + 0,25·F + 0,20·K + 0,10·R + 0,10·I)`. A = accord, F = fiabilité moyenne (N1=1, N2=0,75, N3=0,4, N4=0,1), K = couverture, R = fraîcheur, I = nombre de sources indépendantes / 3 plafonné à 1. Pénalités : −20 source unique, −15 contradiction non résolue, −10 image ou vidéo. Faible < 40, Moyen 40–69, Élevé ≥ 70. Mention obligatoire « indicateur heuristique ».

### M7 — Présentation du résultat

- **BF-014** (Must). Verdict, explication, affirmations, sources pour et contre, extraits, relations, niveaux de fiabilité, date de consultation. Source devenue indisponible : l’extrait conservé et la date restent affichés. Analyse non terminée : retour vers le suivi.
- Mentions obligatoires sur chaque page de résultat (RG-019) : date d’analyse ; « Résultat produit avec l’aide de l’IA, fondé sur les sources disponibles à cette date, non définitif » ; « L’ancrage blockchain garantit l’intégrité, pas la véracité ».
- Le verdict ne repose pas sur la seule couleur (BNF-ACC-02). Parcours accueil, soumission, résultat visé WCAG 2.2 niveau AA (BNF-ACC-01).

### M8 — Historique et partage

- **BF-016 Historique** (Should dans §5 ; « historique simple » inclus au MVP par le §3.3). Liste paginée, filtres date / verdict / type, recherche, ouverture, suppression. Suppression : fichiers et liens de partage supprimés ; empreinte on-chain conservée. Le §17.5 autorise de couper les filtres et de ne garder qu’une liste simple.
- **BF-019 Partage** (Should dans §5 ; inclus au MVP par le §3.3). Lien public en lecture seule, jeton non devinable de 128 bits stocké haché, révocable (SEC-009), plus un résumé texte et une image de carte. Contenu sensible : le contenu soumis n’est pas exposé, seulement verdict, affirmations et sources. Lien révoqué : plus consultable. Le §17.5 autorise de couper le partage ; la vérification publique par hash reste alors disponible.

### M9 — Intégrité blockchain

- **BF-017 Ancrage** (Must). Après `VERDICT_PRODUIT` : document canonique, keccak256, transaction `register` par le seul relayeur (RG-016), attente de confirmation, enregistrement du hash de transaction, du numéro de bloc et de l’horodatage, statut `ANCREE`. Réseau indisponible : `ANCRAGE_EN_ATTENTE`, au plus 5 tentatives ; le résultat reste consultable avec la mention « non encore ancré ». Empreinte déjà enregistrée : lecture de l’existant, pas de réécriture. Fonds ou nonce en échec : alerte administrateur. Jamais présenter comme ancré ce qui ne l’est pas. Portefeuille utilisateur hors MVP (D-12 : relayeur serveur). Réseau de test sans valeur monétaire (H-04). D-01 recommande Polygon Amoy, repli Sepolia ; la note de vérification et le Cahier 3 penchent vers Sepolia comme défaut à cause des faucets. Décision non figée.
- **BF-018 Vérification** (Must). Recalcul de l’empreinte à partir des données stockées, lecture seule du contrat, comparaison. Résultats RG-017 : `INTEGRE`, `ALTEREE`, `NON_VERIFIABLE`. Réseau injoignable : toujours `NON_VERIFIABLE`, jamais `INTEGRE` par défaut. Fichier de preuve JSON téléchargeable et script de recalcul indépendant. Avertissement : l’intégrité ne garantit pas la véracité.
- Sel : 16 octets aléatoires par contenu privé (D-10). Empreinte de contenu : `keccak256(sel || contenu normalisé)` (RG-006). Normalisation : texte Unicode NFC et espaces ; URL schéma + hôte en minuscules, paramètres de suivi connus retirés ; fichier = octets bruts.
- Une correction ne modifie pas l’analyse figée : nouvelle analyse liée (`remplaceId`), ancienne marquée « remplacée » et qui reste consultable (RG-018, RG-020). La nouvelle version est ancrée à son tour.

Statuts d’analyse : `EN_ATTENTE`, `EN_COURS`, `VERDICT_PRODUIT`, `ANCRAGE_EN_ATTENTE`, `ANCREE`, `ECHEC`.

### M10 — Administration et contestation

- **BF-020 Administration** (Should). Utilisateurs, quotas, statistiques, état des services externes, consommation, liste des sources de confiance, journal d’audit. Suspension ou réactivation de compte. Alerte de coût : suspension temporaire des analyses non essentielles. Chaque action est journalisée. Le §17.5 autorise de remplacer l’interface par un fichier de configuration de la liste des sources.
- **BF-021 Signalement et annotation** (Could). Motif, file, annotation ou nouvelle analyse. L’originale n’est jamais modifiée. Signalement abusif : rejet motivé. Le Cahier 3 lie ce mécanisme au droit de contestation d’un traitement automatisé.

### Hors de ces modules, mais exigé

Journal d’audit des connexions, suppressions et actions d’administration (BNF-TRAC-02), 12 mois. Chaque analyse terminée enregistre modèle, version d’invite, date, sources, empreintes, jetons consommés et nombre d’appels (BNF-TRAC-01, BNF-COUT-01). Consentement explicite journalisé avant la première soumission, retrait possible (SEC-059). Point de contact pour accès, rectification, opposition, suppression, réponse sous un mois (SEC-060).

---

## 4. Priorisation MoSCoW

Priorité écrite dans le cahier, puis lecture pour le MVP de 48 h. Justification : le §17.5 fixe ce qui ne peut pas être retiré sans que le produit cesse de faire ce pour quoi il existe (verdict sourcé dont l’intégrité est vérifiable). Le reste améliore le parcours ou la démonstration, mais le pipeline texte/lien tient sans lui.

### Must have — périmètre sans lequel la mission n’est pas remplie

| Fonction | Pourquoi c’est indispensable |
| --- | --- |
| BF-001, BF-002 | Priorité explicite Must. Le parcours 48 h suppose un compte. La variante 24 h sans compte est un plan de repli, pas le MVP de référence |
| BF-004, BF-005 | Entrée et suivi du traitement asynchrone. Sans eux, pas de parcours |
| BF-006, BF-007 | Seuls types pour lesquels la chaîne affirmation → sources → verdict est tenue pour réalisable dans le délai |
| BF-010, BF-011, BF-012, BF-013, BF-015 | Cœur de la vérification. Les règles de verdict sont hors du LLM |
| BF-014 | Le verdict n’a de valeur que si les preuves sont montrées (objectif du projet) |
| BF-017, BF-018 | Objectif OBJ-05 / OBJ-06. Le §17.5 interdit de les couper |

Le mode invité (D-04) n’est pas Must : c’est une décision encore ouverte, avec quota de 3 analyses/jour et sans historique.

### Should have — importants, reportables

| Fonction | Justification du report |
| --- | --- |
| BF-003 Profil et suppression | Nécessaire avant un public réel (loi 2019-014), pas pour démontrer le pipeline. Le cahier le classe Should |
| BF-008 Image allégée | Le §3.3 l’inclut à l’étape 1, mais la priorité écrite est Should et le §17.5 la coupe en 4e. Mode indices seulement, pas de certitude |
| BF-016 Historique | Should au §5, « simple » au §3.3. Les filtres sont coupables (§17.5, ordre 5). Une liste simple suffit si on le garde |
| BF-019 Partage par lien | Should au §5, cité au §3.3, coupable en 3e. La vérification publique par hash reste Must même sans ce lien |
| BF-020 Administration | Should. En repli : liste de sources dans un fichier, pas d’interface |
| SEC-002 Politique de mot de passe renforcée | Marquée Should |
| SEC-061 Export des données | Marqué Should |
| Interface anglais | H-05 / D-07 : anglais secondaire ; les libellés doivent être externalisés (BNF-UX-04), sans que l’anglais bloque le français |

### Could have — valeur ajoutée si le temps le permet

| Fonction | Justification |
| --- | --- |
| BF-009 Vidéo | D-06 et §3.4 : reportée ; démonstration préenregistrée possible. Coupée en premier (§17.5) |
| BF-021 Signalement, annotation, re-analyse | Rôle vérificateur optionnel. Coupé avec l’administration |
| Doublon perceptuel d’image | Explicitement Could (RG-007) |
| SEC-008 MFA administrateur | Explicitement Could |
| SEC-013 Chiffrement applicatif du texte soumis | Could, seulement si l’hébergeur ne chiffre pas au repos |
| Recherche inversée d’image | Uniquement « si service disponible » (BF-008), pas un engagement |

### Won’t have (for now) — exclus du MVP (§3.4 et perspectives §3.5)

- Détection de deepfakes par modèle entraîné, et toute promesse de certitude sur l’authenticité d’un média.
- Analyse vidéo complète au-delà de l’extraction audio / images clés.
- Applications natives, extension de navigateur, bot WhatsApp ou Telegram.
- Portefeuille côté utilisateur, paiements, déploiement mainnet.
- Langues locales (éwé, kabiyè, etc.).
- Modération collaborative ou communautaire.
- Analyse en temps réel de flux de réseaux sociaux.
- Regroupement d’empreintes par arbre de Merkle, C2PA, réseau de vérificateurs partenaires, attestation par signature, API publique pour médias : horizons court, moyen ou long terme, pas le MVP.

### Écarts de priorité à trancher par l’équipe

Le cahier n’est pas univoque. BF-008, BF-016 et BF-019 sont Should au §5, mais le §3.3 les met dans le MVP de démonstration, et le §17.5 les autorise à sauter si le jalon H16 n’est pas tenu. La synthèse retient le champ Priorité du §5, et traite le §3.3 comme le scénario cible si le pipeline Must est déjà démontrable.

---

## 5. Entités métier et relations

Issues du diagramme de classes (§8.2) et de la note qui l’accompagne. Attributs cités par le cahier, pas un schéma de base.

| Entité | Rôle |
| --- | --- |
| Utilisateur | E-mail, mot de passe haché, rôle, statut de compte, date de création |
| ContenuSoumis | Type, URL normalisée, texte, chemin de fichier, contexte, contentHash, date de réception. Distinct de l’analyse pour permettre plusieurs analyses du même contenu |
| Analyse | Statut, langue, modèle IA, version d’invite, score de confiance, dates. Peut remplacer une analyse précédente |
| Affirmation | Texte, vérifiable ou non, rang, caractère central |
| Source | URL, domaine, niveau de fiabilité, titre, date de publication |
| Preuve | Association affirmation–source : relation (soutient, contredit, nuance, sans rapport), extrait, empreinte du texte source, date de consultation |
| Verdict | Portée (globale ou par affirmation), code V1–V6, explication, limites |
| EmpreinteCryptographique | Algorithme, valeur, document canonique, date de calcul. Une par analyse figée |
| TransactionBlockchain | Réseau, adresse du contrat, hash, numéro de bloc, horodatage, statut |
| LienPartage | Jeton haché, création, révocation |
| Signalement | Motif, statut, émetteur, analyse visée |
| Annotation | Texte, auteur, signalement concerné |
| JournalAudit | Action, cible, auteur, horodatage |

Relations :

- Un utilisateur demande zéro à plusieurs analyses. Une analyse a zéro ou un demandeur (invité possible).
- Un contenu est analysé par zéro à plusieurs analyses.
- Une analyse contient ses affirmations et produit un ou plusieurs verdicts (global et par affirmation).
- Une affirmation s’appuie sur des preuves ; chaque preuve cite une source. Une affirmation reçoit au plus un verdict.
- Une analyse est figée par au plus une empreinte, enregistrée dans au plus une transaction.
- Une analyse peut en remplacer une autre.
- Une analyse est partagée via des liens et peut recevoir des signalements.
- Un signalement reçoit des annotations rédigées par un utilisateur.
- Un utilisateur est l’auteur éventuel d’entrées de journal.

Le diagramme entités-relations du Cahier 2 (figure 9) est une image. Le texte du §14.2 n’est pas dans les PDF fournis. Les noms lisibles recoupent les classes ci-dessus (utilisateur, contenu, analyse, affirmation, source, preuve, verdict, empreinte, transaction, partage, signalement, annotation, journal) et ajoutent des entités de référence visibles sur la figure : domaine de confiance, et des tables d’énumération (rôle, statut, type, code de verdict). Le détail des cardinalités de cette figure n’est pas retranscrit ici, l’image étant trop petite pour être citée sans risque d’erreur.

Durées (RG-015, D-09, §15.12) : fichiers et texte brut 30 jours ; analyses 12 mois ou jusqu’à suppression par l’utilisateur ; compte jusqu’à suppression, ou anonymisation après 24 mois d’inactivité ; journaux techniques 30 à 90 jours ; audit 12 mois ; empreintes on-chain permanentes. IP invitée : hachée avec sel rotatif, 48 h.

---

## 6. Parcours utilisateurs

### P1 — Vérifier un texte ou un lien (parcours de démonstration)

Acteur : utilisateur inscrit, ou visiteur si D-04. Au plus 3 actions de l’accueil à l’envoi (OBJ-01, BNF-UX-01).

1. Inscription ou connexion si pas de session (UC-01).
2. Choix du type, saisie, contexte facultatif, consentement avant envoi (SEC-059).
3. Validation, empreinte, recherche de doublon. Doublon récent : consulter l’existant ou forcer une nouvelle analyse.
4. Analyse créée `EN_ATTENTE`, identifiant renvoyé, tâche en file.
5. Suivi des étapes. Le client peut se déconnecter : le worker continue.
6. Selon le type : page web ou texte nettoyé, puis extraction.
7. Si aucune affirmation vérifiable : V6 motivé, sans recherche.
8. Sinon, pour chaque affirmation retenue : requêtes, sources, niveau N1–N4, confrontation, contrôle des extraits.
9. Règles déterministes, score de confiance, explication sourcée, statut `VERDICT_PRODUIT`.
10. Document canonique, transaction relayeur. Confirmée : `ANCREE`. Sinon : `ANCRAGE_EN_ATTENTE` et nouvelles tentatives. Le résultat est déjà consultable.
11. Page de résultat avec mentions obligatoires. Vérification d’intégrité : `INTEGRE`, `ALTEREE` ou `NON_VERIFIABLE`.

Objectif de durée : analyse texte ou lien ≤ 2 000 mots terminée en ≤ 90 s dans 90 % des cas, ancrage inclus ou différé (BNF-PERF-03).

### P2 — Consulter et faire vérifier par un tiers

Le propriétaire ouvre le résultat, déplie les affirmations, ouvre les sources. S’il active le partage (Should), un tiers sans compte lit verdict, affirmations et sources, pas forcément le contenu soumis. Tout tiers peut vérifier l’intégrité sur la page publique et, en alternatif, télécharger le fichier de preuve et le recalculer hors de la plateforme.

### P3 — Image (Should) et vidéo (Could)

Même enchaînement après une normalisation différente. Image : métadonnées, OCR, description, indices prudents, puis affirmations issues de la légende, du texte incrusté et du contexte. Vidéo : audio, transcription, images clés, fusion des affirmations. Pénalité de confiance −10. Pas de verdict d’authenticité du média.

### P4 — Contestation (Could)

L’utilisateur signale un motif. Le vérificateur annote ou demande une nouvelle analyse. Nouvelle version liée et ancrée. L’ancienne reste, marquée remplacée. L’administrateur ne réécrit pas une analyse figée.

### P5 — Exploitation (Should)

L’administrateur ajuste quotas et liste de confiance, suspend un compte, lit l’audit. Alerte de coût : couper les analyses non essentielles. En mode coupé : ces gestes se font hors interface.

### Cas d’utilisation (§8.1)

UC-01 s’inscrire / se connecter ; UC-02 soumettre ; UC-03 suivre ; UC-04 consulter preuves ; UC-05 historique ; UC-06 partager ; UC-07 vérifier l’intégrité ; UC-08 signaler ; UC-09 annoter ou relancer ; UC-10 administrer ; UC-11 analyser (include de UC-02) ; UC-12 ancrer (include de UC-11). UC-06, UC-07 et UC-08 étendent UC-04.

---

## 7. Interactions et dépendances entre modules

Ordre de dépendance du pipeline, tel que les séquences SEQ-01 à SEQ-03 et le diagramme d’activités le fixent :

`M1 session` → `M2 soumission` → `M3 normalisation` → `M4 extraction` → `M5 recherche` → `M6 verdict` → `M7 affichage` et, en parallèle après figeage, `M9 ancrage`. `M8` et `M10` s’appuient sur une analyse déjà créée. `M9` vérification relit `M6`/`M7` et le contrat.

| Module | Dépend de | Bloque si absent |
| --- | --- | --- |
| M2 Soumission | Quotas, formats, empreinte | Tout le pipeline |
| M3 Lien / texte | M2 | M4 pour ces types |
| M3 Image / vidéo | M2, services OCR / multimodal / transcription | Seulement ces types. Le pipeline texte/lien n’en dépend pas |
| M4 Extraction | Texte exploitable, LLM, schéma de sortie | M5 et M6. Sans affirmation : sortie directe en V6 |
| M5 Recherche | M4, API de recherche, pages publiques, liste N1–N4 | Verdict sourcé. Mode dégradé si quota, échec si panne totale |
| M6 Verdict | M5 et les règles RG-011 à RG-014, qui ne dépendent pas du LLM | M7 et M9. M9 n’ancre qu’un verdict figé |
| M7 Affichage | M6 | Consultation. Peut afficher un résultat non encore ancré |
| M9 Ancrage | M6 figé, relayeur approvisionné, RPC, contrat | Vérification `INTEGRE`. N’empêche pas la consultation |
| M8 Historique / partage | M1 et une analyse terminée | Rien du pipeline |
| M10 Admin / signalement | M1 rôles, liste de sources utilisée par M5 | Rien du pipeline si la liste existe en fichier |
| M1 Comptes | — | Historique nominatif, quotas par compte, signalement. Le repli 24 h s’en passe via session invité |

Dépendances externes critiques (C-04, C-05) : quotas LLM et recherche ; testnet et faucet. Reprise : 3 essais à délai croissant pour les services externes (BNF-DISP-02). Analyses `EN_COURS` reprises après redémarrage du worker (BNF-DISP-03). Plan B de démonstration : jeu de résultats précalculés (BNF-DISP-01).

Cache : réutiliser sources et résultats récents (BNF-COUT-03, RG-007) pour limiter le coût. Plafonds par utilisateur et plafond journalier global (BNF-COUT-02). Modèle économique pour l’extraction, modèle plus capable seulement pour la synthèse si pertinent (BNF-COUT-04).

---

## 8. Besoins en intelligence artificielle

Exigences explicites. Le fournisseur n’est pas choisi (D-02) : un seul fournisseur derrière une interface, remplaçable par configuration (BNF-MAIN-02). Hypothèse H-03 : API multimodale et recherche web disponibles. Toutes les sorties IA sont du JSON validé par schéma avant usage (BNF-INTER-02). Deux tentatives max si le schéma est invalide (BF-010).

| Fonction | Entrées | Résultat attendu | Ce que le LLM ne décide pas |
| --- | --- | --- | --- |
| BF-007 | Texte nettoyé | Langue, signaux d’alerte indicatifs | La valeur de preuve de ces signaux |
| BF-008 | Image, légende, contexte | Description, indices visuels prudents, texte OCR | Une conclusion de manipulation ou d’authenticité |
| BF-009 | Audio, images clés | Transcription, puis mêmes sorties que texte et image | Une détection de deepfake |
| BF-010 | Texte exploitable | Affirmations autonomes et neutres, qualification vérifiable / non, rang, requêtes | Le nombre max (5) et le schéma |
| BF-012 | Affirmation + passages sources | Relation et extrait justificatif | L’acceptation de l’extrait : il doit être retrouvé dans la source stockée |
| BF-013 | Table de confrontation | Proposition de verdict et explication dont chaque phrase factuelle cite une source | Le verdict final : RG-011 à RG-014 prévalent |

Pas d’appel LLM pour : le niveau de fiabilité des domaines (RG-009), le score de confiance (RG-013), l’empreinte et l’ancrage, l’autorisation.

Contraintes d’appel : pas d’identifiant utilisateur envoyé au fournisseur ; minimiser les passages transmis (Cahier 3, JL-02, D-17) ; journaliser modèle et version d’invite (BNF-TRAC-01). Les contenus peuvent contenir des données de tiers : pas de profilage (SEC-037). Transfert hors CEDEAO possible : consentement explicite, et sujet juridique non clos (V-06, D-13).

Le cahier ne fixe ni le texte des invites, ni le modèle, ni les seuils de température. Ces éléments sont absents, pas à inventer.

---

## 9. Exigences non fonctionnelles qui contraignent la conception

Objectifs de projet proposés, à valider (D-15), pas des normes.

| Domaine | Exigence explicite | Référence |
| --- | --- | --- |
| Performance | Pages statiques et tableau de bord utiles en ≤ 3 s sur mobile moyen. Endpoints hors IA : médiane ≤ 500 ms, 95e centile ≤ 1,5 s. Analyse texte/lien ≤ 90 s dans 90 % des cas. Suivi ≤ 3 s. Page de résultat ≤ 1 Mo hors images de contenus | BNF-PERF-01 à 04, BNF-NET-01 |
| Charge | 20 utilisateurs concurrents. Backend sans session en mémoire locale. Workers dont le nombre est configurable. Pour le MVP, le worker peut être une tâche du même processus | BNF-SCAL-01 à 03, §18.4 |
| Disponibilité | Pas d’interruption pendant la démo ; résultats précalculés de secours. Mode dégradé explicite. 3 reprises. Reprise des analyses en cours | BNF-DISP-01 à 03 |
| Réseau | Soumission relançable. Analyse poursuivie si le client coupe. Échec d’envoi de fichier : reprise ou message clair. Compression gzip ou brotli | BNF-NET-02 à 04, C-08, H-06 |
| Sécurité | HTTPS, HSTS, TLS 1.2+ y compris vers la base, le stockage et le RPC. Mots de passe hachés. Jetons comme en §2. Secrets hors dépôt et hors navigateur. OWASP Top 10 (édition 2025 visée par le Cahier 3) et OWASP Top 10 for LLM. Erreurs sans pile ni détail interne, format uniforme code / message / details / requestId | BNF-SEC, BNF-ERR, SEC-010 à 014 |
| Confidentialité | Aucune donnée personnelle on-chain. Contenus pouvant concerner des tiers, sans identification. Consentement avant envoi. Loi togolaise n° 2019-014, déclaration IPDCP ou démonstration à données fictives (D-22). Transfert hors du Togo à instruire (JL-02). Relecture juridique bloquante avant tout public réel (D-13) | §15.11, V-06 |
| Intégrité | Hash salé, ancrage une seule fois, contrat en ajout seulement, vérification qui échoue fermé | RG-016, RG-017, SEC sur le contrat |
| Accessibilité et UX | WCAG 2.2 AA sur les parcours principaux, clavier, lecteur d’écran, contraste, libellé en plus de la couleur. Français, i18n. Avertissement sur 100 % des résultats. ≥ 80 % de testeurs (échantillon ≥ 5) reformulent correctement le verdict | BNF-UX, BNF-ACC |
| Compatibilité | Deux dernières versions majeures de Chrome, Firefox, Safari, Edge. Largeur dès 360 px. Lancement local par conteneurs | BNF-PORT |
| Interopérabilité | API REST documentée (OpenAPI). JSON IA schématisé. Contrat compatible EVM (explorateurs, bibliothèques) | BNF-INTER |
| Maintenabilité | Modules IA, recherche et blockchain isolés derrière des interfaces. Couverture des modules critiques ≥ 60 % (objectif). README, OpenAPI, guide de déploiement | BNF-MAIN |
| Coût | Traçage par analyse, plafonds, cache, choix du modèle selon la tâche | BNF-COUT |
| Preuve | Aucun verdict présenté comme une vérité absolue | C-09 |

Hébergement cité comme options gratuites, pas comme choix figé (D-08, D-20) : frontend type Vercel, backend type Render avec mise en veille, PostgreSQL managé, Supabase (500 Mo, 1 Go de fichiers, pause après une semaine d’inactivité) ou Neon, fichiers type R2. Il faut un réchauffage avant la démo.

La PWA n’est pas exigée dans les trois documents lus. Le cahier demande une web responsive légère, tolérante aux coupures, pas un service worker ni une installation. Le contexte « React PWA » vient de la demande de l’équipe, pas du cahier.

Écart de pile, à ne pas trancher dans cette synthèse : la figure 8 du Cahier 2 dessine un navigateur Next.js, une API FastAPI, un worker, PostgreSQL, un stockage objet, un module IA, un module recherche et un ChainService vers un contrat `ProofRegistry`. Le §18.1 autorise « React ou Next.js » et « Python ou Node.js ». Le contexte d’équipe (React, Node.js, Supabase) est compatible avec cette alternative, pas avec la figure seule. Supabase est une option d’hébergement du §18.4, pas le socle fonctionnel imposé.

---

## 10. Périmètre fonctionnel minimal du MVP

Modules Must, et seulement eux, pour le hackathon de référence (48 h) :

1. **Comptes et sessions** — BF-001, BF-002. Sans mode invité tant que D-04 n’est pas décidée.
2. **Soumission et suivi** — BF-004, BF-005, limités à lien et texte.
3. **Normalisation lien et texte** — BF-006, BF-007.
4. **Extraction** — BF-010.
5. **Recherche et classement des sources** — BF-011, avec liste de confiance même réduite à un fichier.
6. **Confrontation, règles de verdict, confiance** — BF-012, BF-013, BF-015.
7. **Page de preuves** — BF-014, mentions RG-019.
8. **Ancrage et vérification publique** — BF-017, BF-018, relayeur serveur, testnet.

Hors de ce minimum, même s’ils sont souhaitables pour la démo du §3.3 : image allégée, historique simple, partage par lien, profil et suppression, administration. Vidéo et contestation restent Could. Tout le §3.4 reste exclu.

Critère de succès du parcours : contenu soumis, au moins une affirmation pertinente sur le jeu de test, verdict avec justification, sources ou aveu de leur absence, niveau de confiance, hash enregistré pour chaque analyse terminée, altération détectable, vérification sans compte, avertissement visible, V6 quand les preuves manquent (OBJ-01 à OBJ-07).

---

## 11. Points ambigus, contradictions, manques

### Documents manquants

Le cahier fonctionnel fourni s’arrête à la section 8 (page 56). Les sections 9 à 14 (architecture, intégration IA, blockchain, interfaces, API, modèle de données) sont annoncées au sommaire et citées par le Cahier 3, mais leur texte n’est pas dans les PDF fournis. Seuls subsistent : les figures 8 et 9, et des renvois (document canonique §11.4, script §11.6, schéma d’API §13, OpenAPI). Toute conception qui dépend du détail de ces sections doit attendre ce texte. Cette synthèse ne le reconstitue pas.

### Décisions ouvertes

D-01 réseau (Amoy recommandé, puis note V-01 et Cahier 3 en faveur de Sepolia). D-02 fournisseur LLM. D-03 service de recherche et Fact Check Tools API (alpha, non critique, mode dégradé déjà prévu, V-03). D-04 mode invité. D-05 durée réelle. D-06 vidéo. D-07 langues. D-08 / D-20 hébergement. D-09 rétention. D-11 liste initiale des domaines. D-13 relecture juridique. D-14 confirmation e-mail. D-15 seuils non fonctionnels. D-16 calibration de RG-013. D-17 minimisation des envois au LLM. D-18 jeu d’évaluation GS (30 contenus). D-22 déclaration IPDCP ou démo fictive. Le registre s’arrête à D-13 alors que D-14 à D-16 sont citées (V-07).

### Contradictions internes

- BF-008, BF-016, BF-019 : Should au §5, inclus dans le MVP au §3.3, coupables au §17.5.
- SEQ-03 : une empreinte absente ou différente est renvoyée `ALTEREE`. RG-017 et la note V-07 distinguent l’absence (analyse non ancrée) de la différence (altération). Le résultat `NON_ANCREE` proposé par V-07 n’est pas dans RG-017.
- BF-014 : redirection vers le suivi si l’analyse n’est pas terminée. La note V-07 dit que l’API répond 409 et que l’interface traduit ce code. Les deux ne sont pas alignées.
- Identifiants parfois écrits sans tiret (`BF016`, `OBJ01`).
- Figure 8 : Next.js et FastAPI. §18.1 : React ou Next.js, Python ou Node.js.
- D-01 Amoy « recommandé » contre le constat V-01 (faucet officiel déprécié) et le Cahier 3 qui retient Sepolia pour les tests.

### Informations absentes ou seulement qualitatives

- Pas de maquettes ni de liste d’écrans détaillée (les interfaces sont au §12, non fourni).
- Pas de liste nominative des 30 à 50 domaines de confiance.
- Pas de texte des invites, ni de choix de modèle.
- Pas de formule du document canonique (§11.4 absent).
- Pas de statistiques sourcées sur le besoin (le cahier l’interdit tant qu’une source n’est pas citée).
- Quotas, tailles, durées et seuils de performance sont des valeurs proposées.
- Applicabilité de l’arrêté cybersécurité 2022-040 à ProofNews : « à évaluer ».
- Durée de conservation des sauvegardes hébergeur : à confirmer.
- PWA, service worker, notifications push : non spécifiés.
- Le rôle vérificateur est « optionnel » sans critère d’activation.

### Recommandation de lecture, distincte d’une exigence

Pour préparer la conception, figer d’abord les décisions qui changent le périmètre : D-04 (invité ou non), le sort de l’image (étape 1 du §3.3 ou coupe n°4), et le réseau de test. Le pipeline Must du §10 peut être conçu sans ces trois réponses, à condition de laisser un point d’extension pour l’image et pour la session invité.

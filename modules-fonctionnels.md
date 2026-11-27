# Besoins fonctionnels par module

Oui. Le cahier des charges demande une architecture par modules.

La section 5 regroupe déjà les besoins en domaines (comptes, soumission, lien, texte, image, vidéo, extraction, recherche, confrontation, verdict, preuves, confiance, historique, blockchain, partage, administration). L’exigence BNF-MAIN-01 impose en plus d’isoler les modules d’intelligence artificielle, de recherche documentaire et de blockchain derrière des interfaces. C’est ce découpage qui est repris dans `architecture.md`.

Les lignes vertes sont les besoins de priorité **Must have**. Les autres priorités sont celles écrites au §5 du cahier.

<table>
  <thead>
    <tr>
      <th>Module</th>
      <th>Besoin</th>
      <th>Contenu du besoin</th>
      <th>Priorité</th>
    </tr>
  </thead>
  <tbody>
    <tr style="background-color:#bbf7d0">
      <td rowspan="3">M1 — Comptes et sessions</td>
      <td>BF-001</td>
      <td>Inscription par e-mail et mot de passe, mot de passe haché, rôle utilisateur</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-002</td>
      <td>Connexion, jeton d’accès, renouvellement, déconnexion, blocage après 5 échecs</td>
      <td>Must</td>
    </tr>
    <tr>
      <td>BF-003</td>
      <td>Consultation et modification du profil, suppression des données personnelles</td>
      <td>Should</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td rowspan="2">M2 — Soumission et suivi</td>
      <td>BF-004</td>
      <td>Dépôt d’un lien, texte, image ou vidéo, validation, empreinte, doublon, création de l’analyse</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-005</td>
      <td>Suivi des étapes : réception, extraction, recherche, confrontation, verdict, ancrage, échec</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td rowspan="4">M3 — Normalisation du contenu</td>
      <td>BF-006</td>
      <td>Récupération d’une page publique, extraction du texte et des métadonnées, fiabilité du domaine</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-007</td>
      <td>Analyse d’un texte ou message transféré : langue, signaux d’alerte indicatifs, passage à l’extraction</td>
      <td>Must</td>
    </tr>
    <tr>
      <td>BF-008</td>
      <td>Image en mode allégé : métadonnées, OCR, description, indices sans certitude de manipulation</td>
      <td>Should</td>
    </tr>
    <tr>
      <td>BF-009</td>
      <td>Vidéo courte : audio, transcription, images clés, puis traitement comme texte et image</td>
      <td>Could</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>M4 — Extraction des affirmations</td>
      <td>BF-010</td>
      <td>Affirmations vérifiables reformulées, séparées des opinions, limitées à 5, avec requêtes de recherche</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>M5 — Recherche documentaire</td>
      <td>BF-011</td>
      <td>Recherche web et vérifications publiées, extraits, classement N1 à N4, traçabilité des sources</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td rowspan="3">M6 — Confrontation, verdict et confiance</td>
      <td>BF-012</td>
      <td>Relation source par source (soutient, contredit, nuance, sans rapport) avec extrait vérifié dans le texte</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-013</td>
      <td>Verdict V1 à V6 par affirmation et global, explication sourcée, règles RG-011 à RG-014 hors du LLM</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-015</td>
      <td>Score de confiance 0 à 100, libellé Faible, Moyen ou Élevé, présenté comme heuristique</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>M7 — Présentation des preuves</td>
      <td>BF-014</td>
      <td>Page de résultat : verdict, explication, affirmations, sources, extraits, niveaux de fiabilité, date</td>
      <td>Must</td>
    </tr>
    <tr>
      <td rowspan="2">M8 — Historique et partage</td>
      <td>BF-016</td>
      <td>Liste des analyses du compte, filtres, recherche, suppression</td>
      <td>Should</td>
    </tr>
    <tr>
      <td>BF-019</td>
      <td>Lien public en lecture seule, résumé partageable, révocation</td>
      <td>Should</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td rowspan="2">M9 — Intégrité blockchain</td>
      <td>BF-017</td>
      <td>Empreinte de l’analyse figée, enregistrement sur le contrat par le relayeur, statut ancré ou en attente</td>
      <td>Must</td>
    </tr>
    <tr style="background-color:#bbf7d0">
      <td>BF-018</td>
      <td>Vérification publique : intègre, altérée ou non vérifiable, avec fichier de preuve</td>
      <td>Must</td>
    </tr>
    <tr>
      <td rowspan="2">M10 — Administration et contestation</td>
      <td>BF-020</td>
      <td>Quotas, comptes, liste des sources de confiance, coûts, journal d’audit</td>
      <td>Should</td>
    </tr>
    <tr>
      <td>BF-021</td>
      <td>Signalement d’un verdict, annotation du vérificateur, nouvelle version sans modifier l’originale</td>
      <td>Could</td>
    </tr>
  </tbody>
</table>

Les 14 besoins Must constituent le pipeline minimal : compte, soumission et suivi, lien et texte, extraction, recherche, confrontation, verdict, confiance, preuves, ancrage et vérification d’intégrité.

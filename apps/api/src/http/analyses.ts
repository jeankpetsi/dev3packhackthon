// Node.js. Dépôt, suivi, intégrité et preuve d'analyse (BF-004, BF-005, BF-017, BF-018).
import { Router, Request, Response } from "express";
import { randomUUID } from "node:crypto";
import { createClient, SupabaseClient } from "@supabase/supabase-js";
import { z } from "zod";
import { canonicalize } from "@proofnews/canonical";
import { analyseHash } from "@proofnews/canonical"; // à créer si pas exporté

const router = Router();

// Schémas validation
const SubmitSchema = z.object({
  type: z.enum(["LIEN", "TEXTE", "IMAGE"]),
  url: z.string().url().optional(),
  texte: z.string().optional(),
  contexte: z.string().optional(),
  consentement: z.literal(true),
}).refine(d => d.type !== "LIEN" || !!d.url, { message: "URL requise pour type LIEN", path: ["url"] })
  .refine(d => d.type !== "TEXTE" || !!d.texte, { message: "Texte requis pour type TEXTE", path: ["texte"] });

const VerifySchema = z.object({
  contentHash: z.string().regex(/^0x[a-fA-F0-9]{64}$/),
});

// Middleware auth + supabase client
async function withAuth(req: Request, res: Response, next: Function) {
  const authHeader = req.headers.authorization;
  if (!authHeader?.startsWith("Bearer ")) {
    return res.status(401).json({ code: "UNAUTHORIZED", message: "Jeton manquant" });
  }
  const token = authHeader.slice(7);
  const supabase = req.app.locals.supabase as SupabaseClient;
  const { data: { user }, error } = await supabase.auth.getUser(token);
  if (error || !user) {
    return res.status(401).json({ code: "UNAUTHORIZED", message: "Jeton invalide" });
  }
  (req as any).user = user;
  next();
}

// POST /api/analyses — Dépôt lien/texte/image (BF-004)
router.post("/analyses", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;

  // Validation
  const parsed = SubmitSchema.safeParse(req.body);
  if (!parsed.success) {
    return res.status(422).json({ code: "VALIDATION_ERROR", message: "Données invalides", details: parsed.error.flatten() });
  }
  const { type, url, texte, contexte } = parsed.data;

  // Quota journalier
  const today = new Date().toISOString().split("T")[0];
  const { data: counter } = await supabase
    .from("quota_counters")
    .select("nombre")
    .eq("user_id", user.id)
    .eq("jour", today)
    .single();
  const used = counter?.nombre ?? 0;
  const { data: profile } = await supabase.from("profiles").select("quota_jour").eq("id", user.id).single();
  const quota = profile?.quota_jour ?? 20;
  if (used >= quota) {
    return res.status(429).json({ code: "QUOTA_EXCEEDED", message: "Quota journalier atteint", details: { used, quota } });
  }

  // Contenu + hash
  let contentHash: string;
  let contentHashBrut: string;
  let sel = randomUUID().replace(/-/g, "").slice(0, 32); // 16 octets hex
  let storagePath: string | null = null;
  let urlNormalisee: string | null = null;
  let texteNormalise: string | null = null;

  if (type === "LIEN" && url) {
    // Normalisation URL (schéma/host lowercase, tracking params stripped)
    const u = new URL(url);
    u.hostname = u.hostname.toLowerCase();
    const trackingParams = ["utm_source", "utm_medium", "utm_campaign", "utm_content", "utm_term", "fbclid", "gclid"];
    trackingParams.forEach(p => u.searchParams.delete(p));
    urlNormalisee = u.toString();
    // Pour le hash brut (doublon 24h) : hash de l'URL normalisée sans sel
    const { createHash } = await import("node:crypto");
    contentHashBrut = "0x" + createHash("sha256").update(urlNormalisee).digest("hex").slice(0, 64);
    // Hash avec sel pour l'ancrage
    contentHash = "0x" + createHash("sha256").update(sel + urlNormalisee).digest("hex").slice(0, 64);
  } else if (type === "TEXTE" && texte) {
    // Normalisation texte : NFC, trim espaces
    texteNormalise = texte.normalize("NFC").replace(/[ \t]+/g, " ").trim();
    const { createHash } = await import("node:crypto");
    contentHashBrut = "0x" + createHash("sha256").update(texteNormalise).digest("hex").slice(0, 64);
    contentHash = "0x" + createHash("sha256").update(sel + texteNormalise).digest("hex").slice(0, 64);
  } else {
    // IMAGE - à implémenter plus tard (BF-008)
    return res.status(501).json({ code: "NOT_IMPLEMENTED", message: "Type IMAGE non supporté encore" });
  }

  // Doublon 24h (même content_hash_brut, même user)
  const { data: recent } = await supabase
    .from("submissions")
    .select("id, content_hash_brut, recu_le")
    .eq("user_id", user.id)
    .eq("content_hash_brut", contentHashBrut)
    .gte("recu_le", new Date(Date.now() - 24*3600*1000).toISOString())
    .order("recu_le", { ascending: false })
    .limit(1)
    .maybeSingle();
  if (recent) {
    // Retourne l'analyse existante si terminée
    const { data: existingAnalysis } = await supabase
      .from("analyses")
      .select("id, statut")
      .eq("submission_id", recent.id)
      .single();
    if (existingAnalysis && ["ANCREE", "VERDICT_PRODUIT"].includes(existingAnalysis.statut)) {
      return res.status(200).json({ analysisId: existingAnalysis.id, duplicate: true });
    }
  }

  // Insert submission
  const { data: submission, error: subError } = await supabase
    .from("submissions")
    .insert({
      user_id: user.id,
      type,
      url_normalisee: urlNormalisee,
      texte: texteNormalise,
      storage_path: storagePath,
      contexte,
      content_hash: contentHash,
      content_hash_brut: contentHashBrut,
      sel: Buffer.from(sel, "hex"),
    })
    .select()
    .single();
  if (subError) throw subError;

  // Insert analyse
  const { data: analysis, error: anError } = await supabase
    .from("analyses")
    .insert({
      submission_id: submission.id,
      user_id: user.id,
      statut: "EN_ATTENTE",
      etape: "RECEPTION",
    })
    .select()
    .single();
  if (anError) throw anError;

  // Insert job pour le moteur
  await supabase.from("analysis_jobs").insert({
    analysis_id: analysis.id,
    disponible_le: new Date().toISOString(),
    tentatives: 0,
  });

  // Incrément quota
  await supabase.from("quota_counters").upsert({
    user_id: user.id,
    jour: today,
    nombre: used + 1,
  });

  // Audit
  await supabase.from("audit_events").insert({
    acteur_id: user.id,
    action: "ANALYSIS_SUBMITTED",
    cible: analysis.id,
    details: { type, url: urlNormalisee ?? null },
  });

  res.status(202).json({ analysisId: analysis.id });
});

// GET /api/analyses/:id/status — Suivi étapes (BF-005)
router.get("/analyses/:id/status", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data, error } = await supabase
    .from("analyses")
    .select("statut, etape, cause_echec")
    .eq("id", req.params.id)
    .eq("user_id", user.id)
    .single();
  if (error || !data) {
    return res.status(404).json({ code: "NOT_FOUND", message: "Analyse introuvable" });
  }
  res.json({ statut: data.statut, etape: data.etape, cause: data.cause_echec });
});

// GET /api/analyses/:id — Résultat complet (BF-014)
router.get("/analyses/:id", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data, error } = await supabase
    .from("analyses")
    .select(`
      *,
      claims (*),
      sources (*),
      evidences (*),
      verdicts (*),
      fingerprints (*),
      chain_txs (*)
    `)
    .eq("id", req.params.id)
    .eq("user_id", user.id)
    .single();
  if (error || !data) {
    return res.status(404).json({ code: "NOT_FOUND", message: "Analyse introuvable" });
  }
  if (data.statut === "ECHEC") {
    return res.status(200).json({ code: "ECHEC", message: data.cause_echec, details: { statut: data.statut, etape: data.etape } });
  }
  if (!["VERDICT_PRODUIT", "ANCRAGE_EN_ATTENTE", "ANCREE"].includes(data.statut)) {
    return res.status(409).json({ code: "ANALYSIS_IN_PROGRESS", message: "Analyse en cours", details: { statut: data.statut, etape: data.etape } });
  }
  // Construire la réponse preuve (format BF-014)
  const preuve = buildPreuveResponse(data);
  res.json(preuve);
});

// POST /api/analyses/:id/retry — Relance après échec
router.post("/analyses/:id/retry", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data: analysis } = await supabase
    .from("analyses")
    .select("id, statut")
    .eq("id", req.params.id)
    .eq("user_id", user.id)
    .single();
  if (!analysis || analysis.statut !== "ECHEC") {
    return res.status(409).json({ code: "INVALID_STATE", message: "Seul un échec peut être relancé" });
  }
  await supabase.from("analyses").update({ statut: "EN_ATTENTE", etape: "RECEPTION", cause_echec: null }).eq("id", analysis.id);
  await supabase.from("analysis_jobs").insert({ analysis_id: analysis.id, disponible_le: new Date().toISOString(), tentatives: 0 });
  await supabase.from("audit_events").insert({ acteur_id: user.id, action: "ANALYSIS_RETRIED", cible: analysis.id });
  res.json({ success: true });
});

// POST /api/analyses/:id/verify — Vérification intégrité (BF-018)
router.post("/analyses/:id/verify", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data: analysis } = await supabase
    .from("analyses")
    .select("id, user_id, fingerprint: fingerprints!inner(analysis_hash, content_hash, document)")
    .eq("id", req.params.id)
    .eq("user_id", user.id)
    .single();
  if (!analysis) return res.status(404).json({ code: "NOT_FOUND", message: "Analyse introuvable" });
  if (!analysis.fingerprints) return res.status(409).json({ code: "NOT_ANCHORED", message: "Analyse non ancrée" });

  const fp = analysis.fingerprints;
  const parsed = VerifySchema.safeParse(req.body);
  if (!parsed.success) return res.status(422).json({ code: "VALIDATION_ERROR", details: parsed.error.flatten() });

  // Recalcul local du hash canonique
  const docCanon = canonicalize(fp.document);
  const computedHash = analyseHash(docCanon);

  // Compare avec hash stocké
  const localMatch = computedHash.toLowerCase() === fp.analysis_hash.toLowerCase();
  const contentMatch = parsed.data.contentHash.toLowerCase() === fp.content_hash.toLowerCase();

  // Si on a une tx confirmée, on peut aussi checker on-chain (optionnel)
  let onChainStatus = "NON_VERIFIABLE";
  const { data: tx } = await supabase.from("chain_txs").select("tx_hash, block_number, statut").eq("fingerprint_id", fp.id).single();
  if (tx && tx.statut === "CONFIRMED") {
    // TODO: Appel RPC get_record pour vérification complète
    onChainStatus = localMatch && contentMatch ? "INTEGRE" : "ALTEREE";
  } else {
    onChainStatus = "NON_ANCREE";
  }

  res.json({
    resultat: onChainStatus,
    analysisHash: fp.analysis_hash,
    contentHash: fp.content_hash,
    computedAnalysisHash: computedHash,
    localMatch,
    contentMatch,
    txHash: tx?.tx_hash,
    blockNumber: tx?.block_number,
    explorerUrl: tx?.tx_hash ? `https://explorer.testnet.example/tx/${tx.tx_hash}` : null,
  });
});

// GET /api/analyses/:id/preuve — Fichier preuve JSON canonique (BF-018)
router.get("/analyses/:id/preuve", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data: fp } = await supabase
    .from("fingerprints")
    .select("document, analysis_hash, content_hash, calculee_le")
    .eq("analysis_id", req.params.id)
    .single();
  if (!fp) return res.status(404).json({ code: "NOT_FOUND", message: "Preuve non générée" });

  res.setHeader("Content-Type", "application/json");
  res.setHeader("Content-Disposition", `attachment; filename="preuve-${req.params.id}.json"`);
  res.send(JSON.stringify(fp.document, null, 2));
});

// Helpers
function buildPreuveResponse(analysis: any) {
  // Transforme les données BDD en format preuve attendu par le frontend
  const claimsMap = new Map(analysis.claims?.map((c: any) => [c.id, c]) ?? []);
  const sourcesMap = new Map(analysis.sources?.map((s: any) => [s.id, s]) ?? []);
  const verdictsMap = new Map(analysis.verdicts?.map((v: any) => [v.claim_id ?? "global", v]) ?? []);

  const affirmations = (analysis.claims ?? []).map((c: any) => {
    const v = verdictsMap.get(c.id) ?? { code: "V6", explication: "", limites: "" };
    const claimEvidences = (analysis.evidences ?? []).filter((e: any) => e.claim_id === c.id);
    return {
      id: c.id,
      texte: c.texte,
      verifiable: c.verifiable,
      centrale: c.centrale,
      rang: c.rang,
      code: v.code,
      explication: v.explication,
      limites: v.limites ?? "",
      sources: claimEvidences.map((e: any) => {
        const src = sourcesMap.get(e.source_id);
        return {
          id: e.source_id,
          url: src?.url,
          domaine: src?.domaine,
          niveau: src?.niveau,
          titre: src?.titre,
          datePublication: src?.date_publication,
          consulteeLe: src?.consultee_le,
          disponible: !!src?.url,
          relation: e.relation,
          extrait: e.extrait,
        };
      }),
    };
  });

  const globalVerdict = verdictsMap.get("global") ?? { code: "V6", explication: "", limites: "" };
  return {
    id: analysis.id,
    statut: analysis.statut,
    termineeLe: analysis.terminee_le,
    verdict: globalVerdict.code,
    explication: globalVerdict.explication,
    limites: globalVerdict.limites ?? "",
    confiance: { score: analysis.score_confiance, libelle: analysis.libelle_confiance },
    manques: [], // à calculer si besoin
    affirmations,
  };
}

export { router as analysesRouter };
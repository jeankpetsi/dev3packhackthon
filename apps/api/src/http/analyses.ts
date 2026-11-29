// Node.js. Lecture, relance, intégrité et fichier de preuve (BF-014, BF-017, BF-018).
// Le dépôt POST /analyses et GET .../status sont dans http/routes.ts (M1–M2).
import { Router, Request, Response } from "express";
import { SupabaseClient } from "@supabase/supabase-js";
import { z } from "zod";
import { canonicalize } from "@proofnews/canonical";
import { analysisHash as analyseHash } from "@proofnews/canonical";

const router = Router();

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

// GET /api/analyses/:id — Résultat complet (BF-014)
router.get("/analyses/:id", withAuth, async (req: Request, res: Response) => {
  const supabase = req.app.locals.supabase as SupabaseClient;
  const user = (req as any).user;
  const { data, error } = await supabase
    .from("analyses")
    .select(`
      *,
      claims (*, evidences (*)),
      sources (*),
      verdicts (*),
      fingerprints (*)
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
  // Les preuves sont rattachées aux affirmations, pas directement à l'analyse.
  data.evidences = (data.claims ?? []).flatMap((claim: { evidences?: unknown[] }) => claim.evidences ?? []);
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
  const fp = (analysis as { fingerprint?: unknown[]; fingerprints?: unknown }).fingerprint?.[0]
    ?? (analysis as { fingerprints?: unknown }).fingerprints;
  if (!fp) return res.status(409).json({ code: "NOT_ANCHORED", message: "Analyse non ancrée" });
  const record = fp as {
    id?: string;
    document: unknown;
    analysis_hash: string;
    content_hash: string;
  };
  const parsed = VerifySchema.safeParse(req.body);
  if (!parsed.success) return res.status(422).json({ code: "VALIDATION_ERROR", details: parsed.error.flatten() });

  // Recalcul local du hash canonique
  const docCanon = canonicalize(record.document);
  const computedHash = analyseHash(record.document);

  // Compare avec hash stocké
  const localMatch = computedHash.toLowerCase() === record.analysis_hash.toLowerCase();
  const contentMatch = parsed.data.contentHash.toLowerCase() === record.content_hash.toLowerCase();

  // Si on a une tx confirmée, on peut aussi checker on-chain (optionnel)
  let onChainStatus = "NON_VERIFIABLE";
  const { data: tx } = await supabase
    .from("chain_txs")
    .select("tx_hash, block_number:bloc, statut")
    .eq("fingerprint_id", record.id)
    .single();
  if (tx && tx.statut === "CONFIRMED") {
    // TODO: Appel RPC get_record pour vérification complète
    onChainStatus = localMatch && contentMatch ? "INTEGRE" : "ALTEREE";
  } else {
    onChainStatus = "NON_ANCREE";
  }

  res.json({
    resultat: onChainStatus,
    analysisHash: record.analysis_hash,
    contentHash: record.content_hash,
    computedAnalysisHash: computedHash,
    localMatch,
    contentMatch,
    txHash: tx?.tx_hash,
    blockNumber: tx?.block_number,
    explorerUrl: tx?.tx_hash ? `https://explorer.solana.com/tx/${tx.tx_hash}?cluster=devnet` : null,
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
  const claimsMap = new Map<string, any>(analysis.claims?.map((c: any) => [c.id, c]) ?? []);
  const sourcesMap = new Map<string, any>(analysis.sources?.map((s: any) => [s.id, s]) ?? []);
  const verdictsMap = new Map<string, any>(analysis.verdicts?.map((v: any) => [v.claim_id ?? "global", v]) ?? []);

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
    manques: [],
    langue: analysis.langue ?? null,
    signauxAlerte: analysis.signaux_alerte ?? [],
    domaineSource: analysis.domaine_source ?? null,
    niveauDomaine: analysis.niveau_domaine ?? null,
    texteTronque: analysis.texte_tronque === true,
    affirmations,
  };
}

export { router as analysesRouter };
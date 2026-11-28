// M10 — Administration et contestation (BF-020, BF-021)
// Routes d'administration : quotas, comptes, domaines de confiance, coûts, journal d'audit
// Signalement de verdict, annotation vérificateur, nouvelle version

import { Router, Request, Response, NextFunction } from 'express';
import { createClient, SupabaseClient } from '@supabase/supabase-js';
import { z } from 'zod';

const router = Router();

// Schémas de validation
const UpdateQuotaSchema = z.object({
  quota_jour: z.number().int().min(0).max(1000),
});

const UpdateUserStatusSchema = z.object({
  statut: z.enum(['ACTIF', 'SUSPENDU']),
});

const TrustedDomainSchema = z.object({
  domaine: z.string().min(1).max(255),
  niveau: z.enum(['N1', 'N2', 'N3', 'N4']),
});

const ReportVerdictSchema = z.object({
  analysis_id: z.string().uuid(),
  reason: z.string().min(10).max(500),
  category: z.enum(['FAUX_POSITIF', 'FAUX_NEGATIF', 'SOURCES_MANQUANTES', 'EXTRAIT_INCORRECT', 'AUTRE']),
});

const AnnotationSchema = z.object({
  analysis_id: z.string().uuid(),
  claim_id: z.string().uuid().optional(),
  content: z.string().min(1).max(2000),
  type: z.enum(['CORRECTION', 'PRECISION', 'CONTESTATION']),
});

// Middleware d'autorisation admin
async function requireAdmin(
  req: Request,
  res: Response,
  next: NextFunction
): Promise<void> {
  const supabase = req.supabase as SupabaseClient;

  const {
    data: { user },
    error: authError,
  } = await supabase.auth.getUser();

  if (authError || !user) {
    res.status(401).json({
      code: 'UNAUTHORIZED',
      message: 'Authentification requise',
    });
    return;
  }

  const { data: profile, error: profileError } = await supabase
    .from('profiles')
    .select('role, statut')
    .eq('id', user.id)
    .single();

  if (profileError || !profile || profile.role !== 'ADMIN' || profile.statut !== 'ACTIF') {
    res.status(403).json({
      code: 'FORBIDDEN',
      message: 'Accès réservé aux administrateurs',
    });
    return;
  }

  req.adminUser = user;
  next();
}

// Middleware d'autorisation vérificateur (pour BF-021)
async function requireVerifier(
  req: Request,
  res: Response,
  next: NextFunction
): Promise<void> {
  const supabase = req.supabase as SupabaseClient;

  const {
    data: { user },
    error: authError,
  } = await supabase.auth.getUser();

  if (authError || !user) {
    res.status(401).json({
      code: 'UNAUTHORIZED',
      message: 'Authentification requise',
    });
    return;
  }

  const { data: profile, error: profileError } = await supabase
    .from('profiles')
    .select('role, statut')
    .eq('id', user.id)
    .single();

  if (profileError || !profile || !['VERIFIER', 'ADMIN'].includes(profile.role) || profile.statut !== 'ACTIF') {
    res.status(403).json({
      code: 'FORBIDDEN',
      message: 'Accès réservé aux vérificateurs et administrateurs',
    });
    return;
  }

  req.verifierUser = user;
  next();
}

// === BF-020 : Administration ===

// GET /admin/quotas - Liste des quotas utilisateurs
router.get('/quotas', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const { data, error } = await supabase
    .from('profiles')
    .select('id, email, quota_jour, statut, role, cree_le')
    .order('cree_le', { ascending: false });

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur lecture quotas',
      details: error.message,
    });
  }

  // Compteurs du jour
  const today = new Date().toISOString().split('T')[0];
  const { data: counters } = await supabase
    .from('quota_counters')
    .select('user_id, nombre')
    .eq('jour', today);

  const counterMap = new Map(counters?.map(c => [c.user_id, c.nombre]) || []);

  const result = data?.map(p => ({
    ...p,
    utilise_aujourd_hui: counterMap.get(p.id) || 0,
  })) || [];

  res.json({ quotas: result });
});

// PATCH /admin/utilisateurs/:id - Modifier quota ou statut
router.patch('/utilisateurs/:id', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;
  const userId = req.params.id;

  const { quota_jour, statut } = req.body;

  const updates: Record<string, unknown> = {};
  if (quota_jour !== undefined) updates.quota_jour = quota_jour;
  if (statut !== undefined) updates.statut = statut;

  if (Object.keys(updates).length === 0) {
    return res.status(422).json({
      code: 'VALIDATION_ERROR',
      message: 'Aucun champ à mettre à jour',
    });
  }

  const { data, error } = await supabase
    .from('profiles')
    .update(updates)
    .eq('id', userId)
    .select()
    .single();

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur mise à jour utilisateur',
      details: error.message,
    });
  }

  // Journal d'audit
  await supabase.from('audit_events').insert({
    acteur_id: req.adminUser!.id,
    action: 'ADMIN_UPDATE_USER',
    cible: userId,
    details: updates,
  });

  res.json({ user: data });
});

// GET /admin/domaines - Liste des domaines de confiance (N1-N4)
router.get('/domaines', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const { data, error } = await supabase
    .from('trusted_domains')
    .select('*')
    .order('niveau', { ascending: true });

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur lecture domaines',
      details: error.message,
    });
  }

  res.json({ domaines: data || [] });
});

// PUT /admin/domaines - Ajouter/mettre à jour un domaine de confiance
router.put('/domaines', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const parsed = TrustedDomainSchema.safeParse(req.body);
  if (!parsed.success) {
    return res.status(422).json({
      code: 'VALIDATION_ERROR',
      message: 'Données invalides',
      details: parsed.error.flatten(),
    });
  }

  const { domaine, niveau } = parsed.data;

  const { data, error } = await supabase
    .from('trusted_domains')
    .upsert({ domaine, niveau }, { onConflict: 'domaine' })
    .select()
    .single();

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur enregistrement domaine',
      details: error.message,
    });
  }

  await supabase.from('audit_events').insert({
    acteur_id: req.adminUser!.id,
    action: 'ADMIN_UPSERT_DOMAIN',
    cible: domaine,
    details: { niveau },
  });

  res.json({ domaine: data });
});

// DELETE /admin/domaines/:domaine - Supprimer un domaine de confiance
router.delete('/domaines/:domaine', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;
  const domaine = req.params.domaine;

  const { error } = await supabase
    .from('trusted_domains')
    .delete()
    .eq('domaine', domaine);

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur suppression domaine',
      details: error.message,
    });
  }

  await supabase.from('audit_events').insert({
    acteur_id: req.adminUser!.id,
    action: 'ADMIN_DELETE_DOMAIN',
    cible: domaine,
  });

  res.json({ success: true });
});

// GET /admin/coûts - Statistiques de coûts (LLM, recherche, blockchain)
router.get('/couts', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  // Agrégats sur les 30 derniers jours
  const thirtyDaysAgo = new Date();
  thirtyDaysAgo.setDate(thirtyDaysAgo.getDate() - 30);

  const { data: analyses, error } = await supabase
    .from('analyses')
    .select('jetons_consommes, appels_externes, creee_le, statut')
    .gte('creee_le', thirtyDaysAgo.toISOString());

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur lecture coûts',
      details: error.message,
    });
  }

  const totalAnalyses = analyses?.length || 0;
  const totalJetons = analyses?.reduce((sum, a) => sum + (a.jetons_consommes || 0), 0) || 0;
  const totalAppels = analyses?.reduce((sum, a) => sum + (a.appels_externes || 0), 0) || 0;
  const echecs = analyses?.filter(a => a.statut === 'ECHEC').length || 0;
  const ancrees = analyses?.filter(a => a.statut === 'ANCREE').length || 0;

  // Coûts estimés (configurables via env)
  const COUT_JETON = parseFloat(process.env.COST_PER_TOKEN || '0.000002');
  const COUT_APPEL_RECHERCHE = parseFloat(process.env.COST_PER_SEARCH || '0.001');
  const COUT_ANCRAGE = parseFloat(process.env.COST_PER_ANCHOR || '0.005');

  res.json({
    periode_jours: 30,
    total_analyses: totalAnalyses,
    total_jetons: totalJetons,
    total_appels_externes: totalAppels,
    cout_estime_jetons: totalJetons * COUT_JETON,
    cout_estime_recherche: totalAppels * COUT_APPEL_RECHERCHE,
    cout_estime_ancrage: ancrees * COUT_ANCRAGE,
    cout_total_estime: totalJetons * COUT_JETON + totalAppels * COUT_APPEL_RECHERCHE + ancrees * COUT_ANCRAGE,
    taux_echec: totalAnalyses > 0 ? (echecs / totalAnalyses * 100).toFixed(2) : 0,
    taux_ancrage: totalAnalyses > 0 ? (ancrees / totalAnalyses * 100).toFixed(2) : 0,
  });
});

// GET /admin/audit - Journal d'audit (12 mois)
router.get('/audit', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const page = parseInt(req.query.page as string) || 1;
  const limit = Math.min(parseInt(req.query.limit as string) || 50, 200);
  const action = req.query.action as string;
  const acteur = req.query.acteur as string;
  const from = req.query.from as string;
  const to = req.query.to as string;

  let query = supabase
    .from('audit_events')
    .select('*', { count: 'exact' })
    .order('horodate', { ascending: false })
    .range((page - 1) * limit, page * limit - 1);

  if (action) query = query.eq('action', action);
  if (acteur) query = query.eq('acteur_id', acteur);
  if (from) query = query.gte('horodate', from);
  if (to) query = query.lte('horodate', to);

  const { data, error, count } = await query;

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur lecture audit',
      details: error.message,
    });
  }

  res.json({
    events: data || [],
    pagination: {
      page,
      limit,
      total: count || 0,
      pages: Math.ceil((count || 0) / limit),
    },
  });
});

// === BF-021 : Contestation ===

// POST /analyses/:id/report - Signaler un verdict (utilisateur authentifié)
router.post('/analyses/:id/report', async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;
  const analysisId = req.params.id;

  // Vérifier l'authentification
  const {
    data: { user },
    error: authError,
  } = await supabase.auth.getUser();

  if (authError || !user) {
    return res.status(401).json({
      code: 'UNAUTHORIZED',
      message: 'Authentification requise',
    });
  }

  // Vérifier que l'analyse existe et est terminée
  const { data: analysis, error: analysisError } = await supabase
    .from('analyses')
    .select('id, statut, user_id')
    .eq('id', analysisId)
    .single();

  if (analysisError || !analysis) {
    return res.status(404).json({
      code: 'NOT_FOUND',
      message: 'Analyse introuvable',
    });
  }

  if (analysis.statut !== 'ANCREE' && analysis.statut !== 'VERDICT_PRODUIT') {
    return res.status(409).json({
      code: 'CONFLICT',
      message: 'L\'analyse n\'est pas terminée',
    });
  }

  const parsed = ReportVerdictSchema.safeParse({ ...req.body, analysis_id: analysisId });
  if (!parsed.success) {
    return res.status(422).json({
      code: 'VALIDATION_ERROR',
      message: 'Données de signalement invalides',
      details: parsed.error.flatten(),
    });
  }

  const { reason, category } = parsed.data;

  // Insérer le signalement
  const { data: report, error: reportError } = await supabase
    .from('reports')
    .insert({
      analysis_id: analysisId,
      rapporteur_id: user.id,
      reason,
      category,
      statut: 'EN_ATTENTE',
    })
    .select()
    .single();

  if (reportError) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur enregistrement signalement',
      details: reportError.message,
    });
  }

  // Journal d'audit
  await supabase.from('audit_events').insert({
    acteur_id: user.id,
    action: 'REPORT_VERDICT',
    cible: analysisId,
    details: { reason, category },
  });

  res.status(201).json({ report });
});

// GET /admin/reports - Liste des signalements (admin/vérificateur)
router.get('/reports', requireVerifier, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const page = parseInt(req.query.page as string) || 1;
  const limit = Math.min(parseInt(req.query.limit as string) || 20, 100);
  const statut = req.query.statut as string;

  let query = supabase
    .from('reports')
    .select(`
      *,
      analyses!inner(id, verdict_global, score_confiance, user_id),
      rapporteur:profiles!reports_rapporteur_id_fkey(id, email)
    `, { count: 'exact' })
    .order('cree_le', { ascending: false })
    .range((page - 1) * limit, page * limit - 1);

  if (statut) query = query.eq('statut', statut);

  const { data, error, count } = await query;

  if (error) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur lecture signalements',
      details: error.message,
    });
  }

  res.json({
    reports: data || [],
    pagination: {
      page,
      limit,
      total: count || 0,
      pages: Math.ceil((count || 0) / limit),
    },
  });
});

// POST /admin/reports/:id/annotate - Annoter un signalement (vérificateur)
router.post('/reports/:id/annotate', requireVerifier, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;
  const reportId = req.params.id;

  const parsed = AnnotationSchema.safeParse(req.body);
  if (!parsed.success) {
    return res.status(422).json({
      code: 'VALIDATION_ERROR',
      message: 'Annotation invalide',
      details: parsed.error.flatten(),
    });
  }

  const { analysis_id, claim_id, content, type } = parsed.data;

  // Vérifier que le signalement existe
  const { data: report, error: reportError } = await supabase
    .from('reports')
    .select('*')
    .eq('id', reportId)
    .single();

  if (reportError || !report) {
    return res.status(404).json({
      code: 'NOT_FOUND',
      message: 'Signalement introuvable',
    });
  }

  // Insérer l'annotation
  const { data: annotation, error: annotationError } = await supabase
    .from('annotations')
    .insert({
      report_id: reportId,
      analysis_id,
      claim_id,
      verificateur_id: req.verifierUser!.id,
      content,
      type,
    })
    .select()
    .single();

  if (annotationError) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur enregistrement annotation',
      details: annotationError.message,
    });
  }

  await supabase.from('audit_events').insert({
    acteur_id: req.verifierUser!.id,
    action: 'ANNOTATE_REPORT',
    cible: reportId,
    details: { analysis_id, claim_id, type },
  });

  res.status(201).json({ annotation });
});

// POST /admin/reports/:id/resolve - Résoudre un signalement (admin)
router.post('/reports/:id/resolve', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;
  const reportId = req.params.id;
  const { resolution, create_new_version } = req.body;

  const { data: report, error: reportError } = await supabase
    .from('reports')
    .select('*, analyses!inner(*)')
    .eq('id', reportId)
    .single();

  if (reportError || !report) {
    return res.status(404).json({
      code: 'NOT_FOUND',
      message: 'Signalement introuvable',
    });
  }

  // Mettre à jour le signalement
  const { error: updateError } = await supabase
    .from('reports')
    .update({
      statut: 'RESOLU',
      resolution,
      resolu_par: req.adminUser!.id,
      resolu_le: new Date().toISOString(),
    })
    .eq('id', reportId);

  if (updateError) {
    return res.status(500).json({
      code: 'DB_ERROR',
      message: 'Erreur résolution signalement',
      details: updateError.message,
    });
  }

  let newAnalysis = null;

  // Créer une nouvelle version de l'analyse si demandé (BF-021)
  if (create_new_version) {
    const originalAnalysis = report.analyses;

    // Créer une nouvelle analyse qui référence l'originale
    const { data: newAnalysisData, error: newAnalysisError } = await supabase
      .from('analyses')
      .insert({
        submission_id: originalAnalysis.submission_id,
        user_id: originalAnalysis.user_id,
        statut: 'EN_ATTENTE',
        etape: 'RECEPTION',
        langue: originalAnalysis.langue,
        modele: originalAnalysis.modele,
        version_invite: originalAnalysis.version_invite,
        remplace_id: originalAnalysis.id, // Lien vers l'originale
        cause_echec: null,
      })
      .select()
      .single();

    if (newAnalysisError) {
      return res.status(500).json({
        code: 'DB_ERROR',
        message: 'Erreur création nouvelle version',
        details: newAnalysisError.message,
      });
    }

    // Créer le job pour le moteur
    await supabase.from('analysis_jobs').insert({
      analysis_id: newAnalysisData.id,
      disponible_le: new Date().toISOString(),
      tentatives: 0,
    });

    newAnalysis = newAnalysisData;

    await supabase.from('audit_events').insert({
      acteur_id: req.adminUser!.id,
      action: 'CREATE_ANALYSIS_VERSION',
      cible: newAnalysisData.id,
      details: { original_analysis_id: originalAnalysis.id, report_id: reportId },
    });
  }

  await supabase.from('audit_events').insert({
    acteur_id: req.adminUser!.id,
    action: 'RESOLVE_REPORT',
    cible: reportId,
    details: { resolution, created_new_version: !!create_new_version },
  });

  res.json({ report_id: reportId, new_analysis: newAnalysis });
});

// GET /admin/stats - Statistiques globales pour le dashboard admin
router.get('/stats', requireAdmin, async (req: Request, res: Response) => {
  const supabase = req.supabase as SupabaseClient;

  const [
    { count: totalUsers },
    { count: totalAnalyses },
    { count: analysesToday },
    { count: pendingReports },
    { count: anchoredAnalyses },
  ] = await Promise.all([
    supabase.from('profiles').select('*', { count: 'exact', head: true }),
    supabase.from('analyses').select('*', { count: 'exact', head: true }),
    supabase
      .from('analyses')
      .select('*', { count: 'exact', head: true })
      .gte('creee_le', new Date().toISOString().split('T')[0]),
    supabase
      .from('reports')
      .select('*', { count: 'exact', head: true })
      .eq('statut', 'EN_ATTENTE'),
    supabase
      .from('analyses')
      .select('*', { count: 'exact', head: true })
      .eq('statut', 'ANCREE'),
  ]);

  res.json({
    total_utilisateurs: totalUsers || 0,
    total_analyses: totalAnalyses || 0,
    analyses_aujourd_hui: analysesToday || 0,
    signalements_en_attente: pendingReports || 0,
    analyses_ancrees: anchoredAnalyses || 0,
    taux_ancrage: totalAnalyses ? ((anchoredAnalyses || 0) / totalAnalyses * 100).toFixed(2) : 0,
  });
});

export default router;

// Extension des types Express
declare global {
  namespace Express {
    interface Request {
      adminUser?: { id: string; email: string };
      verifierUser?: { id: string; email: string };
      supabase: SupabaseClient;
    }
  }
}
import { Router } from "express";
import { requireAuth } from "../auth/middleware.js";
import { asyncHandler } from "../lib/async-handler.js";
import { getSupabaseAdmin } from "../lib/supabase.js";
import { sendInternalError } from "../lib/errors.js";
import { loginHandler } from "../modules/auth/login.js";
import {
  createAnalysisHandler,
  getAnalysisStatusHandler,
} from "../modules/submission/index.js";

export const apiRouter = Router();

apiRouter.post("/auth/login", asyncHandler(loginHandler));

apiRouter.get("/me", requireAuth, (req, res) => {
  res.json({
    id: req.user!.id,
    email: req.user!.email,
    role: req.user!.role,
    statut: req.user!.statut,
  });
});

apiRouter.get(
  "/analyses",
  requireAuth,
  asyncHandler(async (req, res) => {
    const { data, error } = await getSupabaseAdmin()
      .from("analyses")
      .select("id, statut, etape, creee_le, terminee_le, score_confiance, libelle_confiance")
      .eq("user_id", req.user!.id)
      .order("creee_le", { ascending: false });
    if (error) {
      sendInternalError(res, req);
      return;
    }
    res.json({ analyses: data ?? [] });
  }),
);
apiRouter.post("/analyses", requireAuth, asyncHandler(createAnalysisHandler));
apiRouter.get(
  "/analyses/:id/status",
  requireAuth,
  asyncHandler(getAnalysisStatusHandler),
);

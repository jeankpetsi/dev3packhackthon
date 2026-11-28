import { Router } from "express";
import { requireAuth } from "../auth/middleware.js";
import { asyncHandler } from "../lib/async-handler.js";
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

apiRouter.post("/analyses", requireAuth, asyncHandler(createAnalysisHandler));
apiRouter.get(
  "/analyses/:id/status",
  requireAuth,
  asyncHandler(getAnalysisStatusHandler),
);

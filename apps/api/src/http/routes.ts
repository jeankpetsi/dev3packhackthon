import { Router } from "express";
import multer from "multer";
import { requireAuth } from "../auth/middleware.js";
import { asyncHandler } from "../lib/async-handler.js";
import { sendError } from "../lib/errors.js";
import { deleteAccountHandler, exportAccountHandler } from "../modules/account/index.js";
import { loginHandler } from "../modules/auth/login.js";
import {
  createAnalysisHandler,
  deleteAnalysisHandler,
  getAnalysisStatusHandler,
  listAnalysesHandler,
} from "../modules/submission/index.js";

const upload = multer({
  storage: multer.memoryStorage(),
  limits: { fileSize: 50 * 1024 * 1024 },
});

export const apiRouter = Router();

apiRouter.post("/auth/login", asyncHandler(loginHandler));

apiRouter.get("/me", requireAuth, (req, res) => {
  res.json({
    id: req.user!.id,
    email: req.user!.email,
    role: req.user!.role,
    statut: req.user!.statut,
    quotaJour: req.user!.quotaJour,
  });
});
apiRouter.get("/me/export", requireAuth, asyncHandler(exportAccountHandler));
apiRouter.delete("/me", requireAuth, asyncHandler(deleteAccountHandler));

apiRouter.get("/analyses", requireAuth, asyncHandler(listAnalysesHandler));
apiRouter.delete("/analyses/:id", requireAuth, asyncHandler(deleteAnalysisHandler));
apiRouter.post(
  "/analyses",
  requireAuth,
  (req, res, next) => {
    upload.single("fichier")(req, res, (err: unknown) => {
      if (!err) {
        next();
        return;
      }
      const code = err && typeof err === "object" && "code" in err ? String(err.code) : "";
      if (code === "LIMIT_FILE_SIZE") {
        sendError(res, req, 413, "PAYLOAD_TOO_LARGE", "Fichier trop volumineux (maximum 50 Mo).");
        return;
      }
      sendError(res, req, 415, "UNSUPPORTED_MEDIA", "Fichier illisible.");
    });
  },
  asyncHandler(createAnalysisHandler),
);
apiRouter.get(
  "/analyses/:id/status",
  requireAuth,
  asyncHandler(getAnalysisStatusHandler),
);

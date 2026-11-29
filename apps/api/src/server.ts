// Node.js. Point d'entrée HTTP : sécurité des en-têtes, corps JSON, santé.
// Le pipeline d'analyse (IA, recherche, verdict, ancrage) tourne dans crates/engine.
import { randomUUID } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import cors from "cors";
import dotenv from "dotenv";
import express from "express";
import type { NextFunction, Request, Response } from "express";
import helmet from "helmet";
import morgan from "morgan";
import { canonicalize } from "@proofnews/canonical";
import { verdictCodes } from "@proofnews/verdict";
import { analysesRouter } from "./http/analyses.js";
import { apiRouter } from "./http/routes.js";
import { sendError, sendInternalError } from "./lib/errors.js";
import { getSupabaseAdmin, isSupabaseConfigured } from "./lib/supabase.js";
import adminRouter from "./routes/admin.js";
import { shareRouter } from "./modules/share/index.js";

const apiDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = resolve(apiDir, "../..");
dotenv.config({ path: resolve(apiDir, ".env") });
dotenv.config({ path: resolve(repoRoot, ".env") });

const corsOrigins = (process.env.CORS_ORIGINS ?? "http://localhost:5173")
  .split(",")
  .map((origin) => origin.trim().replace(/\/+$/, ""))
  .filter(Boolean);

const app = express();
app.disable("x-powered-by");
app.use(
  helmet({
    crossOriginResourcePolicy: { policy: "cross-origin" },
  }),
);
app.use(
  cors({
    origin: (origin, callback) => {
      callback(null, !origin || corsOrigins.includes(origin));
    },
  }),
);
app.use(express.json({ limit: "1mb" }));

app.use((req, res, next) => {
  req.requestId = randomUUID();
  res.setHeader("x-request-id", req.requestId);
  next();
});

morgan.token("id", (req) => (req as Request).requestId);
app.use(morgan(":id :method :url :status :response-time ms"));

if (isSupabaseConfigured()) {
  const supabase = getSupabaseAdmin();
  app.locals.supabase = supabase;
  app.use((req, _res, next) => {
    (req as Request & { supabase?: typeof supabase }).supabase = supabase;
    next();
  });
}

app.get("/health", (_req, res) => {
  res.json({
    status: "ok",
    verdictCodes,
    canonicalReady: typeof canonicalize === "function",
    supabaseConfigured: isSupabaseConfigured(),
  });
});

app.use("/api", apiRouter);
app.use("/api", analysesRouter);
app.use("/api", shareRouter);
app.use("/api/admin", adminRouter);

app.use("/api", (req, res) => {
  sendError(res, req, 404, "NOT_FOUND", "Ressource introuvable.");
});

app.use((err: unknown, req: Request, res: Response, _next: NextFunction) => {
  void err;
  sendInternalError(res, req);
});

const port = Number(process.env.PORT ?? 4000);
app.listen(port, () => {
  console.log(`API ProofNews sur le port ${port}`);
});

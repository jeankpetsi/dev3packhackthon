// Node.js. Point d'entrée HTTP : sécurité des en-têtes, corps JSON, santé.
import cors from "cors";
import dotenv from "dotenv";
import express from "express";
import helmet from "helmet";
import morgan from "morgan";
import { canonicalize } from "@proofnews/canonical";
import { verdictCodes } from "@proofnews/verdict";
import { analysesRouter } from "./http/analyses.js";
import { adminRouter } from "./routes/admin.js";

dotenv.config();

const app = express();
app.disable("x-powered-by");
app.use(helmet());
app.use(cors());
app.use(express.json({ limit: "1mb" }));
app.use(morgan("dev"));

// Supabase client injecté dans req
import { createClient } from "@supabase/supabase-js";
const supabase = createClient(
  process.env.SUPABASE_URL!,
  process.env.SUPABASE_SERVICE_ROLE!
);
app.use((req, _res, next) => {
  (req as any).supabase = supabase;
  next();
});

app.use("/api", analysesRouter);
app.use("/api/admin", adminRouter);

app.get("/health", (_req, res) => {
  res.json({
    status: "ok",
    verdictCodes,
    canonicalReady: typeof canonicalize === "function",
  });
});

const port = Number(process.env.PORT ?? 4000);
app.listen(port, () => {
  console.log(`API ProofNews sur le port ${port}`);
});
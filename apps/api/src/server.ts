// Node.js. Point d'entrée HTTP : sécurité des en-têtes, corps JSON, santé.
// Le pipeline d'analyse (IA, recherche, verdict, ancrage) tourne dans crates/engine.
import cors from "cors";
import dotenv from "dotenv";
import express from "express";
import helmet from "helmet";
import morgan from "morgan";
import { canonicalize } from "@proofnews/canonical";
import { verdictCodes } from "@proofnews/verdict";
import { analysesRouter } from "./http/analyses.js";

dotenv.config();

const app = express();
app.disable("x-powered-by");
app.use(helmet());
app.use(cors());
app.use(express.json({ limit: "1mb" }));
app.use(morgan("dev"));
app.use("/api", analysesRouter);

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

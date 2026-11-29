import dotenv from "dotenv";
import fs from "fs";

dotenv.config();

const prompt = `Tu es un extracteur d'affirmations factuelles pour un systeme de fact-checking.

Texte a analyser (langue: fr):
---
la terre est plate
---

INSTRUCTIONS:
1. Identifie jusqu'a 5 affirmations VERIFIABLES.
2. Separe les opinions.
3. Pour chaque affirmation verifiable: reformule, rang, centrale.
4. Genere 2-4 requetes.
5. Respecte STRICTEMENT ce JSON, sans texte autour :
{"affirmations":[{"texte":"...","verifiable":true,"rang":1,"centrale":true,"requetes_recherche":["requete 1","requete 2"]}]}

Reponds UNIQUEMENT avec le JSON valide.`;

const body = {
  model: process.env.LLM_MODEL,
  temperature: 0.1,
  max_tokens: 4000,
  response_format: { type: "json_object" },
  messages: [
    { role: "system", content: "Tu es un assistant de fact-checking. Reponds uniquement en JSON valide." },
    { role: "user", content: prompt },
  ],
};

const base = process.env.LLM_BASE_URL.replace(/\/$/, "").replace(/\/chat\/completions$/, "");
const response = await fetch(`${base}/chat/completions`, {
  method: "POST",
  headers: {
    Authorization: `Bearer ${process.env.LLM_API_KEY}`,
    "Content-Type": "application/json",
  },
  body: JSON.stringify(body),
});
const data = await response.json();
const message = data.choices?.[0]?.message ?? {};
const content = message.content ?? "";
const reasoning = message.reasoning ?? "";
fs.writeFileSync(
  "groq-extract.json",
  JSON.stringify(
    {
      status: response.status,
      finish: data.choices?.[0]?.finish_reason ?? null,
      err: data.error?.message ?? null,
      contentLen: String(content).length,
      reasoningLen: String(reasoning).length,
      content: String(content).slice(0, 1500),
      reasoningHead: String(reasoning).slice(0, 500),
    },
    null,
    2,
  ),
);
console.log(response.status, data.choices?.[0]?.finish_reason, String(content).length, String(reasoning).length);

// Node.js. Lecture d'une analyse terminée pour la page de preuves (BF-014).
// Le verdict est déjà calculé par le moteur Rust. Cette couche ne le recalcule pas.
import { preuveSchema } from "@proofnews/verdict";

type Preuve = ReturnType<typeof preuveSchema.parse>;

export type EtatAnalyse = {
  id: string;
  statut: "EN_ATTENTE" | "EN_COURS" | "VERDICT_PRODUIT" | "ANCRAGE_EN_ATTENTE" | "ANCREE" | "ECHEC";
  etape: "RECEPTION" | "EXTRACTION" | "RECHERCHE" | "CONFRONTATION" | "VERDICT" | "ANCRAGE" | "TERMINE" | "ECHEC";
  cause: string | null;
  preuve: Preuve | null;
};

const terminee = preuveSchema.parse({
  id: "demo-terminee",
  statut: "ANCREE",
  termineeLe: "2026-11-27T18:00:00.000Z",
  verdict: "V3",
  explication:
    "La photo citée existe bien, mais elle date de 2019 et non de l'événement annoncé. Les sources fiables concordent sur ce décalage.",
  limites: "Résultat fondé sur les sources accessibles à la date de l'analyse.",
  confiance: { score: 72, libelle: "ELEVE" },
  manques: [],
  affirmations: [
    {
      id: "aff-1",
      texte: "La photographie a été prise pendant l'événement annoncé.",
      verifiable: true,
      centrale: true,
      rang: 1,
      code: "V3",
      explication: "L'image est authentique, mais elle a été publiée en 2019 dans un autre contexte.",
      limites: "La date de consultation des pages est conservée même si la page change ensuite.",
      sources: [
        {
          id: "src-1",
          url: "https://exemple.proofnews.test/afp",
          domaine: "afp.com",
          niveau: "N1",
          titre: "Vérification de la photographie",
          datePublication: "2019-03-12",
          consulteeLe: "2026-11-27T17:58:00.000Z",
          disponible: true,
          relation: "SOUTIENT",
          extrait: "La photographie a été publiée en mars 2019.",
        },
        {
          id: "src-2",
          url: null,
          domaine: "reuters.com",
          niveau: "N1",
          titre: "Dépêche d'origine",
          datePublication: "2019-03-12",
          consulteeLe: "2026-11-27T17:58:10.000Z",
          disponible: false,
          relation: "CONTEXTE_ALTERE",
          extrait: "L'image illustre un événement de 2019, pas celui décrit dans le message.",
        },
      ],
    },
  ],
});

const analyses = new Map<string, EtatAnalyse>([
  [
    terminee.id,
    {
      id: terminee.id,
      statut: "ANCREE",
      etape: "TERMINE",
      cause: null,
      preuve: terminee,
    },
  ],
  [
    "demo-en-cours",
    {
      id: "demo-en-cours",
      statut: "EN_COURS",
      etape: "RECHERCHE",
      cause: null,
      preuve: null,
    },
  ],
  [
    "demo-echec",
    {
      id: "demo-echec",
      statut: "ECHEC",
      etape: "ECHEC",
      cause: "Le service de recherche n'a pas répondu. Vous pouvez relancer l'analyse.",
      preuve: null,
    },
  ],
]);

export function lireAnalyse(id: string): EtatAnalyse | null {
  return analyses.get(id) ?? null;
}

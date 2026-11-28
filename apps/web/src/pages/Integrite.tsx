import { Link, useParams } from "react-router-dom";
import { Card, Mentions, PageTitle } from "../components/ui";

const issues = [
  { titre: "Intègre", texte: "L'empreinte recalculée correspond à celle enregistrée sur le contrat." },
  { titre: "Altérée", texte: "L'empreinte recalculée diffère de l'enregistrement." },
  { titre: "Non vérifiable", texte: "L'ancrage est absent, en attente, ou le réseau ne répond pas." },
];

export function Integrite() {
  const { id } = useParams();
  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Blockchain"
        titre="Vérification d'intégrité"
        texte="Cette page compare l'analyse conservée avec l'empreinte ancrée. Elle ne juge pas si le verdict est vrai."
      />
      {id ? (
        <p className="text-sm text-slate-600 dark:text-slate-300">
          Analyse <span className="font-medium text-night dark:text-white">{id}</span>. La lecture du contrat n'est pas
          encore reliée : aucun statut intègre, altéré ou non vérifiable n'est affirmé.
        </p>
      ) : null}
      <div className="grid gap-3 sm:grid-cols-3">
        {issues.map((issue) => (
          <Card key={issue.titre} className="p-4">
            <h2 className="font-medium">{issue.titre}</h2>
            <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{issue.texte}</p>
          </Card>
        ))}
      </div>
      <Mentions />
      {id ? (
        <Link to={`/analyses/${id}`} className="inline-block text-sm font-medium text-action">
          Revenir au résultat
        </Link>
      ) : null}
    </div>
  );
}

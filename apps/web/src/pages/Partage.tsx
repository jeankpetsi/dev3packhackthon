import { useEffect, useState } from "react";
import { useParams } from "react-router-dom";
import { Mentions, PageTitle, VerdictMark } from "../components/ui";
import { apiUrl } from "../lib/api";
import { confianceLibelle, relations, verdicts, type CodeVerdict, type LibelleConfiance, type Relation } from "../lib/preuves";

type PartageResultat = {
  statut: string;
  terminee_le: string | null;
  score_confiance: number | null;
  libelle_confiance: LibelleConfiance | null;
  verdict: { code: CodeVerdict; explication: string; limites: string | null };
  affirmations: {
    id: string;
    texte: string;
    code: CodeVerdict;
    explication: string;
    sources: { domaine: string; niveau: string; titre: string; relation: Relation; extrait: string; url: string | null }[];
  }[];
};

export function Partage() {
  const { token } = useParams();
  const [resultat, setResultat] = useState<PartageResultat | null>(null);
  const [message, setMessage] = useState("Chargement du lien…");

  useEffect(() => {
    if (!token) return;
    let actif = true;
    fetch(apiUrl(`/api/p/${token}`))
      .then(async (reponse) => {
        const corps = (await reponse.json()) as PartageResultat & { message?: string };
        if (!actif) return;
        if (!reponse.ok) {
          setMessage(corps.message ?? "Lien introuvable.");
          return;
        }
        setResultat(corps);
      })
      .catch(() => {
        if (actif) setMessage("Impossible de joindre l’API.");
      });
    return () => {
      actif = false;
    };
  }, [token]);

  if (!resultat) {
    return (
      <div className="mx-auto max-w-3xl">
        <PageTitle kicker="Lecture seule" titre="Résultat partagé" texte={message} />
      </div>
    );
  }

  const code = resultat.verdict.code;
  const confiance = resultat.libelle_confiance ? confianceLibelle[resultat.libelle_confiance] : null;
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <PageTitle
        kicker="Lecture seule"
        titre="Résultat partagé"
        texte="Ce lien montre le verdict, sans ouvrir le compte de l'auteur."
      />
      <VerdictMark code={code} titre={verdicts[code].titre} />
      <p className="text-sm">{verdicts[code].sens}</p>
      <p className="text-sm">{resultat.verdict.explication}</p>
      {resultat.verdict.limites ? <p className="text-sm text-slate-600">{resultat.verdict.limites}</p> : null}
      {confiance ? (
        <p className="text-sm">
          Confiance : {confiance}
          {resultat.score_confiance == null ? "" : ` (${resultat.score_confiance}/100)`}. Indicateur heuristique, pas une
          probabilité.
        </p>
      ) : null}
      <Mentions />
      <div className="space-y-3">
        {(resultat.affirmations ?? []).map((affirmation) => (
          <section key={affirmation.id} className="rounded-xl border border-slate-200 p-4 dark:border-white/10">
            <VerdictMark code={affirmation.code} titre={verdicts[affirmation.code].titre} />
            <p className="mt-2 text-sm">{affirmation.texte}</p>
            <p className="mt-2 text-sm text-slate-600 dark:text-slate-300">{affirmation.explication}</p>
            <ul className="mt-3 space-y-2">
              {affirmation.sources.map((source) => (
                <li key={`${affirmation.id}-${source.url ?? source.domaine}`} className="text-sm">
                  <p>
                    {relations[source.relation] ?? source.relation} — {source.niveau} — {source.domaine}
                  </p>
                  <blockquote className="mt-1 border-l-2 border-signal pl-3">{source.extrait}</blockquote>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}

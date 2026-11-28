import { useParams } from "react-router-dom";
import { Mentions, PageTitle } from "../components/ui";

export function Partage() {
  const { token } = useParams();
  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Lecture seule"
        titre="Résultat partagé"
        texte="Un lien public montre le verdict et les sources, sans ouvrir le compte de l'auteur."
      />
      <p className="text-sm text-slate-600 dark:text-slate-300">
        Jeton <span className="font-medium text-night dark:text-white">{token}</span>. Ce lien n'est pas encore résolu :
        aucun résultat n'est affiché à sa place.
      </p>
      <Mentions />
    </div>
  );
}

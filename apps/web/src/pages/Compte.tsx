import { Link } from "react-router-dom";
import { Card, PageTitle } from "../components/ui";

const actions = [
  { to: "/", titre: "Nouvelle vérification", texte: "Soumettre un texte, un lien, une image ou une vidéo." },
  { to: "/historique", titre: "Historique", texte: "Retrouver les analyses de ce compte." },
  { to: "/login", titre: "Connexion", texte: "Le compte et les consentements passent par l'authentification." },
];

export function Compte() {
  return (
    <div className="mx-auto max-w-3xl">
      <PageTitle
        kicker="Compte"
        titre="Tableau de bord"
        texte="Les actions disponibles pour un compte. Les quotas et le journal restent du côté de l'administration."
      />
      <div className="grid gap-3 sm:grid-cols-3">
        {actions.map((action) => (
          <Link key={action.to} to={action.to} className="block transition-transform duration-200 hover:-translate-y-0.5">
            <Card className="h-full p-4">
              <h2 className="font-medium">{action.titre}</h2>
              <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{action.texte}</p>
            </Card>
          </Link>
        ))}
      </div>
    </div>
  );
}

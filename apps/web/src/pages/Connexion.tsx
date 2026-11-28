import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";

export function Connexion() {
  const [message, setMessage] = useState<string | null>(null);

  function soumettre(event: FormEvent) {
    event.preventDefault();
    setMessage("L'authentification n'est pas encore reliée. Aucune session n'a été ouverte.");
  }

  return (
    <div className="mx-auto max-w-md">
      <PageTitle kicker="Compte" titre="Connexion" />
      <Card className="p-5">
        <form className="space-y-4" onSubmit={soumettre}>
          <Field id="email" label="Adresse e-mail">
            <input id="email" type="email" required autoComplete="email" className={champ} />
          </Field>
          <Field id="mot-de-passe" label="Mot de passe">
            <input id="mot-de-passe" type="password" required autoComplete="current-password" className={champ} />
          </Field>
          <Button type="submit">Se connecter</Button>
          {message ? <p className="text-sm text-slate-600 dark:text-slate-300">{message}</p> : null}
        </form>
      </Card>
      <p className="mt-4 text-sm text-slate-600 dark:text-slate-300">
        Pas de compte ?{" "}
        <Link to="/register" className="font-medium text-action">
          Créer un compte
        </Link>
      </p>
    </div>
  );
}

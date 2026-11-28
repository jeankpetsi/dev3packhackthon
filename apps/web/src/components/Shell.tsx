import { useState, type ReactNode } from "react";
import { Moon, Sun, Menu, X } from "lucide-react";
import { NavLink } from "react-router-dom";
import { useTheme } from "../lib/theme";

const liens = [
  { to: "/", label: "Vérifier", end: true },
  { to: "/historique", label: "Historique", end: false },
  { to: "/compte", label: "Compte", end: false },
  { to: "/login", label: "Connexion", end: false },
];

export function Shell({ children }: { children: ReactNode }) {
  const { sombre, basculer } = useTheme();
  const [ouvert, setOuvert] = useState(false);

  return (
    <div className="min-h-dvh bg-paper text-night dark:bg-[#0b1220] dark:text-slate-100">
      <header className="sticky top-0 z-20 border-b border-slate-200/80 bg-white/90 backdrop-blur-md dark:border-white/10 dark:bg-night/90">
        <div className="mx-auto flex max-w-5xl items-center gap-4 px-4 py-3 sm:px-6">
          <NavLink to="/" className="text-sm font-semibold tracking-tight" onClick={() => setOuvert(false)}>
            ProofNews
          </NavLink>
          <nav className="ml-auto hidden items-center gap-1 sm:flex">
            {liens.map((lien) => (
              <LienNav key={lien.to} {...lien} />
            ))}
          </nav>
          <button
            type="button"
            onClick={basculer}
            className="ml-auto rounded-lg border border-slate-200 p-2 text-slate-600 transition-colors duration-200 hover:bg-slate-50 sm:ml-2 dark:border-white/10 dark:text-slate-200 dark:hover:bg-white/5"
            aria-label={sombre ? "Activer le mode clair" : "Activer le mode sombre"}
          >
            {sombre ? <Sun size={16} /> : <Moon size={16} />}
          </button>
          <button
            type="button"
            className="rounded-lg border border-slate-200 p-2 sm:hidden dark:border-white/10"
            aria-label={ouvert ? "Fermer le menu" : "Ouvrir le menu"}
            onClick={() => setOuvert((valeur) => !valeur)}
          >
            {ouvert ? <X size={16} /> : <Menu size={16} />}
          </button>
        </div>
        {ouvert ? (
          <nav className="flex flex-col gap-1 border-t border-slate-200 px-4 py-3 sm:hidden dark:border-white/10">
            {liens.map((lien) => (
              <LienNav key={lien.to} {...lien} onNavigate={() => setOuvert(false)} />
            ))}
          </nav>
        ) : null}
      </header>
      <main className="mx-auto w-full max-w-5xl px-4 py-8 sm:px-6">{children}</main>
    </div>
  );
}

function LienNav({
  to,
  label,
  end,
  onNavigate,
}: {
  to: string;
  label: string;
  end: boolean;
  onNavigate?: () => void;
}) {
  return (
    <NavLink
      to={to}
      end={end}
      onClick={onNavigate}
      className={({ isActive }) =>
        `rounded-lg px-3 py-2 text-sm transition-colors duration-200 ${
          isActive
            ? "bg-slate-100 font-medium text-night dark:bg-white/10 dark:text-white"
            : "text-slate-600 hover:bg-slate-50 dark:text-slate-300 dark:hover:bg-white/5"
        }`
      }
    >
      {label}
    </NavLink>
  );
}

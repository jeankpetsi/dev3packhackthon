import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

const clef = "proofnews-theme";

const Contexte = createContext<{ sombre: boolean; basculer: () => void }>({
  sombre: false,
  basculer: () => undefined,
});

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [sombre, setSombre] = useState(() => localStorage.getItem(clef) === "dark");

  useEffect(() => {
    document.documentElement.classList.toggle("dark", sombre);
    localStorage.setItem(clef, sombre ? "dark" : "light");
  }, [sombre]);

  return (
    <Contexte.Provider value={{ sombre, basculer: () => setSombre((valeur) => !valeur) }}>
      {children}
    </Contexte.Provider>
  );
}

export function useTheme() {
  return useContext(Contexte);
}

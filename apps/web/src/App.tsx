import { Route, Routes } from "react-router-dom";
import { Shell } from "./components/Shell";
import { Accueil } from "./pages/Accueil";
import { Connexion } from "./pages/Connexion";
import { Inscription } from "./pages/Inscription";
import { Analyse } from "./pages/Analyse";
import { Integrite } from "./pages/Integrite";
import { Historique } from "./pages/Historique";
import { Partage } from "./pages/Partage";
import { Compte } from "./pages/Compte";
import { Admin } from "./pages/Admin";

export function App() {
  return (
    <Shell>
      <Routes>
        <Route path="/" element={<Accueil />} />
        <Route path="/login" element={<Connexion />} />
        <Route path="/register" element={<Inscription />} />
        <Route path="/analyses/:id" element={<Analyse />} />
        <Route path="/analyses/:id/integrite" element={<Integrite />} />
        <Route path="/historique" element={<Historique />} />
        <Route path="/p/:token" element={<Partage />} />
        <Route path="/compte" element={<Compte />} />
        <Route path="/admin" element={<Admin />} />
      </Routes>
    </Shell>
  );
}

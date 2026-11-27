import { useParams } from "react-router-dom";

export function Partage() {
  const { token } = useParams();
  return (
    <section>
      <h1>Résultat partagé</h1>
      <p>{token}</p>
    </section>
  );
}

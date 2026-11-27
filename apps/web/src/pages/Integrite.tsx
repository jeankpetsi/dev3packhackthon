import { useParams } from "react-router-dom";

export function Integrite() {
  const { id } = useParams();
  return (
    <section>
      <h1>Intégrité</h1>
      <p>{id}</p>
    </section>
  );
}

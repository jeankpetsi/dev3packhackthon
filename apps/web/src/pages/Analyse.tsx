import { useParams } from "react-router-dom";

export function Analyse() {
  const { id } = useParams();
  return (
    <section>
      <h1>Analyse</h1>
      <p>{id}</p>
    </section>
  );
}

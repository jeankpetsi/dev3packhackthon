// Rust. Recherche documentaire : crates/engine/src/search.rs.
// Node ne détient pas la clé de l'API de recherche.
export interface SearchClient {
  rechercher(requetes: string[]): Promise<unknown[]>;
}

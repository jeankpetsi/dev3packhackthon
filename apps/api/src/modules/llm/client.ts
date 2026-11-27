// Rust. Contrat d'appel du LLM, implémenté dans crates/engine/src/llm.rs.
// Node garde seulement cette forme pour documenter la frontière. Aucune clé LLM ici.
export interface LlmClient {
  extraire(texte: string): Promise<unknown>;
  confronter(affirmation: string, passages: string[]): Promise<unknown>;
  rediger(verdict: unknown): Promise<unknown>;
}

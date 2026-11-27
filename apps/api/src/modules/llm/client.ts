export interface LlmClient {
  extraire(texte: string): Promise<unknown>;
  confronter(affirmation: string, passages: string[]): Promise<unknown>;
  rediger(verdict: unknown): Promise<unknown>;
}

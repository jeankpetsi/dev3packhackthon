export interface SearchClient {
  rechercher(requetes: string[]): Promise<unknown[]>;
}

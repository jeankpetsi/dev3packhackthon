// Rust. Signature du relayeur et lecture du contrat : crates/engine/src/chain.rs.
// La clé privée ne sort pas de ce processus.
export interface ChainService {
  anchor(analysisId: string): Promise<void>;
  verify(analysisId: string): Promise<"INTEGRE" | "ALTEREE" | "NON_VERIFIABLE" | "NON_ANCREE">;
}

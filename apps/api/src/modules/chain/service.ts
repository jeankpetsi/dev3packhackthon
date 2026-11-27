export interface ChainService {
  anchor(analysisId: string): Promise<void>;
  verify(analysisId: string): Promise<"INTEGRE" | "ALTEREE" | "NON_VERIFIABLE" | "NON_ANCREE">;
}

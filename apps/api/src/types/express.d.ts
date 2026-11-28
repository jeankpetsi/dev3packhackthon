export {};

declare global {
  namespace Express {
    interface Request {
      requestId: string;
      user?: {
        id: string;
        email: string | null;
        role: "USER" | "VERIFIER" | "ADMIN";
        statut: "ACTIF" | "SUSPENDU";
        quotaJour: number;
      };
    }
  }
}

const configuredApiBase = import.meta.env.VITE_API_URL?.trim();
const API_BASE = (configuredApiBase || (import.meta.env.DEV ? "http://localhost:4000" : "")).replace(/\/+$/, "");

if (!API_BASE) {
  throw new Error("VITE_API_URL doit être configurée pour le frontend en production.");
}

export function apiUrl(path: string): string {
  return `${API_BASE}${path.startsWith("/") ? path : `/${path}`}`;
}

export type ApiErrorBody = {
  code: string;
  message: string;
  details: unknown;
  requestId: string;
};

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
    public requestId: string,
    public details: unknown,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

export type MeResponse = {
  id: string;
  email: string | null;
  role: "USER" | "VERIFIER" | "ADMIN";
  statut: "ACTIF" | "SUSPENDU";
  quotaJour?: number;
};

export type LoginResponse = {
  access_token: string;
  refresh_token: string;
  expires_in: number;
  token_type: string;
};

export type SubmitResponse =
  | { analysisId: string; duplicate?: false }
  | {
      duplicate: true;
      analysisId: string;
      statut: string;
      message: string;
    };

export type StatusResponse = {
  statut: string;
  etape: string;
  cause: string | null;
  langue: string | null;
  signauxAlerte: string[];
  domaineSource: string | null;
  niveauDomaine: string | null;
};

async function parseResponse<T>(response: Response): Promise<T> {
  const body = (await response.json()) as T | ApiErrorBody;
  if (!response.ok) {
    const error = body as ApiErrorBody;
    throw new ApiError(
      response.status,
      error.code ?? "HTTP_ERROR",
      error.message ?? "La requête a échoué.",
      error.requestId ?? "",
      error.details ?? null,
    );
  }
  return body as T;
}

export async function apiGet<T>(path: string, accessToken: string): Promise<T> {
  const response = await fetch(apiUrl(path), {
    headers: {
      Accept: "application/json",
      Authorization: `Bearer ${accessToken}`,
    },
  });
  return parseResponse<T>(response);
}

export async function apiPost<T>(
  path: string,
  body: unknown,
  accessToken?: string,
): Promise<T> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    "Content-Type": "application/json",
  };
  if (accessToken) {
    headers.Authorization = `Bearer ${accessToken}`;
  }
  const response = await fetch(apiUrl(path), {
    method: "POST",
    headers,
    body: JSON.stringify(body),
  });
  return parseResponse<T>(response);
}

export async function apiPostForm<T>(path: string, body: FormData, accessToken: string): Promise<T> {
  const response = await fetch(apiUrl(path), {
    method: "POST",
    headers: {
      Accept: "application/json",
      Authorization: `Bearer ${accessToken}`,
    },
    body,
  });
  return parseResponse<T>(response);
}

export async function apiDelete(path: string, accessToken: string, body?: unknown): Promise<void> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    Authorization: `Bearer ${accessToken}`,
  };
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
  }
  const response = await fetch(apiUrl(path), {
    method: "DELETE",
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (response.status === 204) return;
  await parseResponse(response);
}

export async function apiDownload(path: string, accessToken: string, filename: string): Promise<void> {
  const response = await fetch(apiUrl(path), {
    headers: {
      Accept: "application/json",
      Authorization: `Bearer ${accessToken}`,
    },
  });
  if (!response.ok) {
    await parseResponse<never>(response);
    return;
  }

  const objectUrl = URL.createObjectURL(await response.blob());
  const link = document.createElement("a");
  link.href = objectUrl;
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(objectUrl);
}

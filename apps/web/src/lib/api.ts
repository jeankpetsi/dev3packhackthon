const configuredApiBase = import.meta.env.VITE_API_URL?.trim();
const API_BASE = (configuredApiBase || (import.meta.env.DEV ? "http://localhost:4000" : "")).replace(/\/+$/, "");

export function apiUrl(path: string): string {
  if (!API_BASE) {
    throw new Error("VITE_API_URL doit être configurée pour le frontend en production.");
  }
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

export class ApiConnectionError extends Error {
  constructor(url: string, cause: unknown) {
    const reason = cause instanceof Error && cause.message ? ` (${cause.message})` : "";
    super(`Impossible de joindre l’API à ${url}. Vérifiez VITE_API_URL et la configuration CORS${reason}.`);
    this.name = "ApiConnectionError";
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
  const contentType = response.headers.get("content-type") ?? "";
  const text = await response.text();
  const requestId = response.headers.get("x-request-id") ?? "";

  if (text && !contentType.includes("application/json") && !contentType.includes("+json")) {
    const message = `Réponse non JSON de l’API (HTTP ${response.status}) à ${response.url}. Sur Render, VITE_API_URL doit pointer vers le service API (sans slash final).`;
    throw new ApiError(response.status, "HTTP_ERROR", message, requestId, null);
  }

  let body: unknown = null;
  if (text) {
    try {
      body = JSON.parse(text) as T | ApiErrorBody;
    } catch {
      throw new ApiError(
        response.status,
        "HTTP_ERROR",
        "API injoignable ou réponse invalide. Vérifiez VITE_API_URL au build du front.",
        requestId,
        null,
      );
    }
  }

  if (!response.ok) {
    const error = (body ?? {}) as ApiErrorBody;
    throw new ApiError(
      response.status,
      error.code ?? "HTTP_ERROR",
      error.message ?? "La requête a échoué.",
      error.requestId ?? requestId,
      error.details ?? null,
    );
  }
  return body as T;
}

async function requestApi(path: string, init?: RequestInit): Promise<Response> {
  const url = apiUrl(path);
  try {
    return await fetch(url, init);
  } catch (cause) {
    throw new ApiConnectionError(url, cause);
  }
}

export async function apiGet<T>(path: string, accessToken: string): Promise<T> {
  const response = await requestApi(path, {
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
  const response = await requestApi(path, {
    method: "POST",
    headers,
    body: JSON.stringify(body),
  });
  return parseResponse<T>(response);
}

export async function apiPostForm<T>(path: string, body: FormData, accessToken: string): Promise<T> {
  const response = await requestApi(path, {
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
  const response = await requestApi(path, {
    method: "DELETE",
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (response.status === 204) return;
  await parseResponse(response);
}

export async function apiDownload(path: string, accessToken: string, filename: string): Promise<void> {
  const response = await requestApi(path, {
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

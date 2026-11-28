const TRACKING_PARAMS = new Set([
  "fbclid",
  "gclid",
  "gclsrc",
  "dclid",
  "msclkid",
  "mc_eid",
  "igshid",
  "yclid",
  "_ga",
  "_gl",
  "ref",
  "ref_src",
  "ref_url",
]);

function isTrackingParam(name: string): boolean {
  const lower = name.toLowerCase();
  return lower.startsWith("utm_") || TRACKING_PARAMS.has(lower);
}

function ipv4Octets(host: string): number[] | null {
  const parts = host.split(".");
  if (parts.length !== 4) {
    return null;
  }
  const octets: number[] = [];
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part)) {
      return null;
    }
    const n = Number(part);
    if (n > 255) {
      return null;
    }
    octets.push(n);
  }
  return octets;
}

function isPrivateIpv4(host: string): boolean {
  const o = ipv4Octets(host);
  if (!o) {
    return false;
  }
  const [a, b] = o;
  if (a === 10 || a === 127 || a === 0 || a === 255) {
    return true;
  }
  if (a === 169 && b === 254) {
    return true;
  }
  if (a === 192 && b === 168) {
    return true;
  }
  if (a === 172 && b >= 16 && b <= 31) {
    return true;
  }
  if (a === 100 && b >= 64 && b <= 127) {
    return true;
  }
  return false;
}

function isBlockedHostname(host: string): boolean {
  const hostname = host.replace(/\.$/, "").toLowerCase();
  if (
    hostname === "localhost" ||
    hostname === "localhost.localdomain" ||
    hostname.endsWith(".localhost") ||
    hostname.endsWith(".local") ||
    hostname.endsWith(".internal") ||
    hostname === "::1" ||
    hostname === "[::1]" ||
    hostname === "0.0.0.0"
  ) {
    return true;
  }
  const unbracketed = hostname.replace(/^\[|\]$/g, "");
  if (unbracketed === "::1" || unbracketed.startsWith("fe80:") || unbracketed.startsWith("fc") || unbracketed.startsWith("fd")) {
    return true;
  }
  return isPrivateIpv4(hostname);
}

/** Contrôle de forme (schéma + hôte littéral). La résolution DNS est faite en Rust. */
export function assertPublicHttpUrl(raw: string): URL {
  let parsed: URL;
  try {
    parsed = new URL(raw);
  } catch {
    throw Object.assign(new Error("URL invalide."), {
      status: 422,
      code: "INVALID_URL",
    });
  }

  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw Object.assign(new Error("Seuls les liens HTTP et HTTPS publics sont acceptés."), {
      status: 422,
      code: "INVALID_URL",
    });
  }
  if (parsed.username || parsed.password) {
    throw Object.assign(new Error("URL refusée."), {
      status: 422,
      code: "INVALID_URL",
    });
  }
  if (isBlockedHostname(parsed.hostname)) {
    throw Object.assign(new Error("Adresse interne ou privée refusée."), {
      status: 422,
      code: "SSRF_REJECTED",
    });
  }
  return parsed;
}

export function normalizePublicUrl(raw: string): string {
  const parsed = assertPublicHttpUrl(raw);
  parsed.hash = "";
  parsed.hostname = parsed.hostname.replace(/\.$/, "").toLowerCase();
  const kept = new URLSearchParams();
  parsed.searchParams.forEach((value, key) => {
    if (!isTrackingParam(key)) {
      kept.append(key, value);
    }
  });
  parsed.search = kept.toString();
  if (parsed.pathname === "") {
    parsed.pathname = "/";
  }
  return parsed.toString();
}

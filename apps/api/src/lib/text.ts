const MAX_TEXT_LENGTH = 10_000;

export function normalizeText(value: string): string {
  return value.normalize("NFC").replace(/\s+/g, " ").trim();
}

export function prepareSubmittedText(
  value: string,
  tronquer: boolean,
): { texte: string } {
  const texte = normalizeText(value);
  if (texte.length === 0) {
    throw Object.assign(new Error("Texte vide."), { status: 422, code: "INVALID_TEXT" });
  }
  if (texte.length > MAX_TEXT_LENGTH && !tronquer) {
    throw Object.assign(
      new Error(
        `Texte trop long (${texte.length} caractères, max ${MAX_TEXT_LENGTH}). Renvoyez avec tronquer: true pour couper.`,
      ),
      { status: 422, code: "TEXT_TOO_LONG" },
    );
  }
  return {
    texte: texte.length > MAX_TEXT_LENGTH ? texte.slice(0, MAX_TEXT_LENGTH) : texte,
  };
}

export const MAX_TEXT_CHARS = MAX_TEXT_LENGTH;

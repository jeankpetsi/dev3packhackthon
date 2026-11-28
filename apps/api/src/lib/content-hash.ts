import { concat, keccak256, randomBytes, toUtf8Bytes } from "ethers";

/** Empreinte brute (doublon 24 h). Pas publiée, pas on-chain. */
export function contentHashBrut(normalized: string): string {
  return keccak256(toUtf8Bytes(normalized));
}

/** content_hash = keccak256(sel || octets normalisés). Le sel n’est pas on-chain. */
export function contentHashSalted(sel: Uint8Array, normalized: string): string {
  return keccak256(concat([sel, toUtf8Bytes(normalized)]));
}

export function contentHashBrutBytes(octets: Uint8Array): string {
  return keccak256(octets);
}

export function contentHashSaltedBytes(sel: Uint8Array, octets: Uint8Array): string {
  return keccak256(concat([sel, octets]));
}

export function newSalt(): Uint8Array {
  return randomBytes(16);
}

export function saltToByteaLiteral(sel: Uint8Array): string {
  return `\\x${Buffer.from(sel).toString("hex")}`;
}

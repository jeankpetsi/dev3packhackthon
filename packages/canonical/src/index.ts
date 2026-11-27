// Node.js. Aide de développement pour inspecter une forme JSON.
// Le hash enregistré et vérifié en production est calculé par crates/canonical, dans le moteur Rust.
import { keccak256, toUtf8Bytes } from "ethers";

export function canonicalize(value: unknown): string {
  return JSON.stringify(sortValue(value));
}

export function analysisHash(value: unknown): string {
  return keccak256(toUtf8Bytes(canonicalize(value)));
}

function sortValue(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(sortValue);
  }
  if (value && typeof value === "object") {
    return Object.keys(value as Record<string, unknown>)
      .sort()
      .reduce<Record<string, unknown>>((acc, key) => {
        acc[key] = sortValue((value as Record<string, unknown>)[key]);
        return acc;
      }, {});
  }
  return value;
}

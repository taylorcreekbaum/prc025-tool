// Short random ids for nodes, edges and protective elements.
const ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789";

/** `length` random characters from a cryptographic source, after `prefix`. */
export function randomId(prefix: string, length = 8): string {
  const bytes = new Uint8Array(length);
  globalThis.crypto.getRandomValues(bytes);
  let id = prefix;
  for (const byte of bytes) id += ALPHABET[byte % ALPHABET.length];
  return id;
}

/** A random id that is not in `taken`; the new id is added to `taken`. */
export function uniqueId(prefix: string, taken: Set<string>): string {
  let id = randomId(prefix);
  while (taken.has(id)) id = randomId(prefix);
  taken.add(id);
  return id;
}

export const NODE_ID_PREFIX = "n_";
export const EDGE_ID_PREFIX = "e_";
export const ELEMENT_ID_PREFIX = "el_";

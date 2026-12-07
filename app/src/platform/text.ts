// Text of a file from its bytes, the same in every browser and on the
// desktop (see `read_text` in src-tauri/src/files.rs, which follows the same
// rules).

/**
 * Decode the bytes of a text file: UTF-8 with or without a byte order mark
 * ("UTF-8 with BOM" in Windows editors), or UTF-16 in either byte order with
 * one (Windows PowerShell redirection, "Unicode" in older editors). The mark
 * is not part of the text. Bytes that are not valid text are not refused
 * here: what comes out is then not a project, and the engine says so.
 */
export function decodeFileText(bytes: Uint8Array): string {
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes.length >= 2 && bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be").decode(bytes);
  return new TextDecoder("utf-8").decode(bytes);
}

/** The text of a file the browser handed over. */
export async function readFileText(file: Blob): Promise<string> {
  return decodeFileText(new Uint8Array(await file.arrayBuffer()));
}

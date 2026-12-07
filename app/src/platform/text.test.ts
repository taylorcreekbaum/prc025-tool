import { describe, expect, it } from "vitest";
import { decodeFileText, readFileText } from "./text";

const TEXT = '{"name":"Smøla \u{1F50C}"}';

function utf16(text: string, littleEndian: boolean): Uint8Array {
  const bytes = new Uint8Array(2 + text.length * 2);
  const view = new DataView(bytes.buffer);
  view.setUint16(0, 0xfeff, littleEndian);
  for (let index = 0; index < text.length; index++) view.setUint16(2 + index * 2, text.charCodeAt(index), littleEndian);
  return bytes;
}

describe("text of a file from its bytes", () => {
  it("reads UTF-8 with and without a byte order mark", () => {
    const plain = new TextEncoder().encode(TEXT);
    expect(decodeFileText(plain)).toBe(TEXT);
    const marked = new Uint8Array([0xef, 0xbb, 0xbf, ...plain]);
    expect(decodeFileText(marked)).toBe(TEXT);
    expect(decodeFileText(new Uint8Array())).toBe("");
  });

  it("reads UTF-16 in either byte order when the file starts with its mark", () => {
    expect(decodeFileText(utf16(TEXT, true))).toBe(TEXT);
    expect(decodeFileText(utf16(TEXT, false))).toBe(TEXT);
  });

  it("keeps a mark that is not at the very start", () => {
    const inside = new TextEncoder().encode("a﻿b");
    expect(decodeFileText(inside)).toBe("a﻿b");
  });

  it("reads a file object the same way", async () => {
    expect(await readFileText(new Blob([utf16(TEXT, true) as BlobPart]))).toBe(TEXT);
    expect(await readFileText(new Blob([TEXT]))).toBe(TEXT);
  });
});

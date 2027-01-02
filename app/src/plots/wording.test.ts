// Rules for every file of the plots that cannot be seen in a drawing: the
// words the tool uses for the person at the keyboard, no address of a real
// person, and the separation of the test data and the gallery from the
// parts an application uses.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const ROOT = dirname(fileURLToPath(import.meta.url));

function filesUnder(directory: string): string[] {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name);
    return statSync(path).isDirectory() ? filesUnder(path) : [path];
  });
}

const files = filesUnder(ROOT).map((path) => ({ name: relative(ROOT, path).split("\\").join("/"), text: readFileSync(path, "utf8") }));
const isTest = (name: string) => /\.test\.tsx?$/.test(name);

describe("the files of the plots", () => {
  it("are there to be checked", () => {
    expect(files.length).toBeGreaterThan(30);
    expect(files.some((file) => file.name === "rx/RxDiagram.tsx")).toBe(true);
  });

  it("call the person at the keyboard the user", () => {
    const word = ["engi", "neer"].join("");
    for (const file of files) expect(file.text.toLowerCase().includes(word), file.name).toBe(false);
  });

  it("hold no e-mail address", () => {
    for (const file of files) expect(/[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z]{2,}/.test(file.text), file.name).toBe(false);
  });

  it("state compliance in no words of their own", () => {
    const words = ["compliant", "non-compliant", "violation", "violates", "passes", "fails the", "acceptable", "satisfies"];
    for (const file of files) {
      if (isTest(file.name) || file.name.startsWith("gallery/") || file.name.startsWith("testdata/")) continue;
      const strings = [...file.text.matchAll(/(["'`])((?:\\.|(?!\1).)*)\1/g)].map((match) => (match[2] ?? "").toLowerCase());
      for (const text of strings) for (const word of words) expect(text.includes(word), `${file.name}: "${text}"`).toBe(false);
    }
  });
});

describe("what an application gets", () => {
  const imports = (text: string) => [...text.matchAll(/from\s+"([^"]+)"|import\("([^"]+)"\)|import\s+"([^"]+)"/g)].map((match) => match[1] ?? match[2] ?? match[3] ?? "");
  const shipped = files.filter(
    (file) => /\.tsx?$/.test(file.name) && !isTest(file.name) && !file.name.startsWith("gallery/") && !file.name.startsWith("testdata/") && !file.name.startsWith("testing/"),
  );

  it("does not reach the test data, the gallery or the test helpers", () => {
    expect(shipped.length).toBeGreaterThan(15);
    for (const file of shipped) {
      for (const target of imports(file.text)) expect(/testdata|gallery|testing/.test(target), `${file.name} imports ${target}`).toBe(false);
    }
  });

  it("draws with React and nothing else: no charting library, nothing outside the plots but the types of the engine", () => {
    const allowed = new Set(["react", "react-dom/server", "../../engine/bindings"]);
    for (const file of shipped) {
      for (const target of imports(file.text)) {
        if (target.startsWith("./") || (target.startsWith("../") && !target.startsWith("../../"))) continue;
        expect(allowed.has(target), `${file.name} imports ${target}`).toBe(true);
      }
    }
  });

  it("has no `any` and no assertion that a value is there", () => {
    for (const file of shipped) {
      const code = file.text
        .split("\n")
        .filter((line) => !line.trim().startsWith("//") && !line.trim().startsWith("*") && !line.trim().startsWith("/*"))
        .join("\n");
      expect(/:\s*any\b|\bas any\b|<any>/.test(code), `${file.name}: any`).toBe(false);
      expect(/[\w\])]!(\.|\[|\)|;|,|\s*$)/m.test(code.replace(/!==?/g, "")), `${file.name}: non-null assertion`).toBe(false);
    }
  });

  it("is reached through one module", () => {
    const index = files.find((file) => file.name === "index.ts");
    expect(index?.text).toContain('export { RxDiagram');
    expect(imports(index?.text ?? "").every((target) => target.startsWith("./"))).toBe(true);
  });
});

describe("the gallery", () => {
  it("is a page of its own that the entry page of the application does not refer to", () => {
    const appIndex = readFileSync(join(ROOT, "..", "..", "index.html"), "utf8");
    expect(appIndex).not.toContain("plots");
    const appMain = readFileSync(join(ROOT, "..", "main.tsx"), "utf8");
    expect(appMain).not.toContain("plots");
    const page = files.find((file) => file.name === "gallery/index.html");
    expect(page?.text).toContain('<script type="module" src="./main.tsx"></script>');
  });
});

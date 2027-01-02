#!/usr/bin/env node
// Writes app/src/test/engine-data.json: what the engine hands the interface
// at start (its version, a default-valued component of every kind, an empty
// project and the catalogue) and its evaluation of the empty project, read
// from the WebAssembly engine. The unit
// tests of the interface use it in place of a copy typed by hand, and run
// without the WebAssembly package. Run `npm run wasm` first, then
// `npm run engine-data` (both in app/), whenever the engine changed; an
// end-to-end test fails when the file is out of date.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pkg = resolve(root, "app/src/engine/wasm-pkg");
const wasm = await import(pathToFileURL(resolve(pkg, "prc025_wasm.js")).href);
wasm.initSync({ module: readFileSync(resolve(pkg, "prc025_wasm_bg.wasm")) });

const newProject = wasm.new_project_json();
const data = {
  engineVersion: wasm.engine_version(),
  defaultComponents: JSON.parse(wasm.default_components_json()),
  newProject: JSON.parse(newProject),
  emptyEvaluation: JSON.parse(wasm.evaluate_json(newProject)),
  catalog: JSON.parse(wasm.catalog_json()),
};
const out = resolve(root, "app/src/test/engine-data.json");
writeFileSync(out, `${JSON.stringify(data, null, 1)}\n`);
console.log(`wrote ${out}`);

#!/usr/bin/env node
// Regenerates the TypeScript types in app/src/engine/bindings from the Rust
// data model using ts-rs: the types of the engine (crates/engine: model,
// results, catalogue) and those of the report interface (crates/report:
// ReportModel, ReportAssets, ReportError and what they hold), which the
// interface receives from build_report_json and build_recommendations_json.
import { execFileSync } from "node:child_process";
import { rmSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = resolve(root, "app/src/engine/bindings");
rmSync(out, { recursive: true, force: true });
const exportBindings = (...packageArgs) =>
  execFileSync("cargo", ["test", ...packageArgs, "export_bindings"], {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, TS_RS_EXPORT_DIR: out },
  });
exportBindings("-p", "prc025-engine");
// Without the PDF renderer: its types are not part of the interface, and it is slow to build.
exportBindings("-p", "prc025-report", "--no-default-features");
const names = readdirSync(out).filter((f) => f.endsWith(".ts") && f !== "index.ts").map((f) => f.slice(0, -3)).sort();
writeFileSync(resolve(out, "index.ts"), names.map((n) => `export type { ${n} } from "./${n}";`).join("\n") + "\n");
console.log(`wrote ${names.length} types to app/src/engine/bindings`);

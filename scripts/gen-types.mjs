#!/usr/bin/env node
// Regenerates the TypeScript types in app/src/engine/bindings from the Rust
// data model (crates/engine/src/model.rs and result.rs) using ts-rs.
import { execFileSync } from "node:child_process";
import { rmSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = resolve(root, "app/src/engine/bindings");
rmSync(out, { recursive: true, force: true });
execFileSync("cargo", ["test", "-p", "prc025-engine", "export_bindings"], {
  cwd: root,
  stdio: "inherit",
  env: { ...process.env, TS_RS_EXPORT_DIR: out },
});
const names = readdirSync(out).filter((f) => f.endsWith(".ts") && f !== "index.ts").map((f) => f.slice(0, -3)).sort();
writeFileSync(resolve(out, "index.ts"), names.map((n) => `export type { ${n} } from "./${n}";`).join("\n") + "\n");
console.log(`wrote ${names.length} types to app/src/engine/bindings`);

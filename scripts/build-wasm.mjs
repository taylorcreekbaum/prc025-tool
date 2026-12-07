#!/usr/bin/env node
// Builds the WebAssembly engine used by the browser build and the UI tests.
// Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli (same
// version as the wasm-bindgen crate pinned in crates/wasm/Cargo.toml).
import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const profile = process.argv.includes("--dev") ? "dev" : "release";
const dir = profile === "dev" ? "debug" : "release";
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "-p", "prc025-wasm", "--target", "wasm32-unknown-unknown", ...(profile === "release" ? ["--release"] : [])]);
run("wasm-bindgen", [
  "--target", "web",
  "--out-dir", "app/src/engine/wasm-pkg",
  "--out-name", "prc025_wasm",
  `target/wasm32-unknown-unknown/${dir}/prc025_wasm.wasm`,
]);
console.log("wasm engine written to app/src/engine/wasm-pkg");

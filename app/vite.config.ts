import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

const src = (path: string) => fileURLToPath(new URL(`./src/${path}`, import.meta.url));

// Two bundles from one code base, chosen with the Vite mode:
//   --mode web   browser bundle: WebAssembly engine, browser file access  -> dist-web/
//   (default)    desktop bundle: Tauri commands, native dialogs           -> dist/
// The platform modules are swapped with aliases, so the desktop bundle never
// needs the wasm package and the web bundle never loads Tauri.
export default defineConfig(({ mode }) => {
  const web = mode === "web";
  return {
    // Relative base so the same build runs from the Tauri asset protocol, a
    // static file host, or a sub-path.
    base: "./",
    plugins: [react()],
    clearScreen: false,
    resolve: {
      alias: {
        "@backend/engine": src(web ? "engine/backend-wasm.ts" : "engine/backend-tauri.ts"),
        "@backend/files": src(web ? "platform/files-web.ts" : "platform/files-tauri.ts"),
        "@backend/window": src(web ? "platform/window-web.ts" : "platform/window-tauri.ts"),
        "@wasm/prc025_wasm": src("engine/wasm-pkg/prc025_wasm.js"),
      },
    },
    server: { port: 5173, strictPort: true },
    preview: { port: 4173, strictPort: true },
    build: {
      target: "es2022",
      outDir: web ? "dist-web" : "dist",
      sourcemap: false,
      chunkSizeWarningLimit: 4000,
    },
    test: {
      include: ["src/**/*.test.{ts,tsx}"],
      environment: "node",
    },
  };
});

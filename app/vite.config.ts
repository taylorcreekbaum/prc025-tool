import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Relative base so the same build runs from the Tauri asset protocol, a static
// file host, or a sub-path.
export default defineConfig({
  base: "./",
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "es2022", sourcemap: false, chunkSizeWarningLimit: 4000 },
});

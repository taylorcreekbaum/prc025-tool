// The engine as the rest of the UI imports it.
//
// `@backend/engine` is a build-time alias (see vite.config.ts):
//   web build      -> ./backend-wasm.ts   (WebAssembly engine)
//   desktop build  -> ./backend-tauri.ts  (native engine through Tauri commands)
import { backend } from "@backend/engine";
import { createEngineApi, type EngineApi } from "./adapter";

export { reportErrorOf } from "./adapter";

export type { DistanceOutline, EngineApi, EngineBackend, ReportFormat, ReportRequest } from "./adapter";

/** The engine singleton. */
export const engine: EngineApi = createEngineApi(backend);

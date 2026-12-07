// Window integration singleton. `@backend/window` is a build-time alias:
//   web build      -> ./window-web.ts    (document.title, beforeunload)
//   desktop build  -> ./window-tauri.ts  (native title, close-requested event)
import { platformWindow as implementation } from "@backend/window";
import type { PlatformWindow } from "./types";

export const platformWindow: PlatformWindow = implementation;

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@xyflow/react/dist/base.css";
import "./styles/app.css";
// Dialog registrations (side effects): component dialogs and project dialogs.
import "./dialogs/components";
import "./dialogs/project";
import { App } from "./App";
import { boot, startTheme } from "./boot";

startTheme();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

void boot();

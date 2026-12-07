import { Canvas } from "./canvas/Canvas";
import { DialogHost } from "./dialogs/DialogHost";
import { ResultsPanel } from "./results/ResultsPanel";
import { ContextMenu } from "./shell/ContextMenu";
import { Palette } from "./shell/Palette";
import { PromptDialog } from "./shell/PromptDialog";
import { StatusBar } from "./shell/StatusBar";
import { Toolbar } from "./shell/Toolbar";
import { ui, useUi } from "./store/ui";

function Notice() {
  const notice = useUi((state) => state.notice);
  if (!notice) return null;
  return (
    <div
      className={`notice notice-${notice.tone}`}
      role={notice.tone === "error" ? "alert" : "status"}
      data-testid="notice"
      data-tone={notice.tone}
      onClick={() => ui().clearNotice(notice.id)}
    >
      {notice.text}
    </div>
  );
}

export function App() {
  const ready = useUi((state) => state.ready);
  const fatal = useUi((state) => state.fatal);

  if (fatal) {
    return (
      <main className="startup startup-error" role="alert" data-testid="startup-error">
        <h1>The application could not start</h1>
        <p>The calculation engine did not load.</p>
        <pre>{fatal}</pre>
      </main>
    );
  }
  if (!ready) {
    return (
      <main className="startup" role="status" data-testid="startup">
        Loading the calculation engine
      </main>
    );
  }

  return (
    <div className="app" data-testid="app-root">
      <Toolbar />
      <Palette />
      <main className="workspace">
        <Canvas />
        <Notice />
      </main>
      <ResultsPanel />
      <StatusBar />
      <ContextMenu />
      <DialogHost />
      <PromptDialog />
    </div>
  );
}

// Message boxes (unsaved changes, errors, restore draft). One at a time,
// requested through ui().ask().
import { Dialog } from "../dialogs/Dialog";
import { ui, useUi } from "../store/ui";

export function PromptDialog() {
  const prompt = useUi((state) => state.prompt);
  if (!prompt) return null;
  const primary = prompt.buttons.find((button) => button.primary) ?? prompt.buttons[0];
  const answer = (id: string) => ui().answerPrompt(id);

  return (
    <Dialog
      title={prompt.title}
      testId={prompt.testId}
      width={440}
      onOk={() => answer(primary ? primary.id : prompt.cancelId)}
      onCancel={() => answer(prompt.cancelId)}
      buttons={prompt.buttons.map((button) => (
        <button
          key={button.id}
          type="button"
          className={button === primary ? "btn btn-primary" : "btn"}
          data-dialog-ok={button === primary ? "" : undefined}
          data-testid={`${prompt.testId}-${button.id}`}
          onClick={() => answer(button.id)}
        >
          {button.label}
        </button>
      ))}
    >
      <div className={`prompt prompt-${prompt.tone ?? "info"}`} role={prompt.tone === "error" ? "alert" : undefined}>
        <p className="prompt-message" data-testid={`${prompt.testId}-message`}>
          {prompt.message}
        </p>
        {prompt.detail && (
          <pre className="prompt-detail" data-testid={`${prompt.testId}-detail`}>
            {prompt.detail}
          </pre>
        )}
      </div>
    </Dialog>
  );
}

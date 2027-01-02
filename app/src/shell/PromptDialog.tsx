// Message boxes (unsaved changes, errors, restore draft, the report of a file
// that was opened). One at a time, requested through ui().ask().
import { useState } from "react";
import { Dialog } from "../dialogs/Dialog";
import { ui, useUi, type PromptRequest } from "../store/ui";
import { copyText } from "./clipboard";

/** "Copy" in the footer: puts the text of the message box on the clipboard and says that it did. */
function CopyButton({ text, testId }: { text: string; testId: string }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");
  return (
    <>
      <button
        type="button"
        className="btn"
        data-testid={`${testId}-copy`}
        onClick={() => {
          void copyText(text).then((done) => setState(done ? "copied" : "failed"));
        }}
      >
        Copy
      </button>
      <span className="prompt-copied" role="status" data-testid={`${testId}-copied`}>
        {state === "copied" ? "Copied." : state === "failed" ? "Could not copy. Select the text and copy it." : ""}
      </span>
    </>
  );
}

function PromptItems({ prompt }: { prompt: PromptRequest }) {
  if (!prompt.items || prompt.items.length === 0) return null;
  return (
    <ul className="prompt-items" data-testid={`${prompt.testId}-items`} tabIndex={0} aria-label="What was found in the file">
      {prompt.items.map((item, index) => (
        <li key={index} className="prompt-item">
          <span className="prompt-item-kind">{item.kind}</span>
          {item.path !== "" && <code className="prompt-item-path">{item.path}</code>}
          <span className="prompt-item-message">{item.message}</span>
        </li>
      ))}
    </ul>
  );
}

export function PromptDialog() {
  const prompt = useUi((state) => state.prompt);
  if (!prompt) return null;
  const primary = prompt.buttons.find((button) => button.primary) ?? prompt.buttons[0];
  const answer = (id: string) => ui().answerPrompt(id);

  return (
    <Dialog
      title={prompt.title}
      testId={prompt.testId}
      width={prompt.items && prompt.items.length > 0 ? 640 : 440}
      onOk={() => answer(primary ? primary.id : prompt.cancelId)}
      onCancel={() => answer(prompt.cancelId)}
      footerStart={prompt.copyText ? <CopyButton text={prompt.copyText} testId={prompt.testId} /> : undefined}
      buttons={prompt.buttons.map((button) => (
        <button
          key={button.id}
          type="button"
          className={button === primary ? "btn btn-primary" : "btn"}
          data-dialog-ok={button === primary ? "" : undefined}
          // The answer keeps the focus when the box opens, also over a list that can be scrolled.
          data-autofocus={button === primary ? "" : undefined}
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
        <PromptItems prompt={prompt} />
      </div>
    </Dialog>
  );
}

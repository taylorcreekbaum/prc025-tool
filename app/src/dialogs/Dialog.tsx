// Modal dialog used by every property dialog.
//
//  - focus moves into the dialog when it opens and returns to where it was
//    when it closes; Tab cycles inside the dialog
//  - Escape cancels; Enter means OK (except in a multi-line text box or on a
//    button, where Enter keeps its usual meaning)
//  - OK and Apply are disabled while any field inside reports an invalid entry
//
// A dialog edits a draft and commits once: `onOk` (commit and close) or
// `onApply` (commit and stay open). `onCancel` discards.
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

export interface DialogTab {
  id: string;
  label: string;
  content: ReactNode;
}

export interface DialogProps {
  title: string;
  /** `data-testid` of the dialog element. Default "dialog". */
  testId?: string;
  /** Width in px. Default 520. */
  width?: number;
  /** Commit the draft and close. */
  onOk(): void;
  /** Discard the draft and close. */
  onCancel(): void;
  /** Commit the draft and keep the dialog open. The Apply button is shown when given. */
  onApply?: () => void;
  okLabel?: string;
  cancelLabel?: string;
  applyLabel?: string;
  /** Disable OK and Apply for a reason the fields cannot know about. */
  okDisabled?: boolean;
  /** Hide the Cancel button (message boxes with a single answer). */
  hideCancel?: boolean;
  /** Tabbed content. Every tab stays mounted, so entries and validation survive switching. */
  tabs?: DialogTab[];
  /** Controlled active tab; uncontrolled when omitted. */
  activeTab?: string;
  onTabChange?: (id: string) => void;
  /** Content shown at the left of the button row (a status text, a link). */
  footerStart?: ReactNode;
  /**
   * Replaces the OK / Cancel / Apply buttons (message boxes with their own
   * answers). Enter still means `onOk`, Escape still means `onCancel`.
   */
  buttons?: ReactNode;
  /** Content without tabs, or content shown above the tabs. */
  children?: ReactNode;
}

interface DialogFormApi {
  /** Report whether the field with this id currently holds an invalid entry. */
  setInvalid(fieldId: string, invalid: boolean): void;
}

const DialogFormContext = createContext<DialogFormApi | null>(null);

/**
 * For form fields: tell the enclosing dialog that this field is (in)valid so
 * OK / Apply can be disabled. Safe to use outside a dialog.
 */
export function useFieldValidity(fieldId: string, invalid: boolean): void {
  const form = useContext(DialogFormContext);
  // A layout effect: the dialog knows before the next key press (Enter right
  // after the last character must see the up-to-date state).
  useLayoutEffect(() => {
    if (!form) return;
    form.setInvalid(fieldId, invalid);
    return () => form.setInvalid(fieldId, false);
  }, [form, fieldId, invalid]);
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Open dialogs, the topmost last. Only the topmost one answers the keyboard. */
const openDialogs: HTMLElement[] = [];

function focusableIn(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (element) => element.offsetParent !== null || element === document.activeElement,
  );
}

export function Dialog({
  title,
  testId = "dialog",
  width = 520,
  onOk,
  onCancel,
  onApply,
  okLabel = "OK",
  cancelLabel = "Cancel",
  applyLabel = "Apply",
  okDisabled = false,
  hideCancel = false,
  tabs,
  activeTab,
  onTabChange,
  footerStart,
  buttons,
  children,
}: DialogProps) {
  const titleId = useId();
  const tabsId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const [invalid, setInvalidSet] = useState<ReadonlySet<string>>(() => new Set());
  const [ownTab, setOwnTab] = useState<string | undefined>(tabs?.[0]?.id);
  const currentTab = activeTab ?? ownTab ?? tabs?.[0]?.id;

  const form = useMemo<DialogFormApi>(
    () => ({
      setInvalid(fieldId, isInvalid) {
        setInvalidSet((current) => {
          if (current.has(fieldId) === isInvalid) return current;
          const next = new Set(current);
          if (isInvalid) next.add(fieldId);
          else next.delete(fieldId);
          return next;
        });
      },
    }),
    [],
  );

  const blocked = okDisabled || invalid.size > 0;

  // Move focus in on open; give it back on close.
  useLayoutEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const dialog = dialogRef.current;
    if (dialog) {
      const preferred =
        dialog.querySelector<HTMLElement>("[data-autofocus]") ??
        (bodyRef.current ? focusableIn(bodyRef.current)[0] : undefined) ??
        dialog.querySelector<HTMLElement>("[data-dialog-ok]") ??
        dialog;
      preferred.focus();
      if (preferred instanceof HTMLInputElement && preferred.type === "text") preferred.select();
    }
    return () => {
      if (previous && previous.isConnected) previous.focus();
    };
  }, []);

  // Keys pressed while focus is outside the dialog (after a click on the
  // backdrop, for example) still reach it: Escape cancels, Tab comes back in.
  const cancelRef = useRef(onCancel);
  cancelRef.current = onCancel;
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    openDialogs.push(dialog);
    const onDocumentKeyDown = (event: KeyboardEvent) => {
      if (openDialogs[openDialogs.length - 1] !== dialog) return;
      if (event.target instanceof Element && dialog.contains(event.target)) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        cancelRef.current();
      } else if (event.key === "Tab") {
        event.preventDefault();
        event.stopPropagation();
        (focusableIn(dialog)[0] ?? dialog).focus();
      }
    };
    document.addEventListener("keydown", onDocumentKeyDown, true);
    return () => {
      document.removeEventListener("keydown", onDocumentKeyDown, true);
      const index = openDialogs.indexOf(dialog);
      if (index >= 0) openDialogs.splice(index, 1);
    };
  }, []);

  const selectTab = useCallback(
    (id: string) => {
      setOwnTab(id);
      onTabChange?.(id);
    },
    [onTabChange],
  );

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    // Keep keystrokes inside the modal: the canvas shortcuts must not see them.
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
      return;
    }
    if (event.key === "Enter" && !event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey) {
      const target = event.target as HTMLElement;
      const tag = target.tagName;
      if (tag === "TEXTAREA" || tag === "BUTTON" || tag === "A" || target.isContentEditable) return;
      if (target.closest("[data-enter-ignore]")) return;
      event.preventDefault();
      if (!blocked) onOk();
      return;
    }
    if (event.key === "Tab") {
      const dialog = dialogRef.current;
      if (!dialog) return;
      const items = focusableIn(dialog);
      if (items.length === 0) {
        event.preventDefault();
        return;
      }
      const first = items[0] as HTMLElement;
      const last = items[items.length - 1] as HTMLElement;
      const active = document.activeElement;
      if (event.shiftKey && (active === first || !dialog.contains(active))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (active === last || !dialog.contains(active))) {
        event.preventDefault();
        first.focus();
      }
    }
  };

  const onTabKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (!tabs || tabs.length === 0) return;
    const index = tabs.findIndex((tab) => tab.id === currentTab);
    let next = index;
    if (event.key === "ArrowRight") next = (index + 1) % tabs.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + tabs.length) % tabs.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = tabs.length - 1;
    else return;
    event.preventDefault();
    const target = tabs[next];
    if (!target) return;
    selectTab(target.id);
    document.getElementById(`${tabsId}-tab-${target.id}`)?.focus();
  };

  return createPortal(
    <div
      className="dialog-backdrop"
      data-testid={`${testId}-backdrop`}
      onMouseDown={(event) => {
        // A click beside the dialog does not take the focus out of it.
        if (event.target === event.currentTarget) event.preventDefault();
      }}
    >
      <div
        ref={dialogRef}
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        data-testid={testId}
        tabIndex={-1}
        style={{ width }}
        onKeyDown={onKeyDown}
      >
        <header className="dialog-header">
          <h2 id={titleId} className="dialog-title">
            {title}
          </h2>
        </header>
        <DialogFormContext.Provider value={form}>
          <div className="dialog-body" ref={bodyRef}>
            {children}
            {tabs && tabs.length > 0 && (
              <>
                <div className="dialog-tabs" role="tablist" aria-label={title}>
                  {tabs.map((tab) => (
                    <button
                      key={tab.id}
                      id={`${tabsId}-tab-${tab.id}`}
                      type="button"
                      role="tab"
                      className="dialog-tab"
                      aria-selected={tab.id === currentTab}
                      aria-controls={`${tabsId}-panel-${tab.id}`}
                      tabIndex={tab.id === currentTab ? 0 : -1}
                      data-testid={`${testId}-tab-${tab.id}`}
                      onClick={() => selectTab(tab.id)}
                      onKeyDown={onTabKeyDown}
                    >
                      {tab.label}
                    </button>
                  ))}
                </div>
                {tabs.map((tab) => (
                  <div
                    key={tab.id}
                    id={`${tabsId}-panel-${tab.id}`}
                    role="tabpanel"
                    className="dialog-tabpanel"
                    aria-labelledby={`${tabsId}-tab-${tab.id}`}
                    hidden={tab.id !== currentTab}
                  >
                    {tab.content}
                  </div>
                ))}
              </>
            )}
          </div>
        </DialogFormContext.Provider>
        <footer className="dialog-footer">
          <div className="dialog-footer-start">
            {footerStart}
            {invalid.size > 0 && (
              <span className="dialog-invalid" role="status">
                Correct the highlighted {invalid.size === 1 ? "field" : "fields"} to continue.
              </span>
            )}
          </div>
          {buttons ?? (
            <>
              <button
                type="button"
                className="btn btn-primary"
                data-dialog-ok
                data-testid={`${testId}-ok`}
                disabled={blocked}
                onClick={onOk}
              >
                {okLabel}
              </button>
              {!hideCancel && (
                <button type="button" className="btn" data-testid={`${testId}-cancel`} onClick={onCancel}>
                  {cancelLabel}
                </button>
              )}
              {onApply && (
                <button type="button" className="btn" data-testid={`${testId}-apply`} disabled={blocked} onClick={onApply}>
                  {applyLabel}
                </button>
              )}
            </>
          )}
        </footer>
      </div>
    </div>,
    document.body,
  );
}

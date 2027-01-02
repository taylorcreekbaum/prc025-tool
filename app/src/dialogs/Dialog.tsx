// Modal dialog used by every property dialog.
//
//  - focus moves into the dialog when it opens and returns to where it was
//    when it closes; Tab cycles inside the dialog
//  - Escape cancels; Enter means OK (except in a multi-line text box or on a
//    button, where Enter keeps its usual meaning)
//  - OK and Apply are disabled while any field inside reports an invalid
//    entry; a tab that holds one is marked, so it is found without opening
//    every tab
//  - everything behind the dialog is inert: it cannot be clicked, focused or
//    reached by a screen reader until the dialog closes
//  - `initialFocus` opens the dialog on a given field (and its tab), so a
//    finding in the results can lead straight to the value it is about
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
import { findField } from "./focus";

export interface DialogTab {
  id: string;
  label: string;
  content: ReactNode;
}

/** Where the focus goes when the dialog opens (see `DialogFocus` in store/ui.ts, and focus.ts for the search). */
export interface DialogInitialFocus {
  /**
   * Field path (rules, section 19) of an input inside the dialog, as the
   * engine gives it in `InputRef.path`: the `data-field` attribute the form
   * fields set. When no field is anchored to the path itself, the nearest
   * anchor the path lies within gets the focus.
   */
  field?: string;
  /**
   * The protective element the path is on: the field is looked for in the
   * part of the dialog marked `data-element="<id>"`. Without `field`, or
   * when the field is not there, the first control of that part gets the
   * focus.
   */
  elementId?: string;
  /** Tab to show first when no field is named or the field is not found. */
  tab?: string;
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
  /** Field and tab to open on. Read once, when the dialog opens. */
  initialFocus?: DialogInitialFocus;
}

interface DialogFormApi {
  /** Report whether the field with this id currently holds an invalid entry, and on which tab it is. */
  setInvalid(fieldId: string, invalid: boolean, tabId: string | null): void;
}

const DialogFormContext = createContext<DialogFormApi | null>(null);
/** Id of the tab a field is rendered in, or `null` outside the tabs. */
const DialogTabContext = createContext<string | null>(null);

/**
 * For form fields: tell the enclosing dialog that this field is (in)valid so
 * OK / Apply can be disabled. Safe to use outside a dialog.
 */
export function useFieldValidity(fieldId: string, invalid: boolean): void {
  const form = useContext(DialogFormContext);
  const tabId = useContext(DialogTabContext);
  // A layout effect: the dialog knows before the next key press (Enter right
  // after the last character must see the up-to-date state).
  useLayoutEffect(() => {
    if (!form) return;
    form.setInvalid(fieldId, invalid, tabId);
    return () => form.setInvalid(fieldId, false, tabId);
  }, [form, fieldId, invalid, tabId]);
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]';

/** Open dialogs, the topmost last. Only the topmost one answers the keyboard. */
const openDialogs: HTMLElement[] = [];

/**
 * What the Tab key stops at inside `container`, in order. Elements taken out
 * of the tab order (`tabindex="-1"`: the tabs that are not selected) are not
 * part of it, or the first and last stop would be wrong.
 */
function focusableIn(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (element) => element.tabIndex >= 0 && (element.offsetParent !== null || element === document.activeElement),
  );
}

/** True while an input method is composing text: Enter and Escape then belong to it, not to the dialog. */
function isComposing(event: ReactKeyboardEvent): boolean {
  return event.nativeEvent.isComposing || event.keyCode === 229;
}

// Everything the application renders lives in #root; dialogs are rendered
// beside it. While at least one dialog is open, #root is inert.
let backgroundHolds = 0;

function holdBackground(): () => void {
  const root = document.getElementById("root");
  backgroundHolds++;
  root?.setAttribute("inert", "");
  let released = false;
  return () => {
    if (released) return;
    released = true;
    backgroundHolds--;
    if (backgroundHolds === 0) root?.removeAttribute("inert");
  };
}

/** "A", "A and B", "A, B and C". */
function listed(names: readonly string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/**
 * What stands beside the disabled OK button: that an entry has to be
 * corrected, and on which tab when it is not the one in view.
 */
export function invalidMessage(
  invalid: ReadonlyMap<string, string | null>,
  currentTab: string | null,
  otherTabs: readonly Pick<DialogTab, "label">[],
): string {
  const fields = invalid.size === 1 ? "field" : "fields";
  if (otherTabs.length === 0) return `Correct the highlighted ${fields} to continue.`;
  const where = `the ${listed(otherTabs.map((tab) => tab.label))} ${otherTabs.length === 1 ? "tab" : "tabs"}`;
  let inView = 0;
  for (const tabId of invalid.values()) if (tabId === null || tabId === currentTab) inView++;
  return inView === 0
    ? `Correct the highlighted ${fields} on ${where} to continue.`
    : `Correct the highlighted fields to continue, also on ${where}.`;
}

function focusField(element: HTMLElement): void {
  // A path can be anchored on a group (a list, an entry): its first control takes the focus.
  const target = element.matches(FOCUSABLE) ? element : (element.querySelector<HTMLElement>(FOCUSABLE) ?? element);
  target.focus();
  if (target instanceof HTMLInputElement && target.type === "text") target.select();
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
  initialFocus,
}: DialogProps) {
  const titleId = useId();
  const tabsId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  /** Invalid fields: field id -> id of the tab it is on (`null` outside the tabs). */
  const [invalid, setInvalidMap] = useState<ReadonlyMap<string, string | null>>(() => new Map());
  const [ownTab, setOwnTab] = useState<string | undefined>(
    () => (initialFocus?.tab && tabs?.some((tab) => tab.id === initialFocus.tab) ? initialFocus.tab : tabs?.[0]?.id),
  );
  const currentTab = activeTab ?? ownTab ?? tabs?.[0]?.id;
  /** Field to focus once its tab has been shown. */
  const pendingFocus = useRef<HTMLElement | null>(null);

  const form = useMemo<DialogFormApi>(
    () => ({
      setInvalid(fieldId, isInvalid, tabId) {
        setInvalidMap((current) => {
          if (isInvalid ? current.get(fieldId) === tabId && current.has(fieldId) : !current.has(fieldId)) return current;
          const next = new Map(current);
          if (isInvalid) next.set(fieldId, tabId);
          else next.delete(fieldId);
          return next;
        });
      },
    }),
    [],
  );

  const blocked = okDisabled || invalid.size > 0;
  const invalidTabs = new Set<string>();
  for (const tabId of invalid.values()) if (tabId !== null) invalidTabs.add(tabId);
  const otherInvalidTabs = (tabs ?? []).filter((tab) => invalidTabs.has(tab.id) && tab.id !== currentTab);

  const selectTab = useCallback(
    (id: string) => {
      setOwnTab(id);
      onTabChange?.(id);
    },
    [onTabChange],
  );

  // Move focus in on open; give it back on close. Everything behind the
  // dialog is inert for as long as it is open.
  const openFocus = useRef(initialFocus);
  const selectTabRef = useRef(selectTab);
  selectTabRef.current = selectTab;
  useLayoutEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const release = holdBackground();
    const dialog = dialogRef.current;
    if (dialog) {
      const request = openFocus.current;
      const asked = request ? findField<HTMLElement>(dialog, request, FOCUSABLE) : null;
      const panel = asked?.closest<HTMLElement>("[data-dialog-panel]");
      if (asked && panel && panel.hidden) {
        // The field is on another tab: show the tab, then focus (see below).
        pendingFocus.current = asked;
        selectTabRef.current(panel.dataset.dialogPanel ?? "");
        dialog.focus();
      } else {
        const visible = (element: HTMLElement) => element.offsetParent !== null;
        const body = bodyRef.current;
        const inBody = body ? focusableIn(body) : [];
        const preferred =
          asked ??
          Array.from(dialog.querySelectorAll<HTMLElement>("[data-autofocus]")).find(visible) ??
          // The first field, rather than the tab it is on.
          inBody.find((element) => element.getAttribute("role") !== "tab") ??
          inBody[0] ??
          dialog.querySelector<HTMLElement>("[data-dialog-ok]") ??
          dialog;
        focusField(preferred);
      }
    }
    return () => {
      // The background can take the focus again only once it is no longer inert.
      release();
      if (previous && previous.isConnected) previous.focus();
    };
  }, []);

  useLayoutEffect(() => {
    const target = pendingFocus.current;
    if (!target || target.offsetParent === null) return;
    pendingFocus.current = null;
    focusField(target);
  }, [currentTab]);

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
        const items = focusableIn(dialog);
        ((event.shiftKey ? items[items.length - 1] : items[0]) ?? dialog).focus();
      }
    };
    document.addEventListener("keydown", onDocumentKeyDown, true);
    return () => {
      document.removeEventListener("keydown", onDocumentKeyDown, true);
      const index = openDialogs.indexOf(dialog);
      if (index >= 0) openDialogs.splice(index, 1);
    };
  }, []);

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    // Keep keystrokes inside the modal: the canvas shortcuts must not see them.
    event.stopPropagation();
    // Enter and Escape that confirm or abandon text being composed (Chinese,
    // Japanese, Korean input) are not answers to the dialog.
    if (isComposing(event)) return;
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
      // The dialog itself holds the focus after a click on its title or its
      // margin. It is not a stop of its own: from there, as from outside,
      // Tab goes to the first stop and Shift+Tab to the last.
      const atLarge = active === dialog || !dialog.contains(active);
      if (event.shiftKey && (active === first || atLarge)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (active === last || atLarge)) {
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
                      data-invalid={invalidTabs.has(tab.id) ? "true" : undefined}
                      onClick={() => selectTab(tab.id)}
                      onKeyDown={onTabKeyDown}
                    >
                      {tab.label}
                      {invalidTabs.has(tab.id) && (
                        <>
                          <span className="dialog-tab-mark" aria-hidden="true" />
                          <span className="sr-only"> (has an entry to correct)</span>
                        </>
                      )}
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
                    data-dialog-panel={tab.id}
                    hidden={tab.id !== currentTab}
                  >
                    <DialogTabContext.Provider value={tab.id}>{tab.content}</DialogTabContext.Provider>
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
              <span className="dialog-invalid" role="status" data-testid={`${testId}-invalid`}>
                {invalidMessage(invalid, currentTab ?? null, otherInvalidTabs)}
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

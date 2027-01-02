// What the user is told when a file has been opened and is not simply what
// it was: the loader of the engine converted it from an older format, left
// out what it does not know, reset a display value (rules, section 20.2), or
// the editor had to put the diagram right (model/integrity.ts).
//
// The loader's warnings are shown as it gives them: its path into the file
// and its message. Only the word in front of each entry and the sentences
// around the list are written here.
import type { LoadedProject, LoadWarning } from "../engine/bindings";
import type { IntegrityReport } from "../model/integrity";
import type { PromptItem } from "../store/ui";

export interface LoadReport {
  title: string;
  message: string;
  items: PromptItem[];
  /** The report as plain text, for the clipboard. */
  copyText: string;
  /** The open document is no longer what the file holds, so it counts as modified. */
  modified: boolean;
}

/** The word in front of an entry, by the code of the loader's warning. An unknown code is shown as it is. */
const WARNING_KINDS: Record<string, string> = {
  "migration-note": "Converted",
  "unknown-field": "Not read",
  "display-value-reset": "Reset",
};

const REPAIR_KIND = "Repaired";
const LOOK_KIND = "Check";

const warningItem = (warning: LoadWarning): PromptItem => ({
  kind: WARNING_KINDS[warning.code] ?? warning.code,
  path: warning.path,
  message: warning.message,
});

const plain = (item: PromptItem) => `- ${item.kind}${item.path === "" ? "" : `, ${item.path}`}: ${item.message}`;

/**
 * The report for a file that was opened, or `null` when the file was read as
 * it is and there is nothing to tell.
 */
export function describeLoad(
  name: string,
  loaded: Pick<LoadedProject, "migratedFrom" | "warnings" | "project">,
  integrity: Pick<IntegrityReport, "repairs" | "warnings">,
): LoadReport | null {
  const items: PromptItem[] = [
    ...loaded.warnings.map(warningItem),
    ...integrity.repairs.map((message) => ({ kind: REPAIR_KIND, path: "", message })),
    ...integrity.warnings.map((message) => ({ kind: LOOK_KIND, path: "", message })),
  ];
  const migrated = loaded.migratedFrom !== null;
  if (!migrated && items.length === 0) return null;

  const changed = migrated || loaded.warnings.length > 0 || integrity.repairs.length > 0;
  const title = migrated ? "The file was converted" : changed ? "The file was changed on opening" : "The file needs a look";
  const sentences: string[] = [];
  if (migrated) {
    sentences.push(
      `"${name}" was written in file format ${loaded.migratedFrom} and was converted to the current format ${loaded.project.schemaVersion}.`,
    );
  } else if (changed) {
    sentences.push(`"${name}" held entries that could not be used as written.`);
  } else {
    sentences.push(`"${name}" was opened as it is. Some entries may not be what was meant.`);
  }
  if (changed) sentences.push("The file itself is unchanged until you save.");
  if (items.length > 0 && changed) sentences.push("Read the list before you go on: it says what was changed and what is left for you to enter.");
  const message = sentences.join(" ");

  return {
    title,
    message,
    items,
    copyText: [title, message, ...(items.length > 0 ? ["", ...items.map(plain)] : [])].join("\n"),
    modified: changed,
  };
}

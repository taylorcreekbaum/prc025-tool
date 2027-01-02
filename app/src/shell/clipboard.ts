// Putting text on the clipboard, for the "Copy" button of a message box.

/**
 * Copy `text` to the clipboard. Resolves false when neither way the browser
 * offers worked (the user can still select the text and copy it by hand).
 */
export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Refused (no permission, or the page is not the active one): try the older way.
  }
  // Inside the open dialog when there is one: everything else is inert while it is shown.
  const host = document.activeElement?.closest<HTMLElement>('[role="dialog"], [role="alertdialog"]') ?? document.body;
  const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.setAttribute("aria-hidden", "true");
  area.style.position = "fixed";
  area.style.opacity = "0";
  host.appendChild(area);
  try {
    area.select();
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    area.remove();
    before?.focus();
  }
}

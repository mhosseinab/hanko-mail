/** What the tab key reaches. */
export const FOCUSABLE = 'button:not([disabled]),[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

/** For a control that goes away with the focus: the focus goes to the control before it, or to the page's heading. Never to one after it, which may delete or send. */
export function focusBefore(gone: HTMLElement) {
  const before = [...document.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((e) => e.compareDocumentPosition(gone) & Node.DOCUMENT_POSITION_FOLLOWING && e.getClientRects().length > 0);
  const to = before.at(-1);
  if (to) to.focus();
  else focusHeading();
}

/** The focus on the title of the page, the last h1: the settings navigation has one before it. */
export function focusHeading() {
  const title = [...document.querySelectorAll("h1")].at(-1);
  if (!title) return;
  title.tabIndex = -1;
  title.focus();
}

/** A blur that is only the window's: the same element has the focus when the window is back. */
export const stillFocused = (blur: { target: EventTarget }) => blur.target === document.activeElement;

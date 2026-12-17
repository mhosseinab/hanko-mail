import { Mark, type Editor } from "@tiptap/react";
import { TextSelection } from "@tiptap/pm/state";

// Template fill-ins: <mark> in the text. Tab selects the next one; what is typed then replaces it
// without the mark, so a filled fill-in becomes plain text.

/** Selects the next fill-in after the cursor (wrapping to the first), or with `first` the first one. False when there is none. */
export function nextFill(editor: Editor, first = false): boolean {
  const { state } = editor;
  const ranges: { from: number; to: number }[] = [];
  state.doc.descendants((node, pos) => {
    if (!node.isText || !node.marks.some((m) => m.type.name === "fill")) return;
    const last = ranges[ranges.length - 1];
    if (last && last.to === pos) last.to = pos + node.nodeSize;
    else ranges.push({ from: pos, to: pos + node.nodeSize });
  });
  const next = (first ? undefined : ranges.find((r) => r.from >= state.selection.to)) ?? ranges[0];
  if (!next) return false;
  const tr = state.tr.setSelection(TextSelection.create(state.doc, next.from, next.to)).setStoredMarks([]);
  editor.view.dispatch(tr.scrollIntoView());
  return true;
}

export const FillMark = Mark.create({
  name: "fill",
  inclusive: false,
  parseHTML: () => [{ tag: "mark" }],
  renderHTML: () => ["mark", 0],
  addKeyboardShortcuts() {
    return { Tab: () => nextFill(this.editor) };
  },
});

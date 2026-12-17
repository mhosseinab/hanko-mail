import Image from "@tiptap/extension-image";
import TextAlign from "@tiptap/extension-text-align";
import { Color, FontFamily, FontSize, TextStyle } from "@tiptap/extension-text-style";
import { EditorContent, useEditor, useEditorState, type Editor } from "@tiptap/react";

/** What the composer may ask of the text: formatting, links, adding at the end, the cursor. */
export interface EditorCommands {
  toggle: (mark: Toggle) => void;
  /** Font, size and colour of the selection; null puts back the default. */
  style: (what: "fontFamily" | "fontSize" | "color", value: string | null) => void;
  align: (to: "left" | "center" | "right") => void;
  indent: (more: boolean) => void;
  /** Takes away all formatting of the selection, or of the whole text with `all`. */
  clear: (all?: boolean) => void;
  setLink: (href: string) => void;
  /** The selected text, for the link pop-over. */
  selected: () => string;
  /** Link the selection, or put `text` linked where the cursor is when it differs. */
  link: (text: string, href: string) => void;
  insertText: (text: string) => void;
  /** Put `html` where the cursor is, then select its first fill-in if it has one. */
  insertHtml: (html: string) => void;
  /** Make the selection a template fill-in, or plain text again. */
  fill: () => void;
  /** Select the next template fill-in (Tab does the same). */
  nextFill: () => boolean;
  /** Select the first template fill-in and put the keyboard there. */
  firstFill: () => void;
  insertImage: (src: string) => void;
  spellcheck: (on: boolean) => void;
  unsetLink: () => void;
  append: (html: string) => void;
  /** Put `html` in place of all the text, as one step that one undo takes back. */
  replaceAll: (html: string) => void;
  undo: () => void;
  redo: () => void;
  focus: () => void;
}

export type Toggle = "bold" | "italic" | "underline" | "bulletList" | "orderedList" | "blockquote";

const commandsOf = (editor: Editor): EditorCommands => ({
  toggle: (mark) => {
    const c = editor.chain().focus();
    ({ bold: () => c.toggleBold(), italic: () => c.toggleItalic(), underline: () => c.toggleUnderline(), bulletList: () => c.toggleBulletList(), orderedList: () => c.toggleOrderedList(), blockquote: () => c.toggleBlockquote() })[mark]().run();
  },
  style: (what, value) => {
    const c = editor.chain().focus();
    const set = { fontFamily: () => (value ? c.setFontFamily(value) : c.unsetFontFamily()), fontSize: () => (value ? c.setFontSize(value) : c.unsetFontSize()), color: () => (value ? c.setColor(value) : c.unsetColor()) };
    set[what]().removeEmptyTextStyle().run();
  },
  align: (to) => void editor.chain().focus().setTextAlign(to).run(),
  indent: (more) => void (more ? editor.chain().focus().sinkListItem("listItem").run() : editor.chain().focus().liftListItem("listItem").run()),
  clear: (all) => void (all ? editor.chain().focus().selectAll() : editor.chain().focus()).unsetAllMarks().clearNodes().unsetTextAlign().run(),
  selected: () => editor.state.doc.textBetween(editor.state.selection.from, editor.state.selection.to, " "),
  link: (text, href) => {
    const { from, to } = editor.state.selection;
    const same = from !== to && editor.state.doc.textBetween(from, to, " ") === text;
    if (same) editor.chain().focus().extendMarkRange("link").setLink({ href }).run();
    else editor.chain().focus().insertContent({ type: "text", text: text || href, marks: [{ type: "link", attrs: { href } }] }).run();
  },
  insertText: (text) => void editor.chain().focus().insertContent(text).run(),
  insertHtml: (html) => {
    const at = editor.state.selection.from;
    editor.chain().focus().insertContent(html).run();
    const end = editor.state.selection.from;
    // To the first fill-in of what was put in, or else after it.
    editor.commands.setTextSelection(at);
    if (!nextFill(editor) || editor.state.selection.from < at || editor.state.selection.from > end) editor.commands.setTextSelection(end);
  },
  nextFill: () => nextFill(editor),
  firstFill: () => void (nextFill(editor, true), editor.commands.focus()),
  fill: () => void editor.chain().focus().toggleMark("fill").run(),
  insertImage: (src) => void editor.chain().focus().setImage({ src }).run(),
  spellcheck: (on) => editor.view.dom.setAttribute("spellcheck", String(on)),
  setLink: (href) => void editor.chain().focus().extendMarkRange("link").setLink({ href }).run(),
  unsetLink: () => void editor.chain().focus().extendMarkRange("link").unsetLink().run(),
  append: (html) => void editor.chain().focus("end").insertContent(html).run(),
  // Its own step in the history, whatever came just before: one undo takes back exactly this.
  replaceAll: (html) =>
    void editor
      .chain()
      .focus()
      .command(({ tr }) => (closeHistory(tr), true))
      .selectAll()
      .insertContent(html)
      .run(),
  undo: () => void editor.chain().focus().undo().run(),
  redo: () => void editor.chain().focus().redo().run(),
  focus: () => void editor.commands.focus(),
});
import StarterKit from "@tiptap/starter-kit";
import { useEffect, useRef, useState } from "react";
import type { EditorView } from "@tiptap/pm/view";
import { closeHistory } from "@tiptap/pm/history";
import { FillMark, nextFill } from "./fillMark";

// The composer's text (`body` style): Tiptap, kept from the old composer. Its
// toolbar lives outside (the "Aa" popover and Link); content styles come from the tokens.

export type Marks = { bold: boolean; italic: boolean; underline: boolean; bulletList: boolean; orderedList: boolean; blockquote: boolean; link: boolean; canUndo: boolean; canRedo: boolean };
export const NO_MARKS: Marks = { bold: false, italic: false, underline: false, bulletList: false, orderedList: false, blockquote: false, link: false, canUndo: false, canRedo: false };

const extensions = [
  StarterKit.configure({ link: { openOnClick: false } }),
  Image.configure({ inline: true, allowBase64: true }),
  TextStyle,
  FontFamily,
  FontSize,
  Color,
  TextAlign.configure({ types: ["paragraph", "heading"] }),
  FillMark,
];

/** Read a picture file as a data: address, for a picture put in the text. */
export const asDataUrl = (file: File) =>
  new Promise<string>((done, fail) => {
    const r = new FileReader();
    r.onload = () => done(String(r.result));
    r.onerror = () => fail(r.error);
    r.readAsDataURL(file);
  });

interface RichEditorProps {
  initial: string;
  onChange: (html: string) => void;
  label: string;
  autoFocus?: boolean;
  /** Hands out the editor and its marks as they change, for the "Aa" popover and Link. */
  onEditor?: (commands: EditorCommands) => void;
  onMarks?: (marks: Marks) => void;
  /** Files dropped or pasted that are not pictures: the editor keeps only pictures. */
  onOtherFiles?: (files: File[]) => void;
  /** "/" pressed while the text is empty: Help me write. */
  onSlash?: () => void;
  /** The original beside a suggested rewrite: the same text, secondary. */
  muted?: boolean;
}

const CONTENT =
  "min-h-full text-body text-primary outline-none [&_p]:m-0 [&_p+p]:mt-6 [&_a]:text-brand-text [&_a]:underline [&_blockquote]:ml-0 [&_blockquote]:border-l-2 [&_blockquote]:border-border [&_blockquote]:pl-3 [&_blockquote]:text-secondary [&_ul]:list-disc [&_ul]:pl-6 [&_ol]:list-decimal [&_ol]:pl-6 [&_img]:inline [&_img]:max-w-full [&_mark]:bg-soft! [&_mark]:px-1 [&_mark]:text-brand-text! [&_mark]:border [&_mark]:border-dashed [&_mark]:border-brand-text";

export function RichEditor({ initial, onChange, label, autoFocus, onEditor, onMarks, onOtherFiles, onSlash, muted }: RichEditorProps) {
  // The editor's options must stay the same object from render to render: Tiptap resets its
  // options when they differ, which lost the undo history. The callbacks are read through refs.
  const latest = useRef({ onChange, onOtherFiles, onSlash });
  latest.current = { onChange, onOtherFiles, onSlash };
  const take = (files: FileList | null | undefined, put: (url: string) => void): boolean => {
    const list = [...(files ?? [])];
    if (list.length === 0) return false;
    const pictures = list.filter((f) => f.type.startsWith("image/"));
    const other = list.filter((f) => !f.type.startsWith("image/"));
    for (const f of pictures) void asDataUrl(f).then(put);
    if (other.length) latest.current.onOtherFiles?.(other);
    return true;
  };
  const [options] = useState(() => ({
    extensions,
    content: initial,
    autofocus: autoFocus ? ("start" as const) : false,
    // Each paragraph runs right-to-left or left-to-right by its own first strong letter, in the
    // sent mail as well.
    textDirection: "auto" as const,
    editorProps: {
      attributes: { "aria-label": label, role: "textbox", "aria-multiline": "true", class: CONTENT },
      handleKeyDown: (view: EditorView, event: KeyboardEvent) => {
        const empty = view.state.doc.textContent === "" && view.state.doc.childCount <= 1;
        if (event.key !== "/" || !empty || !latest.current.onSlash) return false;
        latest.current.onSlash();
        return true;
      },
      handleDrop: (view: EditorView, event: Event) => take((event as DragEvent).dataTransfer?.files, (src) => view.dispatch(view.state.tr.replaceSelectionWith(view.state.schema.nodes.image.create({ src })))),
      handlePaste: (view: EditorView, event: ClipboardEvent) => take(event.clipboardData?.files, (src) => view.dispatch(view.state.tr.replaceSelectionWith(view.state.schema.nodes.image.create({ src })))),
    },
    onUpdate: ({ editor }: { editor: Editor }) => latest.current.onChange(editor.isEmpty ? "" : editor.getHTML()),
  }));
  const editor = useEditor(options);
  const marks = useEditorState({
    editor,
    selector: ({ editor }) =>
      editor && {
        bold: editor.isActive("bold"),
        italic: editor.isActive("italic"),
        underline: editor.isActive("underline"),
        bulletList: editor.isActive("bulletList"),
        orderedList: editor.isActive("orderedList"),
        blockquote: editor.isActive("blockquote"),
        link: editor.isActive("link"),
        canUndo: editor.can().undo(),
        canRedo: editor.can().redo(),
      },
  });
  useEffect(() => {
    if (editor) onEditor?.(commandsOf(editor));
  }, [editor]);
  useEffect(() => {
    if (marks) onMarks?.(marks);
  }, [marks?.bold, marks?.italic, marks?.underline, marks?.bulletList, marks?.orderedList, marks?.blockquote, marks?.link, marks?.canUndo, marks?.canRedo]);
  return <EditorContent editor={editor} className={`min-h-0 w-full flex-1 text-body ${muted ? "[&_.ProseMirror]:text-secondary text-secondary" : "text-primary"}`} />;
}

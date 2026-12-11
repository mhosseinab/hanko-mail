import Image from "@tiptap/extension-image";
import { EditorContent, useEditor, useEditorState, type Editor } from "@tiptap/react";

/** What the composer may ask of the text: formatting, links, adding at the end, the cursor. */
export interface EditorCommands {
  toggle: (mark: "bold" | "italic" | "underline" | "bulletList" | "orderedList") => void;
  setLink: (href: string) => void;
  unsetLink: () => void;
  append: (html: string) => void;
  /** Put `html` in place of all the text, as one step that one undo takes back. */
  replaceAll: (html: string) => void;
  undo: () => void;
  focus: () => void;
}

const commandsOf = (editor: Editor): EditorCommands => ({
  toggle: (mark) => {
    const c = editor.chain().focus();
    ({ bold: () => c.toggleBold(), italic: () => c.toggleItalic(), underline: () => c.toggleUnderline(), bulletList: () => c.toggleBulletList(), orderedList: () => c.toggleOrderedList() })[mark]().run();
  },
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
  focus: () => void editor.commands.focus(),
});
import StarterKit from "@tiptap/starter-kit";
import { useEffect, useRef, useState } from "react";
import type { EditorView } from "@tiptap/pm/view";
import { closeHistory } from "@tiptap/pm/history";

// The composer's text (Figma 10:824, `body` style): Tiptap, kept from the old composer. Its
// toolbar lives outside (the "Aa" popover and Link); content styles come from the tokens.

export type Marks = { bold: boolean; italic: boolean; underline: boolean; bulletList: boolean; orderedList: boolean; link: boolean };

const extensions = [StarterKit.configure({ link: { openOnClick: false } }), Image.configure({ inline: true, allowBase64: true })];

/** Read a picture file as a data: address, for a picture put in the text. */
const asDataUrl = (file: File) =>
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
  /** The original beside a suggested rewrite (10:1217): the same text, secondary. */
  muted?: boolean;
  node?: string;
}

const CONTENT =
  "min-h-full text-body text-primary outline-none [&_p]:m-0 [&_p+p]:mt-6 [&_a]:text-brand-text [&_a]:underline [&_blockquote]:ml-0 [&_blockquote]:border-l-2 [&_blockquote]:border-border [&_blockquote]:pl-3 [&_blockquote]:text-secondary [&_ul]:pl-6 [&_ol]:pl-6 [&_img]:inline [&_img]:max-w-full";

export function RichEditor({ initial, onChange, label, autoFocus, onEditor, onMarks, onOtherFiles, muted, node }: RichEditorProps) {
  // The editor's options must stay the same object from render to render: Tiptap resets its
  // options when they differ, which lost the undo history. The callbacks are read through refs.
  const latest = useRef({ onChange, onOtherFiles });
  latest.current = { onChange, onOtherFiles };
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
    editorProps: {
      attributes: { "aria-label": label, role: "textbox", "aria-multiline": "true", class: CONTENT },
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
        link: editor.isActive("link"),
      },
  });
  useEffect(() => {
    if (editor) onEditor?.(commandsOf(editor));
  }, [editor]);
  useEffect(() => {
    if (marks) onMarks?.(marks);
  }, [marks?.bold, marks?.italic, marks?.underline, marks?.bulletList, marks?.orderedList, marks?.link]);
  return <EditorContent data-node={node} editor={editor} className={`min-h-0 w-full flex-1 text-body ${muted ? "[&_.ProseMirror]:text-secondary text-secondary" : "text-primary"}`} />;
}

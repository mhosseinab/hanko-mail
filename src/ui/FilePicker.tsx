import { forwardRef } from "react";

/** The system's file chooser, unseen: call click() on it. Gives the chosen files. */
export const FilePicker = forwardRef<HTMLInputElement, { accept: string; onFiles: (files: File[]) => void }>(function FilePicker({ accept, onFiles }, ref) {
  return (
    <input ref={ref} type="file" accept={accept} hidden onChange={(e) => {
      const files = [...(e.target.files ?? [])];
      e.target.value = "";
      onFiles(files);
    }} />
  );
});

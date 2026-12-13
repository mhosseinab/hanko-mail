import { useEffect } from "react";
import { FactsDialog } from "../../../patterns/FactsDialog";
import { useApp } from "../../../state";
import { filesForServer, readFiles } from "./meaningWords";

// May the text of attached files be sent? One question covers both who would get it: the AI that
// answers, and the server that searches by meaning, which is named. "Not now" turns on neither.
export function ReadFilesDialog() {
  const s = useApp();
  const { readFilesAsked: ai, meaningFilesAsked: server } = s;
  const no = () => (s.declineReadFiles(), s.declineMeaningFiles());
  useEffect(() => no, []);
  if (!ai && !server) return null;
  const yes = () => {
    if (ai) void s.agreeReadFiles();
    if (server) void s.agreeMeaningFiles();
  };
  return <FactsDialog open {...(ai ? readFiles(s.aiStatus?.host || "the AI you connect", server) : filesForServer(server!))} cancel="Not now" narrow={s.narrow} onConfirm={yes} onClose={no} />;
}

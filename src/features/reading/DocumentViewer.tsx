import { memo, useState } from "react";
import { useApp } from "../../state";
import type { AttachmentText } from "../../types";
import { FormattedText } from "../../ui/FormattedText";
import { ScrollStack } from "../../ui/ScrollStack";
import { Text } from "../../ui/Text";
import { Well } from "../../ui/Well";
import type { FileViewerProps } from "./FileViewer";
import { MailBody } from "./MailBody";
import { Loading, ViewerFrame } from "./ViewerFrame";

/** Files name no sources: their words stay as they are. */
const whole = (text: string) => [text];
const nothing = () => {};
const Piece = memo(({ html }: { html: string }) => <FormattedText html={html} variant="ui" split={whole} onCite={nothing} />);

/** An attached web page in the same locked frame as mail, or the text and tables of a Word file or a sheet. */
export function DocumentViewer({ file, notices }: FileViewerProps) {
  const readFile = useApp((s) => s.readFile);
  const [read, setRead] = useState<AttachmentText | string | null>(null);
  const [shown, setShown] = useState(0);
  const text = typeof read === "string" ? null : read;

  const next = async () => {
    if (read === null) {
      setRead(await readFile(file));
      setShown(1);
    } else if (text && shown < text.pieces.length) setShown(shown + 1);
  };

  return (
    <ViewerFrame file={file} notices={notices} openable={read !== null && (text?.openable ?? true)}>
      <ScrollStack
        label="Document" count={shown} onNearEnd={() => void next()}
        end={read === null ? <Loading>Opening the file…</Loading> : typeof read === "string" && <Text tone="danger">{read}</Text>}
      >
        {text?.note && <Text tone="secondary">{text.note}</Text>}
        {text && text.pieces.length > 0 && (
          <Well tone="surface">
            {text.webPage
              ? <MailBody html={text.pieces[0]} plain="" images={false} />
              : text.pieces.slice(0, shown).map((html, i) => <Piece key={i} html={html} />)}
          </Well>
        )}
      </ScrollStack>
    </ViewerFrame>
  );
}

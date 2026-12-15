import { useEffect, useState } from "react";
import { longTime } from "../../lib/dates";
import { SenderLine } from "../../patterns/SenderLine";
import { useApp } from "../../state";
import { Divider } from "../../ui/Divider";
import { ExpandRow } from "../../ui/ExpandRow";
import { Text } from "../../ui/Text";
import type { MessageDetail, MessageSummary } from "../../types";
import { initialsOf } from "../mail-list/rows";
import { MessageContent } from "./MessageContent";
import { useWarnings } from "./warnings";

/** An earlier message of the conversation: one line, which opens the whole message under it. */
export function EarlierMessage({ t, narrow }: { t: MessageSummary; narrow: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <ExpandRow expanded={open} onToggle={() => setOpen(!open)}>
        <SenderLine initials={initialsOf(t.fromName)} name={t.fromName} detail={open ? t.fromAddress : t.preview} time={longTime(new Date(t.date * 1000), new Date())} compact={narrow} />
      </ExpandRow>
      {open && <Opened id={t.id} />}
    </>
  );
}

function Opened({ id }: { id: number }) {
  const readEarlier = useApp((s) => s.readEarlier);
  /** The message, or why it cannot be read. */
  const [read, setRead] = useState<MessageDetail | string | null>(null);
  useEffect(() => {
    let here = true;
    void readEarlier(id, () => here).then((r) => here && setRead(r));
    return () => void (here = false);
  }, [id, readEarlier]);
  if (read === null) return <Text tone="secondary">Opening…</Text>;
  if (typeof read === "string") return <Text tone="danger">{read}</Text>;
  return (
    <>
      <Content m={read} />
      <Divider />
    </>
  );
}

function Content({ m }: { m: MessageDetail }) {
  const [imagesShown, setImagesShown] = useState(false);
  return <MessageContent m={m} w={useWarnings(m)} imagesShown={imagesShown} onShowImages={() => setImagesShown(true)} />;
}

import { useRef, useState } from "react";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import type { MessageDetail } from "../../types";
import { imageSenders, type Warnings } from "./warnings";

// The notices between the sender and the body (plan D22), in this order, each only when it applies.
interface NoticesProps {
  m: MessageDetail;
  w: Warnings;
  imagesShown: boolean;
  onShowImages: () => void;
  nodes?: { danger?: string; images?: string; list?: string };
}

export function Notices({ m, w, imagesShown, onShowImages, nodes = {} }: NoticesProps) {
  const narrow = useApp((x) => x.narrow);
  const s = useApp();
  const [why, setWhy] = useState(false);
  const [menu, setMenu] = useState(false);
  const more = useRef<HTMLSpanElement>(null);
  const address = m.fromAddress.trim().toLowerCase();
  const always = () => {
    const trusted = imageSenders(s.settings.image_senders);
    void s.setSetting("image_senders", JSON.stringify([...trusted.filter((a) => a !== address), address]));
    setMenu(false);
    onShowImages();
  };
  const claimed = m.fromName || m.fromAddress;
  return (
    <>
      {w.reasons.length > 0 && (
        <Banner
          tone="danger"
          title="This message may not be from who it says"
          text={`It claims to be from ${claimed}, but ${w.reasons.length === 1 && w.reasons[0].toLowerCase().includes("confirm") ? "the server could not confirm the sender" : "something about it does not add up"}. Do not open links or attachments unless you expected it.`}
          action={{ label: why ? "Hide" : "Why?", onClick: () => setWhy(!why) }}
          node={nodes.danger}
        />
      )}
      {why && (
        <ul className="m-0 flex flex-col gap-1 pl-5">
          {w.reasons.map((r) => (
            <li key={r}>
              <Text variant="small" tone="secondary">{r}</Text>
            </li>
          ))}
        </ul>
      )}
      {w.remoteImages && !imagesShown && !w.alwaysImages && (
        <Banner
          tone="warning"
          line={narrow}
          title={narrow ? "Images from the internet are hidden." : "Images from the internet are hidden"}
          text="Loading them can tell the sender that you opened this mail."
          action={{ label: "Show images", onClick: onShowImages }}
          extra={
            w.confirmed && (
              <span ref={more}>
                <IconButton icon="chevron-down" label="More image choices" onClick={() => setMenu(true)} />
              </span>
            )
          }
          node={nodes.images}
        />
      )}
      <Menu anchor={more} open={menu} onClose={() => setMenu(false)} label="Images" width={280}>
        <MenuItem label="Always from this sender" onSelect={always} />
      </Menu>
      {/* A narrow window has Unsubscribe in More (R08 draws no list notice). */}
      {m.unsubscribe && !narrow && (
        <Banner tone="info" title="This is a mailing list" text="You can ask to be taken off it without leaving HankoMail." action={{ label: "Unsubscribe", onClick: () => void s.unsubscribe() }} node={nodes.list} />
      )}
      {w.note && <Text variant="small" tone="muted">{w.note}</Text>}
    </>
  );
}

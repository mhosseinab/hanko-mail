import { useState } from "react";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { InfoLine } from "../../ui/InfoLine";
import { TextButton } from "../../ui/TextButton";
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
  const address = m.fromAddress.trim().toLowerCase();
  const always = () => {
    const trusted = imageSenders(s.settings.image_senders);
    void s.setSetting("image_senders", JSON.stringify([...trusted.filter((a) => a !== address), address]));
    onShowImages();
  };
  const images = w.remoteImages && !imagesShown && !w.alwaysImages;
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
      {narrow ? (
        <>
          {w.remoteImages && !imagesShown && !w.alwaysImages && (
            <Banner tone="warning" line title="Images from the internet are hidden." text="Loading them can tell the sender that you opened this mail." action={{ label: "Show images", onClick: onShowImages }} node={nodes.images} />
          )}
          {/* A narrow window has Unsubscribe in More (R08 draws no list notice). */}
          {w.note && <Text variant="small" tone="muted">{w.note}</Text>}
        </>
      ) : (
        (w.note || images) && (
          <InfoLine node={nodes.images}>
            {w.note && <span>{w.note}</span>}
            {images && (
              <>
                <span>Images from the internet are hidden.</span>
                <TextButton label="Show images" link onClick={onShowImages} />
                {w.confirmed && <TextButton label="Always show from this sender" link onClick={always} />}
              </>
            )}
          </InfoLine>
        )
      )}
    </>
  );
}

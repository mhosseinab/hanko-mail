import { useRef, useState } from "react";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { InfoLine } from "../../ui/InfoLine";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import type { MessageDetail } from "../../types";
import { imageSenders, privacyNote, type Warnings } from "./warnings";
import { FollowUpNotice } from "./FollowUpNotice";
import { DeadlineNotice } from "./DeadlineNotice";
import { ScreenerNotice } from "./ScreenerNotice";

// The notices between the sender and the body, in this order, each only when it applies.
interface NoticesProps {
  m: MessageDetail;
  w: Warnings;
  imagesShown: boolean;
  onShowImages: () => void;
}

export function Notices({ m, w, imagesShown, onShowImages }: NoticesProps) {
  const narrow = useApp((x) => x.narrow);
  const s = useApp();
  const [why, setWhy] = useState(false);
  const [more, setMore] = useState(false);
  const moreAnchor = useRef<HTMLSpanElement>(null);
  const address = m.fromAddress.trim().toLowerCase();
  const always = () => {
    const trusted = imageSenders(s.settings.image_senders);
    void s.setSetting("image_senders", JSON.stringify([...trusted.filter((a) => a !== address), address]));
    onShowImages();
  };
  const images = w.remoteImages && !imagesShown && !w.alwaysImages;
  const note = privacyNote(w.pixels, w.links, w.remoteImages && !images);
  const claimed = m.fromName || m.fromAddress;
  return (
    <>
      <ScreenerNotice m={m} />
      <DeadlineNotice id={m.id} />
      <FollowUpNotice id={m.id} />
      {w.reasons.length > 0 && (
        <Banner
          tone="danger"
          title="This message may not be from who it says"
          text={`It claims to be from ${claimed}, but ${w.reasons.length === 1 && w.reasons[0].toLowerCase().includes("confirm") ? "the server could not confirm the sender" : "something about it does not add up"}. Do not open links or attachments unless you expected it.`}
          action={{ label: why ? "Hide" : "Why?", onClick: () => setWhy(!why) }}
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
            <Banner tone="warning" line title="Images from the internet are hidden." text="Loading them can tell the sender that you opened this mail." action={{ label: "Show images", onClick: onShowImages }} />
          )}
          {/* A narrow window has Unsubscribe in More. */}
          {note && <Text variant="small" tone="muted">{note}</Text>}
        </>
      ) : (
        (note || images) && (
          <InfoLine
            actions={
              images && (
                <>
                  <Button onClick={onShowImages}>Show images</Button>
                  {w.confirmed && (
                    <span ref={moreAnchor} className="-ml-2">
                      <IconButton icon="chevron-down" label="More image options" onClick={() => setMore(!more)} />
                    </span>
                  )}
                  <Menu anchor={moreAnchor} open={more} onClose={() => setMore(false)} label="Image options">
                    <MenuItem icon="check" label="Always show images from this sender" onSelect={() => (setMore(false), always())} />
                  </Menu>
                </>
              )
            }
          >
            {note && <span>{note}</span>}
            {images && <span>Images from the internet are hidden.</span>}
          </InfoLine>
        )
      )}
    </>
  );
}

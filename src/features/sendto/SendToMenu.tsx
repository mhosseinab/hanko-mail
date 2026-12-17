import { useRef } from "react";
import { useApp } from "../../state";
import { Menu, MenuItem } from "../../ui/Menu";
import { Divider } from "../../ui/Divider";
import { placeList, type Place } from "../../lib/places";

const host = (url: string) => {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
};

/** "Send to" in a message's More menu (frame 12a): a submenu of the places, each with its host,
 * and "Add a place…". A single place stays one item, "Send to <name>…". Nothing is sent from
 * here: choosing a place opens the preview. */
export function SendToMenu({ messageId, onAdd }: { messageId: number; onAdd: () => void }) {
  const s = useApp();
  const row = useRef<HTMLSpanElement>(null);
  const places = placeList(s.settings.send_to_places);
  const open = (p: Place) => (s.setPicker(null), void s.openSendTo(messageId, p));
  if (places.length === 0) return null;
  if (places.length === 1) return <MenuItem icon="webhook" label={`Send to ${places[0].name}…`} onSelect={() => open(places[0])} />;
  const shown = s.picker === "sendto";
  return (
    <>
      <span ref={row} className="flex">
        <MenuItem icon="webhook" label="Send to" submenu={shown ? "open" : "closed"} onSelect={() => s.setPicker(shown ? "more" : "sendto")} />
      </span>
      <Menu anchor={row} open={shown} onClose={() => s.setPicker(null)} label="Send to" title="Send to" width={320} placement="right-start">
        {places.map((p, i) => <MenuItem key={i} icon="webhook" label={p.name} detail={host(p.url)} quiet onSelect={() => open(p)} />)}
        <Divider />
        <MenuItem icon="plus" label="Add a place…" onSelect={() => (s.setPicker(null), onAdd())} />
      </Menu>
    </>
  );
}

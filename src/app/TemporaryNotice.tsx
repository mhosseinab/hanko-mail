import { useState } from "react";
import { Banner } from "../ui/Banner";

/** Started without a system keyring: the database's key lives only in memory, so this session
 * is not kept (src-tauri/src/app.rs). Says so in a corner, over whatever is on screen. */
export function TemporaryNotice() {
  const [shown, setShown] = useState(true);
  if (!shown) return null;
  return (
    <section aria-label="Temporary session" className="fixed bottom-4 left-4 z-30 w-[420px] max-w-[calc(100vw-2rem)]">
      <Banner tone="warning" title="Nothing is kept after you quit"
        text="There is no system keyring to hold the key of your mail. To keep it, start a keyring service such as GNOME Keyring or KWallet, then open HankoMail again."
        action={{ label: "Hide", onClick: () => setShown(false) }} />
    </section>
  );
}

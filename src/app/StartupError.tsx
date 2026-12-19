import { backend } from "../backend";
import { EmptyState } from "../patterns/EmptyState";

/** The engine could not start (no system keyring, say): the window says why, in place of the app. */
export function StartupError({ reason }: { reason: string }) {
  const keyring = /system keyring/i.test(reason) ? " Start a keyring service, such as GNOME Keyring or KWallet, then open HankoMail again." : "";
  return (
    <div data-tauri-drag-region className="flex h-screen w-screen items-center justify-center p-8">
      <div className="min-h-[340px] w-[440px] max-w-full">
        <EmptyState tag="Something went wrong" icon="info-circle" tone="warning" title="HankoMail could not start" text={keyring ? reason.replace(/[.!?]?\s*$/, ".") + keyring : reason} action={{ label: "Quit", onClick: () => void backend.windowAction("close") }} />
      </div>
    </div>
  );
}

import type { ReactNode } from "react";
import { Notice } from "../../../patterns/Notice";
import { ProgressWell } from "../../../patterns/ProgressWell";
import { useApp } from "../../../state";
import type { MeaningStatus } from "../../../types";
import { Button } from "../../../ui/Button";
import { Divider } from "../../../ui/Divider";
import { SettingRow } from "../../../ui/SettingRow";
import type { Asking } from "./MeaningDialogs";
import { count, hereHost, hostOf, languagesOf, megabytes, modelName } from "./meaningWords";

interface Props {
  status: MeaningStatus;
  onChoose: (way: "model" | "server") => void;
  onAsk: (about: Asking) => void;
}

/** Search by meaning as it is now: what does it, how far it is, what went wrong, and what can be done. */
export function MeaningState({ status: m, onChoose, onAsk }: Props) {
  const s = useApp();
  const server = m.model === "server";
  const host = m.server ?? "the server";
  const used = server ? host : modelName(m.model);
  const coming = m.next === "server" ? (s.meaningServer ? hostOf(s.meaningServer.address) : "the server") : modelName(m.next);
  const size = megabytes(m.diskBytes);
  const button = (label: string, onClick: () => void) => <Button key={label} size={s.narrow ? 44 : 36} wide={s.narrow} onClick={onClick}>{label}</Button>;
  const both = (...buttons: ReactNode[]) => <div className={s.narrow ? "flex w-full flex-col gap-2" : "flex flex-wrap gap-2"}>{buttons}</div>;
  const retry = button("Try again", () => void s.meaningOn());
  const keep = button(`Keep ${used}`, () => void s.cancelMeaningDownload());

  if (m.state === "off") {
    if (!m.model || !(m.modelHere || m.vectorsHere || server)) return null;
    const kept = !m.vectorsHere || !m.indexed ? used : `${used}, and what was prepared from ${count(m.indexed)} messages`;
    return <SettingRow stack={s.narrow} title="Still on this computer" description={`${server ? `The settings of ${kept}` : kept}${m.diskBytes ? ` · ${size}` : ""}. Turn it on again to use ${kept === used && !server ? "it" : "them"}.`}>{button("Remove from this computer", () => onAsk("remove"))}</SettingRow>;
  }

  if (m.state === "failed") {
    const words = "Ask Hanko finds mail by its words.";
    const [title, buttons] = m.next ? [`${coming} could not be made ready`, [retry, keep]]
      : server ? [`${host} refused the request`, [button("Check the server", () => onChoose("server")), retry]]
      : m.modelHere ? ["Search by meaning stopped", [retry, button("Choose another", () => onChoose("model"))]]
      : ["The download did not finish", [button("Download again", () => void s.meaningOn()), button("Choose another", () => onChoose("model"))]];
    return <Notice large tone="danger" icon="alert-circle" title={title} text={`${m.error ?? ""} ${m.next ? `${used} goes on working.` : words}`.trim()}>{both(...buttons)}</Notice>;
  }

  const languages = languagesOf(s.meaningModels.find((x) => x.id === m.model));
  const ready = m.state === "ready";
  const goes = hereHost(host) ? "a program on this computer" : ready ? "the text of your mail and your questions go there, masked" : "the text of your mail goes there, masked";
  const what = m.next ? `In use until ${coming} is ready`
    : server ? [s.meaningServer?.model, goes].filter(Boolean).join(" · ")
    : `${languages} · runs on this computer${ready ? " · your mail is not sent" : ""}`;
  const row = <SettingRow stack={s.narrow} title={used} description={what}>{!m.next && button("Change", () => onChoose("model"))}</SettingRow>;
  const far = `${count(m.indexed)} of ${count(m.total)}`;

  if (ready)
    return (
      <div className="flex flex-col">
        {row}
        <Divider />
        <SettingRow stack={s.narrow} title={`${count(m.indexed)} messages are ready`} description={`${size} on this computer. ${server ? `New mail is sent as it arrives.${hereHost(host) ? "" : " History shows one line a day for this."}` : "New mail is added as it arrives."}`}>
          {button("Build again", () => onAsk("again"))}
        </SettingRow>
        {server && m.server && !m.filesAgreed && s.settings.ai_files === "on" && (
          <>
            <Divider />
            <SettingRow stack={s.narrow} title={`Attached files are not sent to ${m.server}`} description="Their text is found by its words only.">{button("Include attached files", s.askMeaningFiles)}</SettingRow>
          </>
        )}
      </div>
    );

  if (m.state === "downloading" && !m.next)
    return <Download title={`Downloading ${used}`} m={m} text="Until it is ready, Ask Hanko finds mail by its words.">{button("Cancel", () => void s.cancelMeaningDownload())}</Download>;
  const paused = m.state === "paused";
  if (m.next) {
    const after = m.next === "advanced" ? "It takes hours on a large mailbox and goes on in the background." : "It goes on in the background.";
    const then = server ? `Nothing is sent to ${host} any more when it is finished.` : `${used} is deleted when it is finished.`;
    const title = paused ? `Getting ${coming} ready is paused` : `Getting ${coming} ready`;
    const buttons = paused ? both(retry, keep) : keep;
    const text = paused ? `${m.error ?? ""} ${then}`.trim() : `${after} ${then}`;
    return (
      <div className="flex flex-col gap-2">
        {row}
        {m.state === "downloading" ? <Download title={title} m={m} text={text}>{buttons}</Download> : <ProgressWell title={title} count={far} value={m.indexed} max={m.total} quiet={paused} text={text}>{buttons}</ProgressWell>}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      {paused ? (
        <ProgressWell quiet title={`Paused at ${far}`} value={m.indexed} max={m.total} text={`${m.error ?? ""} The mail that is ready is in use; the rest is found by its words.`.trim()}>{retry}</ProgressWell>
      ) : (
        <ProgressWell title="Reading through your mail" count={far} value={m.indexed} max={m.total} text="This goes on in the background, newest mail first, and continues after a restart. Until it is finished, some mail is found by its words only." />
      )}
      {row}
    </div>
  );
}

const Download = ({ title, m, text, children }: { title: string; m: MeaningStatus; text: string; children: ReactNode }) => (
  <ProgressWell title={title} count={`${Math.round(m.downloaded / 1e6)} of ${megabytes(m.downloadBytes)}`} value={m.downloaded} max={m.downloadBytes} text={text}>{children}</ProgressWell>
);

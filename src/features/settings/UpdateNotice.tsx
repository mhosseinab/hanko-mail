import { useState } from "react";
import { REPOSITORY } from "../../lib/links";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { ProgressBar } from "../../ui/ProgressBar";
import { Text } from "../../ui/Text";

export function UpdateNotice({ about = false }: { about?: boolean }) {
  const update = useApp((s) => s.update);
  const phase = useApp((s) => s.updatePhase);
  const restarting = useApp((s) => s.restartRequested);
  const percent = useApp((s) => s.updatePercent);
  const error = useApp((s) => s.updateError);
  const ready = useApp((s) => s.downloadedVersion === update?.version);
  const dismissed = useApp((s) => s.dismissedVersion === update?.version);
  const install = useApp((s) => s.installUpdate);
  const later = useApp((s) => s.dismissUpdate);
  const openLink = useApp((s) => s.openLink);
  const [notes, setNotes] = useState("");
  if (!update || (!about && dismissed)) return null;

  const downloading = phase === "downloading";
  const showNotes = notes === update.version;
  const title = downloading
    ? `Downloading HankoMail ${update.version}${percent === null ? "…" : " · " + percent + "%"}`
    : `HankoMail ${update.version} is ${ready ? "ready to install" : "available"}`;
  const guidance = update.how === "system"
    ? "Use system updates if you added the HankoMail apt source. Otherwise, download the new .deb."
    : update.how === "download" ? "Use your package manager or download the new package." : null;
  return (
    <div className={about ? "" : "shrink-0 px-3 py-1"}>
      <Banner tone={error ? "danger" : "info"} icon={error ? "alert-circle" : "refresh"} title={title}
        text={<span className="flex flex-col gap-1">
          {error ?? guidance}
          {downloading && percent !== null && <ProgressBar label="Update download" value={percent} max={100} />}
          {showNotes && <span>{update.notes}</span>}
        </span>}
        extra={<>
          {update.notes && <Button variant="subtle" pressed={showNotes} onClick={() => setNotes(showNotes ? "" : update.version)}>What’s new</Button>}
          {(!about || restarting) && <Button variant="subtle" onClick={later}>Later</Button>}
          {update.how === "install"
            ? <Button variant="primary" disabled={restarting} onClick={() => void install()}>
                {restarting ? "Restart after download" : "Update and restart"}
              </Button>
            : <Button onClick={() => openLink(`${REPOSITORY}/releases/latest`)}>View downloads</Button>}
        </>}
      />
    </div>
  );
}

// The download can run while the user writes. Only the final save and installation are modal.
export function RestartDialog() {
  const phase = useApp((s) => s.updatePhase);
  const saving = phase === "saving";
  if (!saving && phase !== "installing") return null;
  return (
    <div onKeyDown={(e) => e.stopPropagation()}>
      <Dialog open label="Updating HankoMail" width={400} onClose={() => {}}>
        <div className="p-6" role="status">
          <Text variant="heading">{saving ? "Saving drafts…" : "Installing the update and restarting…"}</Text>
        </div>
      </Dialog>
    </div>
  );
}

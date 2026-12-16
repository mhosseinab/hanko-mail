import { Icon, type IconName, type IconTone } from "../ui/Icon";
import { IconButton } from "../ui/IconButton";
import { IconTile } from "../ui/IconTile";

/** The top of a small dialog (frames 2b, 4b, 12b): an optional icon, plain or on a 36 px soft tile,
 * the title at the subject size, and the close button at the right. Padding 24 / 24 / 0. */
interface DialogHeaderProps {
  title: string;
  icon?: IconName;
  /** The colour of a plain icon (2b draws Priority senders' in warning). */
  iconTone?: IconTone;
  /** Draw the icon on the soft accent tile (12b). */
  tile?: boolean;
  /** The id the dialog points `aria-labelledby` at, when it names itself by this title. */
  id?: string;
  onClose: () => void;
}

export function DialogHeader({ title, icon, iconTone = "brand", tile, id, onClose }: DialogHeaderProps) {
  return (
    <div className="flex w-full items-center gap-3 px-6 pt-6">
      {icon && (tile ? <IconTile icon={icon} size="small" /> : <Icon name={icon} size={20} tone={iconTone} />)}
      <h2 id={id} className="m-0 min-w-0 flex-1 truncate text-subject text-primary">{title}</h2>
      <IconButton icon="x" label="Close" onClick={onClose} />
    </div>
  );
}

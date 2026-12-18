import type { ReactNode } from "react";
import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";

// Something to know about the content beside it, in a narrow column: the action stands under the text.
interface NoticeProps {
  tone?: "warning" | "neutral";
  icon: IconName;
  title: string;
  text: ReactNode;
  action?: { label: string; primary?: boolean; onClick: () => void };
  secondaryAction?: { label: string; onClick: () => void };
  /** A 44 high action, for a finger. */
  touch?: boolean;
}

const grounds = { warning: "bg-warning-bg", neutral: "bg-subtle" };

export function Notice({ tone = "neutral", icon, title, text, action, secondaryAction, touch }: NoticeProps) {
  return (
    <div className={`flex w-full items-start rounded-4 gap-2.5 p-3 ${grounds[tone]}`}>
      <span className="mt-px flex"><Icon name={icon} size={18} tone={tone === "neutral" ? "secondary" : tone} /></span>
      <div className="flex min-w-0 flex-1 flex-col items-start gap-1">
        <h4 className="m-0 text-strong text-primary">{title}</h4>
        <p className="m-0 break-words text-small text-secondary">{text}</p>
        {action && (
          <span className="mt-1.5 flex flex-wrap gap-1">
            <Button size={touch ? 44 : 32} variant={action.primary ? "primary" : "neutral"} onClick={action.onClick}>{action.label}</Button>
            {secondaryAction && <Button size={touch ? 44 : 32} variant="subtle" onClick={secondaryAction.onClick}>{secondaryAction.label}</Button>}
          </span>
        )}
      </div>
    </div>
  );
}

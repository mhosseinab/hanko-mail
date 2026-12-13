import type { ReactNode } from "react";
import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";

// Something to know about the content beside it, in a narrow column: the action stands under the text.
interface NoticeProps {
  tone?: "warning" | "neutral" | "danger";
  icon: IconName;
  title: string;
  text: ReactNode;
  action?: { label: string; primary?: boolean; onClick: () => void };
  /** A 44 high action, for a finger. */
  touch?: boolean;
  /** In a wide page: more room and larger text. */
  large?: boolean;
  /** More than one button, under the text. */
  children?: ReactNode;
}

const grounds = { warning: "bg-warning-bg", neutral: "bg-subtle", danger: "bg-danger-bg" };

export function Notice({ tone = "neutral", icon, title, text, action, touch, large, children }: NoticeProps) {
  return (
    <div className={`flex w-full items-start rounded-4 ${large ? "gap-3 p-4" : "gap-2.5 p-3"} ${grounds[tone]}`}>
      <span className="mt-px flex"><Icon name={icon} size={18} tone={tone === "neutral" ? "secondary" : tone} /></span>
      <div className="flex min-w-0 flex-1 flex-col items-start gap-1">
        <h4 className="m-0 text-strong text-primary">{title}</h4>
        <p className={`m-0 break-words text-secondary ${large ? "text-ui" : "text-small"}`}>{text}</p>
        {action && (
          <span className="mt-1.5 flex">
            <Button size={touch ? 44 : 32} variant={action.primary ? "primary" : "neutral"} onClick={action.onClick}>{action.label}</Button>
          </span>
        )}
        {children && <div className="mt-2 w-full">{children}</div>}
      </div>
    </div>
  );
}

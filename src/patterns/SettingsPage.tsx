import type { ReactNode } from "react";
import { Switch } from "../ui/Switch";
import { Tag, type TagTone } from "../ui/Tag";

/** A settings page (Figma 13:1454 header, 13:1461 subtitle): title, optional status and switch, subtitle, then the content, 24 apart. */
interface SettingsPageProps {
  title: string;
  status?: { text: string; tone: TagTone };
  toggle?: { checked: boolean; onChange: (on: boolean) => void; label: string };
  subtitle?: string;
  node?: string;
  parts?: { status?: string; toggle?: string; subtitle?: string };
  children: ReactNode;
}

export function SettingsPage({ title, status, toggle, subtitle, node, parts = {}, children }: SettingsPageProps) {
  return (
    <div className="flex w-full flex-col gap-6">
      <div className="flex flex-col gap-6">
        <div data-node={node} className={`flex items-center gap-3 ${status || toggle ? "h-[42px]" : "h-8"}`}>
          <h1 className="m-0 min-w-0 flex-1 text-title text-primary">{title}</h1>
          {status && <Tag tone={status.tone} node={parts.status}>{status.text}</Tag>}
          {toggle && <Switch checked={toggle.checked} onChange={toggle.onChange} label={toggle.label} node={parts.toggle} />}
        </div>
        {subtitle && <p data-node={parts.subtitle} className="m-0 text-body text-secondary">{subtitle}</p>}
      </div>
      {children}
    </div>
  );
}

import type { ElementType, ReactNode } from "react";

/** The ten text styles of the design (Figma "HankoMail/…", node 19:1966). */
type TextVariant = "title" | "subject" | "heading" | "body" | "ui" | "label" | "strong" | "small" | "caption" | "code";
type TextTone = "primary" | "secondary" | "muted" | "brand" | "ai" | "success" | "warning" | "danger" | "on-accent" | "inherit";

const variants: Record<TextVariant, string> = {
  title: "text-title",
  subject: "text-subject",
  heading: "text-heading",
  body: "text-body",
  ui: "text-ui",
  label: "text-label",
  strong: "text-strong",
  small: "text-small",
  caption: "text-caption",
  code: "text-code font-mono",
};

const tones: Record<TextTone, string> = {
  primary: "text-primary",
  secondary: "text-secondary",
  muted: "text-muted",
  brand: "text-brand-text",
  ai: "text-ai-ink",
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
  "on-accent": "text-on-accent",
  inherit: "",
};

interface TextProps {
  variant?: TextVariant;
  tone?: TextTone;
  /** The element to draw; a span unless the text is a heading or a paragraph. */
  as?: ElementType;
  /** One line, cut with an ellipsis. */
  truncate?: boolean;
  /** The Figma node this text draws, for the visual checks. */
  node?: string;
  id?: string;
  children: ReactNode;
}

/** Text in one of the design's styles. Features never set a font size; they pick a variant and a tone. */
export function Text({ variant = "ui", tone = "primary", as: As = "span", truncate, node, id, children }: TextProps) {
  const cls = [variants[variant], tones[tone], truncate ? "truncate" : "", "m-0"].filter(Boolean).join(" ");
  return (
    <As className={cls} data-node={node} id={id}>
      {children}
    </As>
  );
}

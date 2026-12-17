import type { ElementType, ReactNode } from "react";

/** The ten text styles of the design ("HankoMail/…"). */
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
  /** At most two lines, the second cut with an ellipsis. */
  twoLines?: boolean;
  /** In capitals, as a section label ("Exactly what leaves this computer", frame 12b). */
  caps?: boolean;
  id?: string;
  children: ReactNode;
}

/** Text in one of the design's styles. Features never set a font size; they pick a variant and a tone. */
export function Text({ variant = "ui", tone = "primary", as: As = "span", truncate, twoLines, caps, id, children }: TextProps) {
  const cls = [variants[variant], tones[tone], truncate ? "truncate" : "", twoLines ? "line-clamp-2" : "", caps ? "uppercase" : "", "m-0"].filter(Boolean).join(" ");
  return (
    <As className={cls} id={id}>
      {children}
    </As>
  );
}

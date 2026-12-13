import { createElement, Fragment, type ReactNode } from "react";
import { CitedParts } from "./CitedText";

// Text with paragraphs, lists and tables, from simple HTML. Only the elements named here are made,
// without any of their attributes; of every other one only the words are shown.

const BLOCK = "mx-0 mb-0 mt-3 first:mt-0";
const HEADING = ["h4", `${BLOCK} text-heading text-primary`] as const;
const CELL = "border-b border-border py-1.5 pr-3 text-left align-top";
/** What is made of an element: which one, and its classes. */
const MADE: Record<string, readonly [string, string?]> = {
  p: ["p", BLOCK], br: ["br"], strong: ["strong", "text-strong"], b: ["strong", "text-strong"], em: ["em"],
  ul: ["ul", `${BLOCK} list-disc space-y-1 pl-5 marker:text-muted`], ol: ["ol", `${BLOCK} list-decimal space-y-1 pl-5 marker:text-muted`], li: ["li"],
  h1: HEADING, h2: HEADING, h3: HEADING, h4: HEADING,
  table: ["table", "w-full border-collapse text-ui"], thead: ["thead"], tbody: ["tbody"], tr: ["tr"],
  th: ["th", `${CELL} text-strong`], td: ["td", CELL],
};
const DIRECTED = ["p", "ul", "ol", "li", "h4", "table", "th", "td"];
const ROWS = ["TABLE", "THEAD", "TBODY", "TR"];
const DROPPED = ["SCRIPT", "STYLE"];

interface FormattedTextProps {
  html: string;
  variant?: "body" | "ui";
  /** Splits words at the numbers of their sources. */
  split: (text: string) => (string | number)[];
  onCite: (n: number) => void;
}

export function FormattedText({ html, variant = "body", split, onCite }: FormattedTextProps) {
  const made = (parent: Node): ReactNode[] => [...parent.childNodes].map((node, i) => {
    if (node.nodeType === Node.TEXT_NODE) {
      // Nothing but cells may stand in a row.
      if (ROWS.includes(parent.nodeName)) return null;
      return <CitedParts key={i} parts={split(node.textContent ?? "")} onCite={onCite} />;
    }
    if (DROPPED.includes(node.nodeName)) return null;
    const [tag, className] = MADE[node.nodeName.toLowerCase()] ?? [];
    if (!tag) return <Fragment key={i}>{made(node)}</Fragment>;
    if (tag === "br") return <br key={i} />;
    const element = createElement(tag, { key: i, className, dir: DIRECTED.includes(tag) ? "auto" : undefined }, ...made(node));
    return tag === "table" ? <div key={i} className={`${BLOCK} overflow-x-auto`}>{element}</div> : element;
  });
  return <div className={`text-primary ${variant === "body" ? "text-body" : "text-ui"}`}>{made(new DOMParser().parseFromString(html, "text/html").body)}</div>;
}

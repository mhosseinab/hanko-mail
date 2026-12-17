import interFile from "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?url";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { fontStack } from "../../lib/font";
import { REMOTE } from "../../lib/privacy";
import { useApp } from "../../state";
import { Text } from "../../ui/Text";

// The text of a message. Plain text follows the theme, paragraphs 12 apart, at most
// 720 wide. Formatted mail sits in the locked-down frame of the old HtmlBody, unchanged in
// behaviour: sanitised by the engine, no scripts (sandbox), a policy that blocks every request
// except images the reader allowed, links opened outside through `openLink`, and the frame
// never keeps the keyboard. Only its colours now come from the tokens: a white sheet.

const token = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** `shortLinks` (an event's description): a long link is cut to one line; hovering shows its address.
 * `links={false}` (the Screener): links show their address but do not open.
 * `dir="rtl"` (a translation into Arabic, say): the text reads right to left. */
export function MailBody({ html, plain, images, shortLinks, links = true, dir }: { html: string | null; plain: string; images: boolean; shortLinks?: boolean; links?: boolean; dir?: "rtl" | "ltr" }) {
  if (!html) {
    return (
      <div dir={dir === "rtl" ? "rtl" : undefined} className="flex w-full select-text flex-col gap-3">
        {plain.split(/\n{2,}/).map((p, i) => (
          <p key={i} className="m-0 max-w-[720px] whitespace-pre-line">
            <Text variant="body">{p}</Text>
          </p>
        ))}
      </div>
    );
  }
  return <MailFrame html={html} images={images} shortLinks={shortLinks} links={links} rtl={dir === "rtl"} />;
}

function MailFrame({ html, images, shortLinks, links, rtl }: { html: string; images: boolean; shortLinks?: boolean; links: boolean; rtl: boolean }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const openLink = useApp((s) => s.openLink);
  const systemFont = useApp((s) => s.systemFont);
  const font = useApp((s) => s.settings.font);
  const textSize = useApp((s) => s.settings.text_size ?? "15");
  const theme = useApp((s) => s.settings.theme);
  const narrow = useApp((s) => s.narrow);
  const [height, setHeight] = useState(120);
  /** Bumped to draw the frame afresh after a link took it away. */
  const [shown, setShown] = useState(0);
  const watcher = useRef<ResizeObserver | null>(null);
  useEffect(() => () => watcher.current?.disconnect(), []);

  useEffect(() => {
    // The frame becomes the focused element just after the window loses the keyboard: hand it back.
    const handBack = () =>
      setTimeout(() => {
        if (document.activeElement === frame.current) frame.current?.closest<HTMLElement>("[tabindex]")?.focus({ preventScroll: true });
      });
    window.addEventListener("blur", handBack);
    return () => window.removeEventListener("blur", handBack);
  }, []);

  // The frame runs no scripts, and in WebKit that also silences click handlers added from outside.
  // So every link points at a blank page of the app, with the real address after the #.
  const framed = useMemo(() => {
    const parsed = new DOMParser().parseFromString(html, "text/html");
    // A hidden image keeps its box and says what it was: nothing is requested for it.
    if (!images) {
      for (const img of Array.from(parsed.querySelectorAll("img"))) {
        if (!REMOTE.test(img.getAttribute("src") ?? "")) continue;
        const box = parsed.createElement("div");
        box.className = "hidden-image";
        const w = img.getAttribute("width");
        const h = img.getAttribute("height");
        box.setAttribute("style", `${img.getAttribute("style") ?? ""};${w ? `width:${w}px;` : ""}${h ? `height:${h}px;min-height:0;` : ""}`);
        const label = parsed.createElement("span");
        label.className = "what";
        label.textContent = "Image hidden";
        box.append(label);
        const alt = img.getAttribute("alt");
        if (alt) box.append(Object.assign(parsed.createElement("span"), { className: "alt", textContent: `Alt text: ${alt}` }));
        img.replaceWith(box);
      }
    }
    const stop = new URL("link.html", window.location.href).href;
    for (const link of Array.from(parsed.querySelectorAll("a[href]"))) {
      const href = link.getAttribute("href") ?? "";
      link.removeAttribute("target");
      if (!links && !link.getAttribute("title")) link.setAttribute("title", href);
      if (!links || !/^(https?:|mailto:)/i.test(href)) {
        link.removeAttribute("href");
        continue;
      }
      link.setAttribute("data-href", href);
      if (!link.getAttribute("title")) link.setAttribute("title", href);
      link.setAttribute("href", `${stop}#${encodeURIComponent(href)}`);
    }
    return parsed.body.innerHTML;
  }, [html, images, links]);

  // Mail with its own layout (a table, fixed widths) sits on the pane from the left, as Outlook shows
  // it, and keeps its white sheet in both themes. Simple formatted text reads like plain text,
  // edge to edge in the app's own colours (the warnings frame, light and dark). Mail that sets any colour of its
  // own counts as authored, so its text never lands on a ground it was not written for.
  const authored = /<table|\swidth=["']?\d{3}|color\s*:|bgcolor|background/i.test(html ?? "");
  const doc = useMemo(() => {
    const img = images ? "data: cid: https:" : "data: cid:";
    const ink = authored
      ? { ground: "--color-sheet", text: "--color-sheet-ink", link: "--color-sheet-link", line: "--color-sheet-line" }
      : { ground: "--color-surface", text: "--color-primary", link: "--color-brand-text", line: "--color-border" };
    // A sheet that shows against the pane (the dark theme) keeps its text off its edges.
    const space = token(ink.ground) === token("--color-surface") ? 0 : 16;
    const fontUrl = new URL(interFile, window.location.href).href;
    const family = font === "system" ? fontStack("system", systemFont.family) : '"HankoMail Sans", system-ui, sans-serif';
    return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${img}; style-src 'unsafe-inline'; font-src ${new URL(fontUrl).origin}">
<style>
  @font-face { font-family: "HankoMail Sans"; src: url("${fontUrl}") format("woff2"); font-weight: 200 1000; }
  html, body { margin: 0; padding: 0; }
  body { font: 400 ${textSize}px/1.6 ${family}; color: ${token(ink.text)}; background: ${token(ink.ground)}; padding: ${space}px; overflow-wrap: break-word; }
  ${narrow ? "/* Narrow window: fixed widths give way to the pane first; what is still wider is scaled. */ table { width: 100% !important; max-width: 100% !important; table-layout: fixed; } td { display: block; width: auto !important; text-align: left !important; } td[style*='padding:'] { padding-left: 20px !important; padding-right: 20px !important; padding-bottom: 4px !important; } img { width: auto !important; max-width: 100% !important; height: auto !important; } .hidden-image { display: flex !important; width: 100% !important; max-width: 100% !important; height: auto !important; aspect-ratio: 3 / 1; }" : ""}
  p { margin: 0; }
  p + p { margin-top: 12px; }
  ${authored ? "" : "p { max-width: 720px; }"}
  /* The mail on its white sheet, as wide as its own layout (a 600 px newsletter stays 600) or the pane, centred in the pane as in Gmail. */
  .sheet { background: ${token(ink.ground)}; width: fit-content; max-width: 100%; margin: 0 auto; box-sizing: border-box; }
  img { max-width: 100%; height: auto; }
  .hidden-image { box-sizing: border-box; max-width: 100%; overflow: hidden; min-height: 48px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; background: ${token("--color-sheet-ground")}; color: ${token("--color-sheet-muted")}; font-size: 12px; line-height: 18px; text-align: center; }
  .hidden-image .what { font-size: 12px; }
  .hidden-image:has(.alt) .what { font-size: 14px; line-height: 20px; font-weight: 500; color: ${token("--color-sheet-secondary")}; }
  a { color: ${token(ink.link)}; }
  ${shortLinks ? "a { display: inline-block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; }" : ""}
  blockquote { margin: 0 0 0 8px; padding-left: 10px; border-left: 3px solid ${token(ink.line)}; }
  /* Text the mail's own style sheet hid, such as a preheader (the engine marks it). */
  .hanko-hidden { display: none !important; }
</style></head><body><div class="sheet"${rtl ? ' dir="rtl"' : ""}>${framed}</div></body></html>`;
      // theme: the tokens read above change with it.
  }, [framed, images, font, systemFont, textSize, authored, theme, narrow, shortLinks, rtl]);

  function onLoad() {
    try {
      const at = frame.current?.contentWindow?.location;
      if (at && at.pathname.endsWith("/link.html")) {
        const target = decodeURIComponent(at.hash.slice(1));
        if (/^(https?:|mailto:)/i.test(target)) openLink(target);
        setShown((n) => n + 1);
        return;
      }
    } catch {
      setShown((n) => n + 1); // the frame went somewhere we cannot read: bring the message back
      return;
    }
    const inner = frame.current?.contentDocument;
    if (!inner) return;
    // Mail laid out wider than the pane (a 600 px newsletter in a narrow window) is scaled to
    // fit; ctrl + wheel zooms it from there.
    let zoom = 1;
    const measure = () => {
      const root = inner.documentElement;
      root.style.zoom = "1";
      const room = frame.current?.clientWidth ?? 0;
      const wide = root.scrollWidth;
      const fit = room > 0 && wide > room ? room / wide : 1;
      root.style.zoom = String(fit * zoom);
      setHeight(Math.ceil(root.getBoundingClientRect().height || root.scrollHeight));
    };
    measure();
    inner.addEventListener(
      "wheel",
      (e) => {
        if (!e.ctrlKey) return;
        e.preventDefault();
        zoom = Math.min(3, Math.max(0.5, zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
        measure();
      },
      { passive: false },
    );
    watcher.current?.disconnect();
    watcher.current = new ResizeObserver(() => measure());
    if (frame.current) watcher.current.observe(frame.current);
    inner.querySelectorAll("img").forEach((i) => i.addEventListener("load", measure));
    inner.addEventListener("click", (e) => {
      const link = (e.target as Element | null)?.closest?.("a[href]");
      if (!link) return;
      e.preventDefault();
      const target = link.getAttribute("data-href") ?? link.getAttribute("href") ?? "";
      if (/^(https?:|mailto:)/i.test(target)) openLink(target);
    });
  }

  return (
    <Wrap authored={authored}>
      <iframe key={shown} ref={frame} title="Message" data-mail-frame="" sandbox="allow-same-origin" srcDoc={doc} onLoad={onLoad} className="block w-full" style={{ height, border: 0 }} />
    </Wrap>
  );
}

/** The mail sits straight on the reading pane, as in Outlook; authored mail keeps its white sheet with rounded corners. */
function Wrap({ authored, children }: { authored: boolean; children: ReactNode }) {
  return <div className={authored ? "w-full overflow-hidden rounded-lg" : "w-full"}>{children}</div>;
}

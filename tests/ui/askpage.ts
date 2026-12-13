// Opens Ask Hanko in a browser, with turns of a known shape or with the sample mail.
import type { Page } from "@playwright/test";
import { TURNS, type TurnName } from "./askturns";

export type Win = { hankomail: { backend: Record<string, unknown>; store: { getState: () => Record<string, (...a: unknown[]) => unknown>; setState: (s: object) => void } }; calls: [string, unknown[]][] };
export const ask = (page: Page) => page.getByRole("region", { name: "Ask Hanko" });

export async function open(page: Page, size = { width: 1440, height: 960 }) {
  await page.setViewportSize(size);
  await page.goto("/?screen=inbox&theme=light");
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store.getState().detail);
  await page.evaluate(() => {
    const w = window as unknown as Win;
    void w.hankomail.store.getState().setSetting("ai_preview", "off");
    void w.hankomail.store.getState().toggleAsk();
  });
}
/** The panel with these turns, and the named store actions noted down in place of run. */
export async function show(page: Page, names: TurnName[], spied: string[] = [], size?: { width: number; height: number }) {
  await open(page, size);
  await page.evaluate(([chat, spied]) => {
    const w = window as unknown as Win;
    w.calls = [];
    w.hankomail.store.setState({ chat, askScope: "all", ...Object.fromEntries(spied.map((n) => [n, (...a: unknown[]) => void w.calls.push([n, a])])) });
  }, [names.map((n, i) => ({ ...TURNS[n], id: i + 1 })), spied] as const);
}
export const calls = (page: Page) => page.evaluate(() => (window as unknown as Win).calls);

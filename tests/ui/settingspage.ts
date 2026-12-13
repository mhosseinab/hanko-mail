// Opens a page of the settings, and notes every setting that is changed.
import { expect, type Page } from "@playwright/test";

type Store = { getState: () => Record<string, unknown>; setState: (s: object | ((s: Record<string, unknown>) => object)) => void };
export type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: Store }; calls: [string, unknown[]][]; release: () => void };

export const settings = (page: Page) => page.getByRole("region", { name: "Settings", exact: true });
export const filesSwitch = (page: Page) => settings(page).getByRole("switch", { name: "Let the AI read attached files" });
export const dialog = (page: Page, name: string | RegExp) => page.getByRole("dialog", { name });
export const calls = (page: Page) => page.evaluate(() => (window as unknown as Win).calls);
export const state = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState()[k], key) as Promise<Record<string, unknown> | null>;

interface Opened {
  tab?: "settings-ai" | "settings-ai-privacy" | "settings-storage";
  files?: "idle" | "reading" | "paused";
  size?: { width: number; height: number };
  theme?: "light" | "dark";
}
export async function open(page: Page, { tab = "settings-ai", files, size = { width: 1440, height: 960 }, theme = "light" }: Opened = {}) {
  await page.setViewportSize(size);
  await page.goto(`/?screen=${tab}&theme=${theme}${files ? `&files=${files}` : ""}`);
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const { backend } = w.hankomail;
    w.calls = [];
    const real = backend.setSetting.bind(backend);
    backend.setSetting = (...a: unknown[]) => (w.calls.push(["setSetting", a]), real(...a));
  });
}
export const unchanged = async (page: Page) => expect(await calls(page)).toEqual([]);

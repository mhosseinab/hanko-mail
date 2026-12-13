// Opens the AI settings with search by meaning in a given state, and notes every call that could change, download or send something.
import { expect, type Page } from "@playwright/test";

type Store = { getState: () => Record<string, unknown>; setState: (s: object | ((s: Record<string, unknown>) => object)) => void };
export type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: Store }; calls: [string, unknown[]][]; release: () => void };
/** The methods that change, download or send something. */
const CHANGING = ["meaningChoose", "meaningOn", "meaningOff", "meaningReset", "meaningRemove", "meaningCancelDownload", "meaningFilesAgreed", "meaningTestServer", "setSetting"];

export const settings = (page: Page) => page.getByRole("region", { name: "Settings", exact: true });
export const section = (page: Page) => settings(page).getByRole("region", { name: "Search by meaning" });
export const toggle = (page: Page) => section(page).getByRole("switch", { name: "Search by meaning" });
export const filesSwitch = (page: Page) => settings(page).getByRole("switch", { name: "Let the AI read attached files" });
export const dialog = (page: Page, name: string | RegExp) => page.getByRole("dialog", { name });
export const calls = (page: Page) => page.evaluate(() => (window as unknown as Win).calls);
export const called = async (page: Page) => (await calls(page)).map(([name]) => name);
export const state = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState()[k], key) as Promise<Record<string, unknown> | null>;
export const filesSetting = async (page: Page) => (await state(page, "settings"))?.ai_files ?? "off";

interface Opened {
  tab?: "settings-ai" | "settings-ai-privacy" | "settings-storage";
  files?: "on" | "idle" | "reading" | "paused";
  size?: { width: number; height: number };
  theme?: "light" | "dark";
}
export async function open(page: Page, meaning: string, { tab = "settings-ai", files, size = { width: 1440, height: 960 }, theme = "light" }: Opened = {}) {
  await page.setViewportSize(size);
  await page.goto(`/?screen=${tab}&theme=${theme}&meaning=${meaning}${files && files !== "on" ? `&files=${files}` : ""}`);
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  if (tab !== "settings-storage") await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store.getState().meaning);
  await page.evaluate(async ([names, filesOn]) => {
    const w = window as unknown as Win;
    const { backend, store } = w.hankomail;
    if (filesOn) {
      await backend.setSetting("ai_files", "on");
      store.setState((s) => ({ settings: { ...(s.settings as object), ai_files: "on" } }));
    }
    w.calls = [];
    for (const name of names) {
      const real = backend[name].bind(backend);
      backend[name] = (...a: unknown[]) => (w.calls.push([name, a]), real(...a));
    }
  }, [CHANGING, files === "on"] as const);
}
/** Changes what the engine says of search by meaning, for a state that has no scene. */
export const patch = (page: Page, meaning: object) => page.evaluate((m) => (window as unknown as Win).hankomail.store.setState((s) => ({ meaning: { ...(s.meaning as object), ...m } })), meaning);
/** Chooses "A server you choose" and fills in its form. */
export async function server(page: Page, address: string, model = "small-embedding", key = "made-up-key") {
  await section(page).getByRole("radio", { name: "A server you choose" }).check();
  await section(page).getByRole("textbox", { name: "Address" }).fill(address);
  await section(page).getByRole("textbox", { name: "Name of the model" }).fill(model);
  if (key) await section(page).getByLabel("Key", { exact: true }).fill(key);
}
export const unchanged = async (page: Page) => expect(await calls(page)).toEqual([]);

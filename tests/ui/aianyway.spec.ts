// A warning on a message does not switch the AI off for good: the user can let it go for that message.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const card = (page: Page, name: string) => pane(page).getByRole("region", { name });
const anyway = (page: Page) => pane(page).getByRole("button", { name: "Use AI anyway" });
const set = (page: Page, key: string, value: string) => page.evaluate(([k, v]) => (window as unknown as Win).hankomail.store.getState().setSetting(k, v), [key, value]);

/** Lena's message as a forged copy, which carries a warning. */
async function forged(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=warnings&theme=light");
  await expect(pane(page).getByText("This message may not be from who it says")).toBeVisible();
  await set(page, "ai_preview", "off");
}

test("use AI anyway: a summary of a message with a warning asks first, then runs", async ({ page }) => {
  await forged(page);
  await pane(page).getByRole("button", { name: "Summarize this conversation" }).click();
  const warning = card(page, "This message carries a warning");
  await expect(warning).toContainText("Nothing was sent to the AI");
  await anyway(page).click();
  await expect(card(page, "Conversation summary")).toBeVisible();
  await expect(warning).toHaveCount(0);
});

test("use AI anyway: a reply to a message with a warning asks first, then is written", async ({ page }) => {
  // The warnings screen has no composer: the inbox, with a sender check that failed.
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await set(page, "ai_preview", "off");
  await page.evaluate(() => {
    const { backend } = (window as unknown as { hankomail: { backend: { getMessage: (id: number) => Promise<object> } } }).hankomail;
    const read = backend.getMessage;
    backend.getMessage = async (id) => ({ ...(await read(id)), auth: "id=outlook.office365.com;spf=fail;dkim=fail;dmarc=fail" });
  });
  await pane(page).getByRole("button", { name: "Reply", exact: true }).click();
  await page.evaluate(() => {
    const { store } = (window as unknown as { hankomail: { store: { setState: (s: object) => void; getState: () => { startRewrite: (i: string, p: string) => Promise<void> } } } }).hankomail;
    store.setState({ aiNote: "Yes, on Friday." });
    return store.getState().startRewrite("Polish", "Polish");
  });
  await expect(card(page, "This message carries a warning")).toContainText("Nothing was sent to the AI");
  await expect(pane(page).getByRole("button", { name: "Try again" })).toHaveCount(0);
  await anyway(page).click();
  await expect(card(page, "Suggested rewrite")).toBeVisible();
});

test("use AI anyway: the never-send list cannot be passed", async ({ page }) => {
  await forged(page);
  await set(page, "ai_never_send", JSON.stringify([{ kind: "domain", value: "northstar.example" }]));
  await pane(page).getByRole("button", { name: "Summarize this conversation" }).click();
  await expect(card(page, "No summary")).toContainText("never-send list");
  await expect(anyway(page)).toHaveCount(0);
});

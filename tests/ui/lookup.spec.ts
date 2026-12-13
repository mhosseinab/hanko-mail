// Replies that look facts up in the user's mail: off until switched on, and each request is shown before it goes.
import { test, expect, type Page } from "@playwright/test";
import { calls, open, settings, type Win } from "./settingspage";

const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const review = (page: Page) => page.getByRole("dialog", { name: "Review AI request" });
const suggested = (page: Page) => pane(page).getByRole("region", { name: "Suggested rewrite" });

/** An empty reply to Lena, with a note of what it should say, sent off. */
async function reply(page: Page, set: Record<string, string>) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate(async (set) => {
    const { store } = (window as unknown as Win).hankomail;
    for (const [k, v] of Object.entries(set)) await (store.getState().setSetting as (k: string, v: string) => Promise<void>)(k, v);
  }, set);
  await pane(page).getByRole("button", { name: "Reply", exact: true }).click();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState({ aiNote: "Yes, on Friday." }));
  await pane(page).getByRole("textbox", { name: "Describe your change…" }).press("Enter");
}

test("look up: the switch is off, says what is sent, and is stored", async ({ page }) => {
  await open(page);
  const look = settings(page).getByRole("switch", { name: "Look up facts for a reply" });
  await expect(look).not.toBeChecked();
  await expect(settings(page).getByText("A reply is written from your note and the open conversation only.")).toBeVisible();
  await look.click();
  await expect(look).toBeChecked();
  await expect(settings(page).getByText(/The AI can search all your mail while it writes a reply\. What it finds is sent to \S+, with personal details masked\./)).toBeVisible();
  await look.click();
  await expect(look).not.toBeChecked();
  expect(await calls(page)).toEqual([["setSetting", ["ai_look_up", "on"]], ["setSetting", ["ai_look_up", "off"]]]);
});

test("look up: what was found is shown before it goes, and the draft follows", async ({ page }) => {
  await reply(page, { ai_look_up: "on", ai_preview: "on" });
  await expect(review(page)).toContainText("The writer's note: Yes, on Friday.");
  await review(page).getByRole("button", { name: "Draft reply" }).click();
  await expect(pane(page).getByText("Looking through your mail…")).toBeVisible();
  await expect(review(page)).toContainText("What was found:");
  await expect(review(page)).toContainText("Your reply");
  await expect(review(page)).not.toContainText("question");
  await review(page).getByRole("button", { name: "Allow the rest of this reply" }).click();
  await expect(suggested(page)).toBeVisible();
});

test("look up: a declined request ends the reply, and the draft stays empty", async ({ page }) => {
  await reply(page, { ai_look_up: "on", ai_preview: "on" });
  await review(page).getByRole("button", { name: "Draft reply" }).click();
  await expect(review(page)).toContainText("What was found:");
  await review(page).getByRole("button", { name: "Cancel" }).click();
  await expect(pane(page).getByRole("button", { name: "Stop" })).toHaveCount(0);
  await page.waitForTimeout(900);
  await expect(suggested(page)).toHaveCount(0);
  await expect(pane(page).getByText("AI unavailable")).toHaveCount(0);
});

test("look up: opening other mail while a reply runs ends it", async ({ page }) => {
  await page.addInitScript(() => void ((window as unknown as { stopped: number }).stopped = 0));
  await reply(page, { ai_look_up: "on", ai_preview: "off" });
  await expect(pane(page).getByRole("button", { name: "Stop" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win & { stopped: number };
    const real = w.hankomail.backend.aiStop;
    w.hankomail.backend.aiStop = (...a) => (w.stopped++, real(...a));
    (w.hankomail.store.getState().closeMessage as () => void)();
  });
  await expect.poll(() => page.evaluate(() => (window as unknown as { stopped: number }).stopped)).toBe(1);
});

test("look up: switched off, a reply is one request", async ({ page }) => {
  await reply(page, { ai_preview: "on" });
  await review(page).getByRole("button", { name: "Draft reply" }).click();
  await expect(suggested(page)).toBeVisible();
  await expect(review(page)).toHaveCount(0);
});

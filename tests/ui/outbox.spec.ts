// R3-2: the Outbox — the reason a message failed, Edit, and a sent message leaving the list.
import { test, expect, type Page } from "@playwright/test";

type St = { draft: { html: string; to: string; subject: string } | null; sending: { outboxId?: number; html: string }[]; setSetting: (k: string, v: string) => Promise<void>; selectFolder: (id: number) => void };
type Win = { hankomail: { store: { getState: () => St } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const outbox = (page: Page) => page.getByRole("list", { name: "Outbox" });

async function openOutbox(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=outbox&theme=light");
  await expect(pane(page).getByText("This message wasn’t sent")).toBeVisible();
}

test("outbox: a failed message shows its reason", async ({ page }) => {
  await openOutbox(page);
  await expect(outbox(page).getByText("Couldn’t send. Work needs you to sign in again.")).toBeVisible();
  await expect(pane(page).getByText("Work needs you to sign in again. Your message is kept here until it can be sent.")).toBeVisible();
  await expect(pane(page).getByRole("button", { name: "Reconnect" })).toBeVisible();
  // Failed first, then what waits; a network failure waits rather than failing.
  await expect(outbox(page).getByText("Waits until you’re back online.")).toBeVisible();
});

test("outbox: Edit returns the text to the composer unchanged", async ({ page }) => {
  await openOutbox(page);
  const kept = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().sending.find((d) => d.outboxId === 901)!.html);
  await pane(page).getByRole("button", { name: "Edit", exact: true }).last().click();
  await expect(pane(page).getByRole("heading", { name: "Reply to Lena" })).toBeVisible();
  const draft = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft!);
  expect(draft.html).toBe(kept);
  expect(draft.subject).toBe("Re: Launch checklist — final review");
  await expect(pane(page).getByText("I’ll review the three open items")).toBeVisible();
  await expect(outbox(page).getByText("Re: Launch checklist — final review")).toHaveCount(0);
});

test("outbox: a waiting message leaves the list when it is sent", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setSetting("undo_seconds", "2"));
  await page.getByRole("button", { name: "New message" }).click();
  await pane(page).getByRole("textbox", { name: "To", exact: true }).fill("theo@northstar.example");
  await pane(page).getByRole("textbox", { name: "Subject" }).fill("Leaving soon");
  await page.keyboard.press("Control+Enter");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectFolder(-8));
  const row = outbox(page).getByRole("listitem").filter({ hasText: "Leaving soon" });
  await expect(row).toBeVisible();
  await expect(row.getByText(/^0:0\d$/)).toBeVisible();
  await expect(row).toHaveCount(0, { timeout: 6000 });
});

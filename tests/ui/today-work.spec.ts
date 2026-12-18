import { expect, test, type Page } from "@playwright/test";
import type { Win } from "./askpage";

const today = (p: Page) => p.getByRole("region", { name: "Today", exact: true });
const click = (p: Page, name: string | RegExp) => today(p).getByRole("button", { name, exact: typeof name === "string" }).first().click();

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=today&theme=light");
  await expect(today(page).getByText("Your plan for today")).toBeVisible();
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    store.setState({ settings: { ...store.getState().settings, ai_consent: "", ai_server: "", ai_model: "" } });
  });
});

test("local planning keeps a blocked task out of sessions and in its project", async ({ page }) => {
  await click(page, "Open checklist");
  await page.getByLabel("Project", { exact: true }).fill("Website");
  await page.getByLabel("Blocked by", { exact: true }).fill("Waiting on design");
  await click(page, "Save");
  await click(page, "Plan & views");
  await click(page, "Project · Website");
  await expect(today(page).getByText(/Waiting on design/)).toBeVisible();
  await expect(today(page).getByText("Confirm coffee with Marcus")).toHaveCount(0);
  await expect(today(page).getByRole("button", { name: "Start session" })).toHaveCount(0);
  await click(page, "Unblock");
  await click(page, "Start session");
  await expect(today(page).getByText("10-minute session")).toBeVisible();
});

test("local weekly review and capacity work without a provider", async ({ page }) => {
  await click(page, "Complete Review the launch checklist");
  await click(page, "Weekly review");
  await expect(today(page).getByText("Finished · Review the launch checklist")).toBeVisible();
  await expect(today(page).getByText("Summarize my week")).toHaveCount(0);
  await click(page, "Back to Today");
  await click(page, "Plan & views");
  await page.getByLabel("End work", { exact: true }).fill("11:00");
  await click(page, "Save hours");
  await expect(today(page).getByText(/over capacity/)).toBeVisible();
});

test("a meeting can keep selected mail and create a linked task", async ({ page }) => {
  await click(page, "Prepare");
  await click(page, "Link context");
  await page.getByRole("checkbox", { name: /Launch checklist — final review/ }).first().check();
  await click(page, "Save preparation");
  await click(page, "Prepare");
  await expect(today(page).getByRole("button", { name: /Linked mail · Launch checklist/ })).toBeVisible();
  await page.getByLabel("Meeting action").fill("Publish decisions");
  await click(page, "Create action");
  await expect(today(page).getByText("Publish decisions", { exact: true })).toBeVisible();
});

test("an explicit deadline is editable before confirmation and remains independent of planning", async ({ page }) => {
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const t = store.getState().today as unknown as { local: { subject: string; preview: string }[] };
    store.setState({ today: { ...t, local: t.local.map(m => m.subject === "Launch checklist — final review"
      ? { ...m, preview: "Please submit by Friday at 15:00." } : m) } });
  });
  await click(page, /Worth checking/);
  const card = today(page).getByRole("region", { name: "Launch checklist — final review" });
  await expect(card.getByText(/Please submit by Friday/)).toBeVisible();
  await expect(card.getByLabel("Proposed deadline")).toHaveValue("2026-12-11T15:00");
  await card.getByLabel("Proposed deadline").fill("2026-12-10T16:00");
  await card.getByRole("button", { name: "Add deadline" }).click();
  await click(page, "Back to Today");
  await expect(today(page).getByRole("button", { name: /16:00 · Launch checklist/ })).toBeVisible();
});

test("weekly AI is opt-in and does not include preparation or planning data", async ({ page }) => {
  await page.goto("/?screen=today&theme=light");
  await click(page, "Prepare");
  await page.getByLabel("Private preparation notes").fill("Private launch budget");
  await click(page, "Save preparation");
  await click(page, "Weekly review");
  await click(page, "Summarize my week");
  const dialog = page.getByRole("dialog", { name: "Review AI request" });
  const prompt = dialog.getByLabel("The text to send");
  await expect(prompt).toContainText("weekly mail review");
  await expect(prompt).not.toContainText("Private launch budget");
  await expect(prompt).not.toContainText("Roadmap review");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await click(page, "Back to Today");
  await click(page, /Worth checking/);
  await click(page, "Find commitments");
  await expect(prompt).toContainText("explicit promises");
});

test("separate tasks from the same message stay independent", async ({ page }) => {
  await click(page, "Possible review or approval request");
  await page.getByLabel("New task from message").fill("Verify links");
  await click(page, "Create separate task");
  await click(page, "Complete Verify links");
  await expect(today(page).getByRole("button", { name: "Complete Review the launch checklist" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Your move" }).getByText(/Launch checklist/).first()).toBeVisible();
});

test("checking a saved reference can be done without AI or live tracking", async ({ page }) => {
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const t = store.getState().today as unknown as { local: { subject: string; preview: string }[] };
    store.setState({ today: { ...t, local: t.local.map(m => m.subject === "Coffee next week?"
      ? { ...m, preview: "Booking reference AB1234. Your ticket is ready." } : m) } });
  });
  await click(page, /Worth checking/);
  await expect(today(page).getByText("Find commitments")).toHaveCount(0);
  await click(page, /^References/);
  const card = today(page).getByRole("region", { name: "Coffee next week?" });
  await expect(card.getByText("Copy reference · AB1234")).toBeVisible();
  await card.getByRole("button", { name: "Keep for this day" }).click();
  await expect(today(page).getByRole("button", { name: "Coffee next week?", exact: true })).toBeVisible();
});

test("switching mailboxes preserves tasks outside the current view", async ({ page }) => {
  await click(page, "Plan & views");
  await click(page, "alex@northstar.example");
  await expect(today(page).getByText("Review the launch checklist", { exact: true })).toBeVisible();
  await expect(today(page).getByText("Confirm coffee with Marcus")).toHaveCount(0);
  await click(page, "Complete Review the launch checklist");
  await click(page, "alex@northstar.example");
  await click(page, "All accounts");
  await expect(today(page).getByText("Confirm coffee with Marcus")).toBeVisible();
  await expect(today(page).getByText("1 of 3 done")).toBeVisible();
});

test("a manual wait shows its business-day reminder until resolved", async ({ page }) => {
  await click(page, "Manage actions");
  await click(page, /^Reply · Coffee next week/);
  await click(page, "3 business days");
  await click(page, "Coffee next week? · 2026-12-15");
  await click(page, "Resolve");
  await expect(today(page).getByText("Coffee next week? · 2026-12-15")).toHaveCount(0);
});

test("reading time can repeat on weekdays and be removed", async ({ page }) => {
  const reading = page.getByRole("region", { name: "The quiet pile" });
  await reading.getByRole("button", { name: "Review" }).click();
  await page.getByLabel("Reading hour").fill("15:45");
  await page.getByRole("button", { name: /Repeat/ }).click();
  await page.getByText("Weekdays", { exact: true }).click();
  await click(page, /Schedule reading/);
  await expect(reading.getByText(/today at 15:45/)).toBeVisible();
  await reading.getByRole("button", { name: "Review" }).click();
  await expect(today(page).getByText("Weekdays")).toBeVisible();
  await click(page, "Remove reading time");
  await expect(reading.getByText(/Reading time/)).toHaveCount(0);
});

test("an incoming reply flags a blocker without completing or unblocking the task", async ({ page }) => {
  await click(page, "Open checklist");
  await page.getByLabel("Blocked by", { exact: true }).fill("Waiting on Lena");
  await click(page, "Save");
  await page.evaluate(async () => {
    const { store } = (window as unknown as Win).hankomail;
    await store.getState().loadToday();
    const t = store.getState().today as unknown as { yourMove: { subject: string; accountId: number; id: number; date: number; fromAddress: string }[] };
    const m = t.yourMove.find(x => x.subject.startsWith("Launch checklist"))!;
    const key = JSON.stringify([m.accountId, m.id, m.date, m.fromAddress]);
    store.setState({ today: { ...t, incoming: { [key]: Date.now() / 1000 + 60 } } });
  });
  await expect(today(page).getByText(/New reply · review/)).toBeVisible();
  await expect(today(page).getByRole("button", { name: "Unblock" })).toBeVisible();
  await expect(today(page).getByText("0 of 3 done")).toBeVisible();
});

test("meeting documents open in the built-in PDF viewer", async ({ page }) => {
  await click(page, "Prepare");
  await click(page, "Link context");
  await page.getByLabel("Find recent mail by subject or sender").fill("Launch checklist");
  await click(page, "Documents");
  await click(page, "Link file · launch-checklist-v3.pdf");
  await click(page, "Save preparation");
  await click(page, "Prepare");
  await click(page, "launch-checklist-v3.pdf");
  await expect(page.getByRole("dialog", { name: "launch-checklist-v3.pdf" })).toBeVisible();
});

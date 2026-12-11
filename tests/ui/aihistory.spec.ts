// AI & privacy · History: every request of the last 30 days in one list by day, with filters.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>> }; asked: number[]; limit: number };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });

// 330 requests over 30 days: every 11th held back, kinds in turn.
async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai-privacy&theme=light");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const kinds = ["summary", "reply", "draft", "rewrite", "ask"];
    const now = Math.floor(Date.now() / 1000);
    const list = Array.from({ length: 330 }, (_, i) => ({
      id: 1000 - i, at: now - i * 7800, kind: kinds[i % 5], subject: i === 4 ? "Lisbon flight times" : `Request ${i}`,
      host: "api.example", result: i % 11 === 0 ? "held" : "sent", reason: i % 11 === 0 ? "sign-in code" : "", tookMs: 900, model: "m",
    }));
    w.asked = [];
    w.hankomail.backend.aiRequests = async (limit) => ((w.limit = limit as number), { sent: 300, held: 30, list });
    w.hankomail.backend.aiRequest = async (id) => (w.asked.push(id as number), null);
  });
  await settings(page).getByRole("tab", { name: "History" }).click();
  return settings(page).getByRole("list", { name: "Requests" });
}

test("history is a tab listing every request of 30 days, by day", async ({ page }) => {
  const list = await open(page);
  await expect(list.getByRole("listitem")).toHaveCount(330);
  expect(await page.evaluate(() => (window as unknown as Win).limit)).toBeGreaterThanOrEqual(500);
  await expect(list.getByRole("heading", { name: /^Today · \d+$/ })).toBeVisible();
  await expect(settings(page).getByRole("radio", { name: "All 330" })).toBeChecked();
  await expect(settings(page).getByRole("button", { name: "Request history" })).toHaveCount(0);
});

test("history filters by result, kind and subject", async ({ page }) => {
  const list = await open(page);
  await settings(page).getByRole("radio", { name: "Held back 30" }).click();
  await expect(list.getByRole("listitem")).toHaveCount(30);
  await expect(list.getByRole("listitem").first()).toContainText("Held back · sign-in code");
  await settings(page).getByRole("radio", { name: "All 330" }).click();
  await settings(page).getByRole("button", { name: "Kind" }).click();
  await page.getByRole("menuitem", { name: "Ask", exact: true }).click();
  await expect(list.getByRole("listitem")).toHaveCount(66);
  await settings(page).getByRole("searchbox", { name: "Search subjects" }).fill("lisbon");
  await expect(list.getByRole("listitem")).toHaveCount(1);
});

test("a sent request opens what was sent; a held one has nothing to open", async ({ page }) => {
  const list = await open(page);
  await list.getByRole("button", { name: /Request 1\b/ }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).asked)).toEqual([999]);
  await expect(list.getByRole("listitem").first().getByRole("button")).toHaveCount(0);
});

test("a held row shows why before the kind, so every kind lines up", async ({ page }) => {
  const list = await open(page);
  await expect(list.getByRole("listitem").first()).toHaveText(/Held back · sign-in code\s*Summary/);
});

test("the history tab has no line under the tabs", async ({ page }) => {
  await open(page);
  await expect(settings(page).getByRole("separator")).toHaveCount(0);
});

test("a sent request opens its details, and History goes back", async ({ page }) => {
  const list = await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.hankomail.backend.aiRequest = async () => ({
      request: { id: 999, at: Math.floor(Date.now() / 1000), kind: "summary", subject: "Request 1", host: "api.example", result: "sent", reason: "", tookMs: 1400, model: "gpt-5-mini" },
      text: "Write to [EMAIL_1] about the trip.",
    });
  });
  await list.getByRole("button", { name: /Request 1\b/ }).click();
  const details = settings(page).getByRole("region", { name: "Request details" });
  await expect(details.getByRole("heading", { name: "Request 1" })).toBeVisible();
  await expect(details).toContainText("api.example");
  await expect(details).toContainText("gpt-5-mini");
  await expect(details).toContainText("1.4 s");
  await expect(details.getByLabel("Exactly what was sent")).toHaveText("Write to [EMAIL_1] about the trip.");
  await expect(details.locator("mark", { hasText: "[EMAIL_1]" })).toBeVisible();
  await expect(details.getByRole("button", { name: "Copy" })).toBeVisible();
  await details.getByRole("button", { name: "History" }).click();
  await expect(settings(page).getByRole("list", { name: "Requests" })).toBeVisible();
});

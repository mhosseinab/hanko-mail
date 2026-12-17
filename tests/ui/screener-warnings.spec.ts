// The Screener keeps every warning of the reading pane, keeps links off, and is only for mail that waits there.
import { test, expect, type Page } from "@playwright/test";

type Backend = { getMessage: (id: number) => Promise<{ html: string | null }>; openLink: (url: string) => Promise<void> };
type Win = { hankomail: { backend: Backend }; asked: string[] };
const reading = (page: Page) => page.getByRole("region", { name: "Reading" });
const list = (page: Page) => page.getByRole("region", { name: "Messages" });

async function screener(page: Page, change?: "forged" | "link") {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate((change) => {
    const win = window as unknown as Win;
    const { backend } = win.hankomail;
    win.asked = [];
    backend.openLink = async (url) => void win.asked.push(url);
    const read = backend.getMessage;
    if (change === "forged") backend.getMessage = async (id) => ({ ...(await read(id)), auth: "id=outlook.office365.com;spf=fail;dkim=fail;dmarc=fail" });
    if (change === "link") backend.getMessage = async (id) => ({ ...(await read(id)), html: '<p>Hello, <a href="https://lumen-labs.example/meet">book a time</a>.</p>' });
  }, change);
  await list(page).getByRole("button", { name: "Review", exact: true }).click();
  await list(page).getByRole("button").filter({ hasText: "Kai Nakamura" }).first().click();
  await expect(reading(page).getByText("Kai Nakamura writes to you for the first time")).toBeVisible();
}

test("screener: a first-time sender whose checks failed shows the forged-sender warning", async ({ page }) => {
  await screener(page, "forged");
  await expect(reading(page).getByText("This message may not be from who it says")).toBeVisible();
  await reading(page).getByRole("button", { name: "Why?" }).click();
  await expect(reading(page).getByText(/could not confirm who sent this/)).toBeVisible();
  await expect(reading(page).getByText(/sender checks passed/)).toHaveCount(0);
});

test("screener: sender checks passed is said only when the server confirmed the sender", async ({ page }) => {
  // The sample's first-time sender was checked by a server the account does not trust.
  await screener(page);
  await expect(reading(page).getByText(/sender checks passed/)).toHaveCount(0);
});

test("screener: a link in a waiting message does not open", async ({ page }) => {
  await screener(page, "link");
  await page.frameLocator("iframe[title=Message]").getByText("book a time").click();
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => (window as unknown as Win).asked)).toEqual([]);
});

test("screener: a search result opened from the Screener reads as usual", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await list(page).getByRole("button", { name: "Review", exact: true }).click();
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill("Launch checklist");
  await field.press("Enter");
  const results = page.getByRole("region", { name: "Search" });
  await results.getByRole("listitem").filter({ hasText: "Launch checklist" }).first().click();
  await expect(results.getByRole("button", { name: "Reply", exact: true })).toBeVisible();
  await expect(results.getByText(/writes to you for the first time/)).toHaveCount(0);
});

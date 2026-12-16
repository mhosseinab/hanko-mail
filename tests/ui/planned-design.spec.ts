// Follow-up reminders and deadlines as the design draws them (frames 5a, 5b, 6a).
import { test, expect } from "@playwright/test";

test("Send later offers morning times and a titled reminder section; the chip floats above Send", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Send later" }).first().click();
  const menu = page.getByRole("menu", { name: "Send later" });
  await expect(menu.getByRole("menuitem", { name: /Tomorrow morning/ })).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: /Monday morning/ })).toBeVisible();
  await expect(menu.getByRole("group", { name: "Remind me if no reply" }).getByRole("menuitem", { name: "Pick a date…" })).toBeVisible();
  await menu.getByRole("menuitem", { name: /In 3 days/ }).click();
  await expect(page.getByText(/^Remind me (Sun|Mon|Tue|Wed|Thu|Fri|Sat) 08:00 if no reply$/)).toBeVisible();
  await expect(page.getByText(/Enter to send/)).toHaveCount(1);
  const hint = await page.getByText(/Enter to send/).boundingBox();
  expect(hint!.height).toBeLessThan(24);
});

test("a sent message past its reminder says who has not replied, under the subject", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Follow up/ }).click();
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: /Re:/ }).first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  await expect(reading.getByText(/^No reply yet from \S+ since \w{3} \d+ \w{3}\.$/)).toBeVisible();
});

test("sample deadlines: chips in the list, the Due view, and Due by opening beside the More menu", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&deadlines=1");
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText(/^Due (tomorrow|Fri)$/).first()).toBeVisible();
  await expect(list.getByText("Overdue").first()).toBeVisible();
  await expect(page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Due/ })).toContainText("3");
  await list.getByRole("button").filter({ hasText: "Launch checklist" }).first().click();
  await expect(page.getByRole("region", { name: "Reading" }).getByText(/^Due Friday at 15:00$/)).toBeVisible();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Change the deadline…" }).click();
  await expect(page.getByRole("menu", { name: "More actions" })).toBeVisible();
  const due = page.getByRole("menu", { name: "Due by" });
  await expect(due.getByRole("menuitem", { name: "Pick a date…" })).toBeVisible();
  await expect(due.getByRole("menuitem", { name: "Remove the deadline" })).toBeVisible();
});

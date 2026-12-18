import { expect, test, type Page } from "@playwright/test";

const folders = (page: Page) => page.getByRole("navigation", { name: "Folders" });
const list = (page: Page) => page.getByRole("list", { name: "Message list" });
const reading = (page: Page) => page.getByRole("region", { name: "Reading" });

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(list(page)).toContainText("Launch checklist");
  await page.context().setOffline(true);
});

test("Drafts reopens a locally saved message for editing offline", async ({ page }) => {
  await folders(page).getByRole("button", { name: "New message" }).click();
  const subject = reading(page).getByRole("textbox", { name: "Subject" });
  const body = reading(page).getByRole("textbox", { name: "Message text" });
  await reading(page).getByRole("textbox", { name: "To", exact: true }).fill("local@example.org");
  await subject.fill("Waiting for a connection");
  await body.fill("Written offline");
  await expect(reading(page).getByText("Saved", { exact: true })).toBeVisible();
  await reading(page).getByRole("button", { name: "Close" }).click();

  await folders(page).getByRole("button", { name: /^Drafts.*4/ }).click();
  const row = list(page).getByRole("button", { name: /Waiting for a connection/ });
  await expect(row).toBeVisible();
  await row.click();
  await expect(subject).toHaveValue("Waiting for a connection");
  await expect(body).toHaveText("Written offline");
  await expect(reading(page).getByRole("button", { name: "Remove local@example.org" })).toBeVisible();
  await body.fill("Still editing");
  await row.click();
  await expect(body).toHaveText("Still editing");
  await expect(reading(page).getByText("Saved", { exact: true })).toBeVisible();
  await reading(page).getByRole("button", { name: "Close" }).click();
  await row.click();
  await expect(body).toHaveText("Still editing");
});

test("an account's Drafts only offers its own local messages offline", async ({ page }) => {
  await folders(page).getByRole("button", { name: /^Work/ }).click();
  await folders(page).getByRole("group", { name: "Work" }).getByRole("button", { name: /^Drafts/ }).click();
  await expect(list(page)).toContainText("Notes for the design review");
  await expect(list(page)).not.toContainText("Coffee next week");
  await list(page).getByRole("button", { name: /Release timing/ }).click();
  const body = reading(page).getByRole("textbox", { name: "Message text" });
  await expect(body).toHaveText("Hi Theo,");
  await list(page).getByRole("button", { name: /Notes for the design review/ }).click();
  await expect(body).toHaveText("Points to raise:");
});

test("discarding a local draft leaves cached mail with the same numeric ID alone", async ({ page }) => {
  await page.evaluate(() => {
    type Win = { hankomail: { backend: { listMessages: (folder: number) => Promise<unknown[]> }; store: { getState: () => { items: object[] } } } };
    const { backend, store } = (window as unknown as Win).hankomail;
    const cached = { ...store.getState().items[0], id: 1, subject: "Cached server draft" };
    backend.listMessages = async () => [cached];
  });
  await folders(page).getByRole("button", { name: /^Drafts/ }).click();
  const local = list(page).getByRole("button", { name: /Release timing/ });
  await expect(list(page)).toContainText("Cached server draft");
  await local.click();
  await expect(reading(page).getByRole("textbox", { name: "Subject" })).toHaveValue("Release timing");
  await reading(page).getByRole("button", { name: "Discard draft" }).click();
  await expect(local).toHaveCount(0);
  await expect(list(page)).toContainText("Cached server draft");
  await expect(list(page)).toContainText("Coffee next week");
  await expect(folders(page).getByRole("button", { name: /^Drafts.*2/ })).toBeVisible();
});

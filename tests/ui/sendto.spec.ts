// Send to (plan item 12): a message's details go to a web address you added, after a preview.
import { test, expect } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } };

test("settings · mail: a place is added only with an https address", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await page.getByRole("button", { name: "Manage Send to places" }).click();
  const dialog = page.getByRole("dialog", { name: "Send to" });
  await dialog.getByLabel("Name").fill("Tasks");
  await dialog.getByLabel("Web address").fill("http://hooks.example/in");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect(dialog.getByText("Use an https:// address")).toBeVisible();
  await dialog.getByLabel("Web address").fill("https://hooks.example/in");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect(dialog.getByRole("listitem").filter({ hasText: "Tasks" })).toBeVisible();
});

test("a message is sent to a place only after its preview, text only when asked", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setSetting("send_to_places", JSON.stringify([{ name: "Tasks", url: "https://hooks.example/in" }])));
  await page.getByRole("region", { name: "Messages" }).getByRole("button").first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  await reading.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Send to Tasks…" }).click();
  const preview = page.getByRole("dialog", { name: "Send to Tasks" });
  await expect(preview.getByText('"subject"')).toBeVisible();
  await expect(preview.getByText('"text"')).toHaveCount(0);
  await preview.getByRole("switch", { name: "Include the message text" }).click();
  await expect(preview.getByText('"text"')).toBeVisible();
  await preview.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.getByText("Sent to Tasks.")).toBeVisible();
});

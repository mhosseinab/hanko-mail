// Send to as designed (frames 12a, 12b): a submenu of places with their hosts, and a preview
// that says where it posts and shows exactly what leaves.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } };
const places = [
  { name: "Notion · Inbox", url: "https://notion-hooks.example/in/4f2a9c" },
  { name: "Slack · #launch", url: "https://hooks.slack.example/services/T0" },
  { name: "n8n · Tasks", url: "https://n8n.home.example/webhook/tasks" },
];

async function openMore(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate((p) => (window as unknown as Win).hankomail.store.getState().setSetting("send_to_places", JSON.stringify(p)), places);
  await page.getByRole("region", { name: "Messages" }).getByRole("button").first().click();
  await page.getByRole("region", { name: "Reading" }).getByRole("button", { name: "More" }).click();
}

test("Send to opens a submenu of places with their hosts, and Add a place…", async ({ page }) => {
  await openMore(page);
  await page.getByRole("menuitem", { name: "Send to…", exact: true }).click();
  const sub = page.getByRole("menu", { name: "Send to" });
  await expect(sub.getByRole("menuitem", { name: /Notion · Inbox\s*notion-hooks\.example/ })).toBeVisible();
  await expect(sub.getByRole("menuitem", { name: /n8n · Tasks\s*n8n\.home\.example/ })).toBeVisible();
  await sub.getByRole("menuitem", { name: "Add a place…" }).click();
  await expect(page.getByRole("dialog", { name: "Send to" }).getByLabel("Web address")).toBeVisible();
});

test("the preview names the address it posts to and what leaves this computer", async ({ page }) => {
  await openMore(page);
  await page.getByRole("menuitem", { name: "Send to…", exact: true }).click();
  await page.getByRole("menu", { name: "Send to" }).getByRole("menuitem", { name: /Notion · Inbox/ }).click();
  const preview = page.getByRole("dialog", { name: "Send to Notion · Inbox" });
  await expect(preview.getByText("POST to https://notion-hooks.example/in/4f2a9c · certificate checked")).toBeVisible();
  await expect(preview.getByText("Exactly what leaves this computer")).toBeVisible();
  await expect(preview.getByText("Off sends subject, sender and date only.")).toBeVisible();
  await preview.getByRole("button", { name: "Close" }).click();
  await expect(preview).toHaveCount(0);
});

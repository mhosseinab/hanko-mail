// Send to sends only what the preview shows, to the place picked, and only once.
import { test, expect } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } };

test("Send waits for the preview, and the place picked is the one named", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const places = [{ name: "Notion", url: "https://notion-hooks.example/in" }, { name: "Slack", url: "https://hooks.slack.example/T0" }];
  await page.evaluate((p) => (window as unknown as Win).hankomail.store.getState().setSetting("send_to_places", JSON.stringify(p)), places);
  await page.getByRole("region", { name: "Messages" }).getByRole("button").first().click();
  await page.getByRole("region", { name: "Reading" }).getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Send to…", exact: true }).click();
  await page.getByRole("menu", { name: "Send to" }).getByRole("menuitem", { name: /Slack/ }).click();
  const preview = page.getByRole("dialog", { name: "Send to Slack" });
  await expect(preview.getByText("POST to https://hooks.slack.example/T0 · certificate checked")).toBeVisible();
  await page.evaluate(() => (window as unknown as { hankomail: { store: { setState: (s: object) => void } } }).hankomail.store.setState({ sendToPreview: "" }));
  await expect(preview.getByRole("button", { name: "Send", exact: true })).toBeDisabled();
  await preview.getByRole("switch", { name: "Include the message text" }).click();
  await expect(preview.getByText('"text"')).toBeVisible();
  await preview.getByRole("button", { name: "Send", exact: true }).dblclick();
  await expect(page.getByText("Sent to Slack.")).toHaveCount(1);
});

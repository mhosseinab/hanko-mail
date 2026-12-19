// When the engine cannot start (no system keyring, say), the window shows why instead of the app.
import { test, expect } from "@playwright/test";

test("startup error: the window says why HankoMail could not start, and can be closed", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 760 });
  const reason = "HankoMail could not use the system keyring, which holds the key of its mail database: no secret service provider or dbus session found";
  await page.goto(`/?startup-error=${encodeURIComponent(reason)}`);
  await expect(page.getByRole("heading", { name: "HankoMail could not start" })).toBeVisible();
  await expect(page.getByText(`${reason}. Start a keyring service`)).toBeVisible();
  await expect(page.getByRole("button", { name: "Quit" })).toBeVisible();
  // Not the app behind it: no message list.
  await expect(page.getByRole("list", { name: "Message list" })).toHaveCount(0);
});

test("temporary session: a start without a keyring opens the app and says nothing is kept", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 760 });
  await page.goto("/?temporary-session=1");
  const notice = page.getByRole("region", { name: "Temporary session" });
  await expect(notice).toContainText("Nothing is kept after you quit");
  await expect(notice).toContainText("GNOME Keyring or KWallet");
  // The catalog's screenshot check reads these words as an error message: the notice avoids them.
  expect(await notice.innerText()).not.toMatch(/error|failed|failure|could not|cannot|unable to|not found/i);
  // The app itself is there behind it.
  await expect(page.getByRole("list", { name: "Message list" })).toBeVisible();
  await notice.getByRole("button", { name: "Hide" }).click();
  await expect(notice).toHaveCount(0);
});

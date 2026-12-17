// Notify me about (plan item 1) and priority senders (item 2).
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string> } } } };
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k], key);
const settings = (page: Page) => page.getByRole("region", { name: "Settings", exact: true });

test("notify me about: the choice is saved, and starts from the Focused inbox switch", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  const select = settings(page).getByRole("button", { name: /Notify me about/ });
  await expect(select).toContainText("All new mail");
  await select.click();
  await page.getByRole("menuitem", { name: /Priority senders only/ }).click();
  await expect.poll(() => setting(page, "notify_for")).toBe("priority");
});

test("a priority sender is marked before the name, in the menu, filter, view and settings", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByRole("img", { name: "Priority sender" })).toHaveCount(0);
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Mark as priority sender" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toContain("@");
  await expect(list.getByRole("img", { name: "Priority sender" }).first()).toBeVisible();
  // The Priority view appears in Favorites once someone is on the list.
  const nav = page.getByRole("region", { name: "Folders" });
  await nav.getByRole("button", { name: /^Priority/ }).click();
  await expect(list.getByRole("img", { name: "Priority sender" }).first()).toBeVisible();
  // The filter narrows any list to them.
  await nav.getByRole("button", { name: /^All inboxes/ }).click();
  await page.getByRole("button", { name: "Filter" }).click();
  await expect(page.getByRole("menuitemradio", { name: "Priority" }).or(page.getByRole("menuitem", { name: "Priority" }))).toBeVisible();
  // Taking them off again.
  await page.keyboard.press("Escape");
  await list.getByRole("img", { name: "Priority sender" }).first().click();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Remove from priority senders" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe("[]");
});

test("settings · mail: priority senders are managed like blocked senders", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await settings(page).getByRole("button", { name: "Manage priority senders" }).click();
  const dialog = page.getByRole("dialog", { name: "Priority senders" });
  await dialog.getByRole("textbox").fill("Lena@Work.example");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe('["lena@work.example"]');
});

test("settings · mail: each priority sender shows a name, its address and a Remove button", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } }).hankomail.store.getState().setSetting("priority_senders", '["theo.grant@northstar.example","@studio-north.example"]'));
  await settings(page).getByRole("button", { name: "Manage priority senders" }).click();
  const dialog = page.getByRole("dialog", { name: "Priority senders" });
  const entries = dialog.getByRole("listitem");
  await expect(entries).toHaveCount(2);
  await expect(entries.first()).toContainText("Theo Grant");
  await expect(entries.first()).toContainText("theo.grant@northstar.example");
  await expect(entries.nth(1)).toContainText("Studio North");
  await dialog.getByRole("button", { name: "Remove @studio-north.example" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe('["theo.grant@northstar.example"]');
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(dialog).toBeHidden();
});

test("notify me about: each choice has an icon and a line that explains it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  await expect(settings(page).getByText("“Focused mail only” needs the Focused inbox.", { exact: false })).toBeVisible();
  await settings(page).getByRole("button", { name: /Notify me about/ }).click();
  await expect(page.getByRole("menuitem", { name: /All new mail/ })).toContainText("Every message that arrives in an inbox");
  await expect(page.getByRole("menuitem", { name: /Focused mail only/ })).toContainText("People, not newsletters or notices");
  await expect(page.getByRole("menuitem", { name: /Priority senders only/ })).toContainText("Only the people on your priority list");
});

const setSetting = (page: Page, key: string, value: string) => page.evaluate(([k, v]) => (window as unknown as { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void> } } } }).hankomail.store.getState().setSetting(k, v), [key, value]);

test("settings · mail: a domain typed without @ is kept as a whole domain, in priority and blocked senders", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await setSetting(page, "blocked_senders", "[]");
  await settings(page).getByRole("button", { name: "Manage priority senders" }).click();
  const priority = page.getByRole("dialog", { name: "Priority senders" });
  await priority.getByRole("textbox").fill("Studio.Example");
  await priority.getByRole("button", { name: "Add" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe('["@studio.example"]');
  await expect(priority.getByRole("listitem").first()).toContainText("@studio.example");
  await priority.getByRole("button", { name: "Done" }).click();
  await settings(page).getByRole("button", { name: "Manage", exact: true }).last().click();
  const blocked = page.getByRole("dialog", { name: "Blocked senders" });
  await blocked.getByRole("textbox").fill("spam.example");
  await blocked.getByRole("button", { name: "Add" }).click();
  await expect.poll(() => setting(page, "blocked_senders")).toBe('["@spam.example"]');
});

test("settings · mail: something that is neither an address nor a domain is not added", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await setSetting(page, "priority_senders", "[]");
  await settings(page).getByRole("button", { name: "Manage priority senders" }).click();
  const dialog = page.getByRole("dialog", { name: "Priority senders" });
  await dialog.getByRole("textbox").fill("lena");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect(dialog.getByText("Type an address, such as name@example.com, or a domain, such as example.com.")).toBeVisible();
  await expect(dialog.getByRole("textbox")).toHaveValue("lena");
  expect(await setting(page, "priority_senders")).toBe("[]");
});

test("settings · mail: senders whose images always load take addresses only", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await setSetting(page, "image_senders", "[]");
  await settings(page).getByRole("button", { name: "Manage", exact: true }).first().click();
  const dialog = page.getByRole("dialog", { name: "Senders whose images always load" });
  await expect(dialog.getByRole("textbox")).toHaveAttribute("placeholder", "name@example.com");
  await dialog.getByRole("textbox").fill("example.com");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect(dialog.getByText("Type an address, such as name@example.com.")).toBeVisible();
  expect(await setting(page, "image_senders")).toBe("[]");
});

test("notify me about: priority senders only warns while the priority list is empty", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  await setSetting(page, "priority_senders", "[]");
  await setSetting(page, "notify_for", "priority");
  const hint = settings(page).getByText("Nobody is on your priority list yet, so no new mail is announced.", { exact: false });
  await expect(hint).toBeVisible();
  await setSetting(page, "priority_senders", '["lena@work.example"]');
  await expect(hint).toBeHidden();
  await setSetting(page, "priority_senders", "[]");
  await setSetting(page, "notify_for", "all");
  await expect(hint).toBeHidden();
});

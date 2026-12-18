import { test, expect, type Page } from "@playwright/test";

type Win = {
  hankomail: { backend: Record<string, (...args: unknown[]) => Promise<unknown>> };
  installed: string[];
  finish: () => void;
};

const update = (page: Page) => page.getByRole("button", { name: "Update and restart" });

test("the inbox notice shows release notes and Later leaves the update in About", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?screen=inbox&update");
  await expect(update(page)).toBeVisible();
  await page.getByRole("button", { name: "What’s new" }).click();
  await expect(page.getByText(/Faster search and a new look/)).toBeVisible();
  await page.getByRole("button", { name: "Later" }).click();
  await expect(update(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: "About HankoMail" }).click();
  await expect(update(page)).toBeVisible();
  await expect(page.getByRole("checkbox", { name: "Download updates automatically" })).not.toBeChecked();
});

test("one click waits for edits during download and a failed draft save prevents installation", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&update");
  await page.getByRole("button", { name: "New message" }).click();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const b = w.hankomail.backend;
    w.installed = [];
    b.downloadUpdate = async (_, progress) => {
      (progress as (n: number) => void)(52);
      await new Promise<void>((resolve) => { w.finish = resolve; });
    };
    const save = b.saveDraft;
    b.saveDraft = async () => { b.saveDraft = save; throw new Error("storage full"); };
    b.installUpdate = async () => {
      const drafts = await b.listDrafts() as { content: string }[];
      w.installed.push(drafts[0].content);
    };
  });
  const body = page.getByRole("textbox", { name: "Message text" });
  await body.fill("First words");
  await update(page).click();
  await expect(page.getByText(/52%/)).toBeVisible();
  await body.fill("Latest words");
  await page.evaluate(() => (window as unknown as Win).finish());
  await expect(page.getByText(/couldn’t save.*draft/i)).toBeVisible();
  await expect(body).toHaveText("Latest words");
  await expect(page.evaluate(() => (window as unknown as Win).installed)).resolves.toEqual([]);
  await update(page).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).installed)).toEqual([expect.stringContaining("Latest words")]);
});

test("system packages never offer the in-app installer, even in narrow windows", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await page.goto("/?screen=inbox&update=deb");
  await expect(page.getByText(/apt/i).filter({ hasText: /system updates/i }).first()).toBeVisible();
  await expect(update(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Later" })).toBeInViewport();
});

test("the final save commits the recipient still being typed and locks editing until it finishes", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&update");
  await page.getByRole("button", { name: "New message" }).click();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const b = w.hankomail.backend;
    w.installed = [];
    b.downloadUpdate = async () => new Promise<void>((resolve) => { w.finish = resolve; });
    b.saveDraft = async (_, __, content) => {
      w.installed.push(JSON.parse(content as string).to);
      await new Promise<void>((resolve) => { w.finish = resolve; });
      return 123;
    };
    b.installUpdate = async () => { w.installed.push("installed"); };
  });
  await update(page).click();
  await page.getByRole("textbox", { name: "To", exact: true }).fill("riley@example.org");
  await page.evaluate(() => (window as unknown as Win).finish());
  await expect(page.getByRole("dialog", { name: "Updating HankoMail" })).toBeVisible();
  await page.keyboard.press("Control+Enter");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Updating HankoMail" })).toBeVisible();
  await page.evaluate(() => (window as unknown as Win).finish());
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).installed)).toEqual(["riley@example.org", "installed"]);
});

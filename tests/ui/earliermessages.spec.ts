// The earlier messages of a conversation open in place when clicked, each with its own notices.
import { test, expect, type Page } from "@playwright/test";

type Detail = { id: number; fromName: string; [key: string]: unknown };
type Win = {
  hankomail: {
    backend: { getMessage: (id: number) => Promise<Detail>; setFlags: (id: number, flags: object) => Promise<void> };
  };
  flagged?: [number, object][];
};
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const line = (page: Page, name: string) => pane(page).getByRole("button", { name: new RegExp(name) }).and(pane(page).locator("[aria-expanded]"));

async function conversation(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
}

/** Theo's earlier message as another one: `patch` goes over what the engine says of it. */
const changeTheo = (page: Page, patch: object) =>
  page.evaluate((patch) => {
    const { backend } = (window as unknown as Win).hankomail;
    const read = backend.getMessage;
    backend.getMessage = async (id) => {
      const m = await read(id);
      return m.fromName === "Theo Grant" ? { ...m, ...patch } : m;
    };
  }, patch);

const showEarlier = (page: Page) => pane(page).getByRole("button", { name: /2 earlier messages/ }).click();

test("earlier messages: a click opens one in place, another click closes it", async ({ page }) => {
  await conversation(page);
  await showEarlier(page);
  const signed = pane(page).getByText("Theo", { exact: true });
  await expect(signed).toHaveCount(0);
  await line(page, "Theo Grant").click();
  await expect(signed).toBeVisible();
  await expect(line(page, "Theo Grant")).toHaveAttribute("aria-expanded", "true");
  // The newest message stays, and the other one stays closed.
  await expect(pane(page).getByText("The updated checklist is ready.")).toBeVisible();
  await expect(line(page, "Alex Morgan")).toHaveAttribute("aria-expanded", "false");
  await line(page, "Theo Grant").click();
  await expect(signed).toHaveCount(0);
});

test("earlier messages: the keyboard opens one too", async ({ page }) => {
  await conversation(page);
  await showEarlier(page);
  await line(page, "Alex Morgan").focus();
  await page.keyboard.press("Enter");
  await expect(pane(page).getByText("Alex", { exact: true })).toBeVisible();
});

test("earlier messages: one that is opened keeps its own warning and hidden images", async ({ page }) => {
  const asked: string[] = [];
  await page.route(/^https:\/\/images\.northstar\.example\//, (r) => (asked.push(r.request().url()), r.fulfill({ status: 204 })));
  await conversation(page);
  await changeTheo(page, { html: '<p>See <a href="https://other.example/x">https://northstar.example/x</a></p><img src="https://images.northstar.example/a.png" width="200" height="80">' });
  await showEarlier(page);
  await expect(pane(page).getByText("This message may not be from who it says")).toHaveCount(0);
  await line(page, "Theo Grant").click();
  await expect(pane(page).getByText("This message may not be from who it says")).toBeVisible();
  await expect(pane(page).getByText("Images from the internet are hidden")).toBeVisible();
  expect(asked).toEqual([]);
  await pane(page).getByRole("button", { name: "Show images" }).click();
  await expect.poll(() => asked.length).toBeGreaterThan(0);
});

test("earlier messages: an unread one is marked read when it is opened", async ({ page }) => {
  await conversation(page);
  await changeTheo(page, { unread: true });
  await page.evaluate(() => {
    const win = window as unknown as Win;
    win.flagged = [];
    const { backend } = win.hankomail;
    const set = backend.setFlags;
    backend.setFlags = (id, flags) => (win.flagged!.push([id, flags]), set(id, flags));
  });
  await showEarlier(page);
  await line(page, "Theo Grant").click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).flagged!.map(([, flags]) => flags))).toEqual([{ unread: false }]);
});

test("earlier messages: one that cannot be read says why", async ({ page }) => {
  await conversation(page);
  await page.evaluate(() => {
    (window as unknown as Win).hankomail.backend.getMessage = () => Promise.reject("The message is no longer on the server.");
  });
  await showEarlier(page);
  await line(page, "Theo Grant").click();
  await expect(pane(page).getByText("The message is no longer on the server.")).toBeVisible();
});

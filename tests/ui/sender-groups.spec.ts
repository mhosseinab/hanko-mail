// Sender groups' actions (frames 7c–7e): from a group's row, header, menu, pickers, a drag, Select
// all and a Shift-click range they act on all of the sender's mail; Undo gives all of it back; a
// message's own actions act on that message only.
import { test, expect, type Page } from "@playwright/test";

type Calls = Record<string, unknown[][]>;
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { selected: number[] } } }; calls: Calls };
const RECORDED = ["moveMessages", "deleteMessages", "setFlagsMany", "snooze", "undoMoves", "listSenderIds", "setCategories", "setDeadline"];
const calls = (page: Page, name: string) => page.evaluate((n) => (window as unknown as Win).calls[n] ?? [], name);
const list = (page: Page) => page.getByRole("list", { name: "Message list" });
/** The list row of a sender group, closed or open, by the sender's name. */
const group = (page: Page, name: string) => list(page).getByRole("listitem").filter({ has: page.getByRole("button", { name: new RegExp(`^(Show|Hide) \\d+ messages from ${name}$`) }) });
const chip = (page: Page, name: string) => list(page).getByRole("button", { name: new RegExp(`^(Show|Hide) \\d+ messages from ${name}$`) });

async function other(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light&other");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
  await expect(chip(page, "Papertrail")).toBeVisible();
  await page.evaluate((names) => {
    const w = window as unknown as Win;
    w.calls = {};
    for (const name of names) {
      const real = w.hankomail.backend[name].bind(w.hankomail.backend);
      w.hankomail.backend[name] = (...a: unknown[]) => ((w.calls[name] ??= []).push(a), real(...a));
    }
  }, RECORDED);
}
const ids = async (page: Page, name: string, at = 0) => ((await calls(page, name))[at]?.[0] ?? []) as number[];

test("sender groups: Mark all read from a closed group's row reads all its unread mail, and Undo makes it unread again", async ({ page }) => {
  await other(page);
  await group(page, "Papertrail").hover();
  await group(page, "Papertrail").getByRole("button", { name: "Mark all read" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect(page.getByText("1 message marked as read")).toBeVisible();
  expect(await calls(page, "setFlagsMany")).toEqual([[[expect.any(Number)], { unread: false }]]);
  expect((await calls(page, "listSenderIds"))[0]?.[3]).toBe("receipts@papertrail.example");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await calls(page, "setFlagsMany"))[1]?.[1]).toEqual({ unread: true });
});

test("sender groups: Archive all archives all 23, and Undo brings the group back", async ({ page }) => {
  await other(page);
  await group(page, "Papertrail").hover();
  await group(page, "Papertrail").getByRole("button", { name: "Archive all" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect(page.getByText("23 messages archived")).toBeVisible();
  expect(await ids(page, "moveMessages")).toHaveLength(23);
  await expect(chip(page, "Papertrail")).toHaveCount(0);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => ((await calls(page, "undoMoves"))[0]?.[0] as number[] | undefined)?.length).toBe(23);
  await expect(chip(page, "Papertrail")).toHaveAccessibleName("Show 23 messages from Papertrail");
});

test("sender groups: Delete all from an open group's header deletes all of the sender's mail", async ({ page }) => {
  await other(page);
  await chip(page, "Northstar Updates").click();
  await group(page, "Northstar Updates").hover();
  await group(page, "Northstar Updates").getByRole("button", { name: "Delete all" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete 6 messages" }).click();
  await expect.poll(async () => (await ids(page, "deleteMessages")).length).toBe(6);
  await expect(list(page).getByText("Your November digest")).toHaveCount(0);
});

test("sender groups: a message's own quick actions act on that message only", async ({ page }) => {
  await other(page);
  await chip(page, "Papertrail").click();
  const child = list(page).getByRole("listitem").filter({ hasText: "Re: Invoice PT-1182" });
  await child.hover();
  await child.getByRole("button", { name: "Archive", exact: true }).click();
  await expect.poll(async () => (await ids(page, "moveMessages")).length).toBe(1);
  await expect(chip(page, "Papertrail")).toHaveAccessibleName("Hide 22 messages from Papertrail");
  const next = list(page).getByRole("listitem").filter({ hasText: "Your November receipt" });
  await next.hover();
  await next.getByRole("button", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await ids(page, "deleteMessages")).length).toBe(1);
  const third = list(page).getByRole("listitem").filter({ hasText: "Your plan renews soon" });
  await third.hover();
  await third.getByRole("button", { name: "Snooze", exact: true }).click();
  await expect.poll(async () => (await calls(page, "snooze")).length).toBe(1);
});

test("sender groups: the row's menu archives all of the group, and Undo restores all", async ({ page }) => {
  await other(page);
  await group(page, "Papertrail").click({ button: "right" });
  await page.getByRole("menu", { name: "Message actions" }).getByRole("menuitem", { name: "Archive" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect.poll(async () => (await ids(page, "moveMessages")).length).toBe(23);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => ((await calls(page, "undoMoves"))[0]?.[0] as number[] | undefined)?.length).toBe(23);
});

test("sender groups: Snooze, Move to, Label and Set a deadline from the row's menu act on all of the group", async ({ page }) => {
  await other(page);
  const menu = (item: string) => group(page, "Papertrail").click({ button: "right" }).then(() => page.getByRole("menu", { name: "Message actions" }).getByRole("menuitem", { name: item }).click());
  await menu("Set a deadline…");
  await page.getByRole("menu", { name: "Due by" }).getByRole("menuitem").first().click();
  await expect.poll(async () => (await ids(page, "setDeadline")).length).toBe(23);
  await menu("Label…");
  await page.getByRole("dialog", { name: "Label as" }).getByRole("menuitemcheckbox", { name: "Projects" }).click();
  await expect.poll(async () => (await calls(page, "setCategories")).length).toBe(23);
  await page.keyboard.press("Escape");
  await menu("Snooze…");
  await page.getByRole("menu", { name: "Snooze until" }).getByRole("menuitem").first().click();
  await expect.poll(async () => (await calls(page, "snooze")).length).toBe(23);
  await expect(page.getByText(/^23 messages snoozed/)).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(chip(page, "Papertrail")).toHaveAccessibleName("Show 23 messages from Papertrail");
  await menu("Move to…");
  await page.getByRole("dialog", { name: "Move to" }).getByRole("menuitem", { name: "Archive" }).first().click();
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect.poll(async () => (await ids(page, "moveMessages")).length).toBe(23);
});

test("sender groups: dragging a group onto Archive moves all of its mail", async ({ page }) => {
  await other(page);
  await group(page, "Papertrail").hover();
  await expect.poll(async () => (await calls(page, "listSenderIds")).length).toBeGreaterThan(0);
  await group(page, "Papertrail").dragTo(page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Archive" }));
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect.poll(async () => (await ids(page, "moveMessages")).length).toBe(23);
});

test("sender groups: Select all and a Shift-click range take all of a group's mail", async ({ page }) => {
  await other(page);
  const selected = () => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selected.length);
  await list(page).getByText("Product notes for December").click();
  await list(page).getByText("Your monthly receipt").click({ modifiers: ["Shift"] });
  // Northstar's 6, Design Weekly's 1, Rust Lang's 2 and Papertrail's 23.
  await expect.poll(selected).toBe(32);
  await page.getByRole("checkbox", { name: "Select all" }).click();
  const all = await page.evaluate(() => (window as unknown as Win).hankomail.backend.listMessageIds(-1, false, null) as Promise<number[]>);
  await expect.poll(selected).toBe(all.length);
});

test("sender groups: Delete all asks first, naming how many, and Cancel keeps the mail", async ({ page }) => {
  await other(page);
  await chip(page, "Northstar Updates").click();
  await group(page, "Northstar Updates").hover();
  await group(page, "Northstar Updates").getByRole("button", { name: "Delete all" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading", { name: "Delete 6 messages from this sender?" })).toBeVisible();
  await expect(dialog).toContainText("Trash");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "deleteMessages")).toHaveLength(0);
  await expect(list(page).getByText("Your November digest")).toBeVisible();
});

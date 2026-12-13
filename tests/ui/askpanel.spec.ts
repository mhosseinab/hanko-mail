// Ask Hanko: what was searched, how much an answer rests on, and what the user can do with it.
import { test, expect } from "@playwright/test";
import { ask, calls, open, show, type Win } from "./askpage";
import { TURNS, type TurnName } from "./askturns";

test("panel: the scope is this conversation when one is open, and can be all allowed mail", async ({ page }) => {
  await open(page);
  const here = ask(page).getByRole("radio", { name: "This conversation, 3 messages" });
  await expect(here).toBeChecked();
  await expect(ask(page).getByText("Answers come from its 3 messages, each with its source.")).toBeVisible();
  await here.focus();
  await page.keyboard.press("ArrowRight");
  await expect(ask(page).getByRole("radio", { name: "All allowed mail" })).toBeChecked();
  await expect(ask(page).getByRole("textbox", { name: "Ask about your mail…" })).toBeVisible();
});

test("panel: with no message open only all allowed mail can be asked", async ({ page }) => {
  await open(page);
  await page.evaluate(() => void (window as unknown as Win).hankomail.store.getState().closeMessage());
  await expect(ask(page).getByRole("radio")).toHaveCount(0);
  await expect(ask(page).getByText("All allowed mail", { exact: true })).toBeVisible();
});

test("panel: a starter asks its question on click", async ({ page }) => {
  await show(page, [], ["askHanko"]);
  for (const q of ["What am I waiting for?", "What came in this week?", "Which invoices are due?"]) await ask(page).getByRole("button", { name: q }).click();
  expect((await calls(page)).map(([, a]) => a[0])).toEqual(["What am I waiting for?", "What came in this week?", "Which invoices are due?"]);
});

test("panel: the starters fit the conversation", async ({ page }) => {
  await open(page);
  for (const q of ["What do I need to do?", "Summarise the decisions", "What are the dates?"]) await expect(ask(page).getByRole("button", { name: q })).toBeVisible();
});

test("panel: the steps are named as they happen, with one Stop", async ({ page }) => {
  await show(page, ["planning"], ["stopHanko"]);
  const status = ask(page).getByRole("status");
  await expect(status).toContainText("Understanding the question");
  await page.evaluate((t) => (window as unknown as Win).hankomail.store.setState({ chat: [t] }), TURNS.searching);
  await expect(ask(page).getByText("Done: Understanding the question")).toBeVisible();
  await expect(status).toContainText("Searching your mail");
  await page.evaluate((t) => (window as unknown as Win).hankomail.store.setState({ chat: [t] }), TURNS.answering);
  await expect(status).toContainText("Reading the best matches");
  await ask(page).getByRole("button", { name: "Stop" }).click();
  expect((await calls(page))[0][0]).toBe("stopHanko");
});

test("panel: an answer shows its filters, its matches, how much was read and its checked sources", async ({ page }) => {
  await show(page, ["answer"], ["prepareReadAll", "draftFromAnswer", "openAsSearch"]);
  const p = ask(page);
  await expect(p.getByRole("heading", { name: "When does Lena need my sign-off?" })).toBeVisible();
  for (const chip of ["From Lena", "sign-off, review", "Since 1 Dec"]) await expect(p.getByRole("button", { name: `Change ${chip}` })).toBeVisible();
  await expect(p.getByText("84 messages match · 2 held back")).toBeVisible();
  await expect(p.getByText("Read 6 of the 82 messages that can be read", { exact: true })).toBeVisible();
  await expect(p.getByText("2 of the 84 that match are held back or have no text here", { exact: true })).toBeVisible();
  await expect(p.getByText("“send your sign-off by Friday at 15:00”")).toBeVisible();
  await expect(p.getByText("The quoted words are not in this message")).toBeVisible();
  await p.getByRole("button", { name: "Read all 82 messages" }).click();
  await p.getByRole("button", { name: "Draft reply from this" }).click();
  await p.getByRole("button", { name: "Open as search" }).click();
  expect((await calls(page)).map(([n, a]) => [n, a[0]])).toEqual([["prepareReadAll", 1], ["draftFromAnswer", 1], ["openAsSearch", 1]]);
});

test("panel: an answer about the conversation needs no filters and says all of it was read", async ({ page }) => {
  await show(page, ["conversation"]);
  await expect(ask(page).getByText("Read all 3 messages of this conversation")).toBeVisible();
  await expect(ask(page).getByRole("button", { name: /^(Change|Remove filter|Read all|Open as search)/ })).toHaveCount(0);
});

test("panel: a filter is taken away or changed in place", async ({ page }) => {
  await show(page, ["answer"], ["editPlan"]);
  const p = ask(page);
  await p.getByRole("button", { name: "Remove filter From Lena" }).click();
  await p.getByRole("button", { name: "Change sign-off, review" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Words" }).fill("approval,  sign off");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await p.getByRole("button", { name: "Change Since 1 Dec" }).click();
  await page.getByRole("dialog").getByLabel("Since").fill("2026-11-20");
  await page.getByRole("dialog").getByRole("button", { name: "Apply" }).click();
  expect((await calls(page)).map(([, a]) => a)).toEqual([[1, { from: "" }], [1, { words: ["approval", "sign off"] }], [1, { after: "2026-11-20" }]]);
});

test("panel: changed filters mark the answer, and Ask again answers with the new ones", async ({ page }) => {
  await show(page, ["filters"], ["reask"]);
  const p = ask(page);
  for (const chip of ["From Lena", "To Alex", "sign-off", "Since 1 Dec", "Until 5 Dec", "Unread", "Flagged", "Has attachment"]) await expect(p.getByRole("button", { name: `Remove filter ${chip}` })).toBeVisible();
  await expect(p.getByRole("heading", { name: "The filters changed" })).toBeVisible();
  await expect(p.getByText("The answer below is for the earlier filters.")).toBeVisible();
  await expect(p.getByRole("button", { name: /^Read all/ })).toHaveCount(0);
  await p.getByRole("button", { name: "Ask again" }).click();
  expect(await calls(page)).toEqual([["reask", [1]]]);
});

test("panel: filters changed before there was an answer say nothing of one", async ({ page }) => {
  await show(page, ["filtersUnanswered"]);
  await expect(ask(page).getByRole("button", { name: "Ask again" })).toBeVisible();
  await expect(ask(page).getByText("The answer below")).toHaveCount(0);
});

test("panel: a count is the number of messages that match", async ({ page }) => {
  await show(page, ["count"], ["openAsSearch"]);
  await expect(ask(page).getByText("1,204", { exact: true })).toBeVisible();
  await expect(ask(page).getByText("messages match", { exact: true })).toBeVisible();
  await ask(page).getByRole("button", { name: "Open as search" }).click();
  expect(await calls(page)).toEqual([["openAsSearch", [1]]]);
});

test("panel: a list shows the first messages, each opening its own", async ({ page }) => {
  await show(page, ["list"], ["selectMessage"]);
  await expect(ask(page).getByText("24 messages match")).toBeVisible();
  await ask(page).getByRole("button", { name: /Design review moved to 14:00/ }).click();
  expect(await calls(page)).toEqual([["selectMessage", [2]]]);
  await expect(ask(page).getByRole("button", { name: /Your itinerary is ready/ })).toHaveCount(0);
  await ask(page).getByRole("button", { name: "Show 2 more" }).click();
  await expect(ask(page).getByRole("button", { name: /Your itinerary is ready/ })).toBeVisible();
});

test("panel: the latest shows its one message", async ({ page }) => {
  await show(page, ["latest"]);
  await expect(ask(page).getByRole("button", { name: /Release notes are approved/ })).toBeVisible();
});

test("panel: amounts come as a table with a partial total that leaves unconfirmed rows out", async ({ page }) => {
  await show(page, ["amounts"], ["selectMessage"]);
  const t = ask(page).getByRole("table");
  await expect(t.getByRole("columnheader")).toHaveText(["What", "Due", "Amount"]);
  await expect(t.getByRole("row", { name: /Studio North, website/ })).toContainText("20 Dec€1,200.00");
  await expect(t.getByRole("row", { name: /Cloud hosting/ })).toContainText("Not confirmed, left out of the total");
  await expect(ask(page).getByText("Partial total")).toBeVisible();
  await expect(ask(page).getByText("€1,559.50")).toBeVisible();
  await expect(ask(page).getByText("From 6 of the 82 messages that can be read. 1 unconfirmed row is left out.")).toBeVisible();
  await t.getByRole("button", { name: "Source 2" }).click();
  expect(await calls(page)).toEqual([["selectMessage", [5]]]);
});

test("panel: once the filters changed, the new matches are not set against the earlier answer", async ({ page }) => {
  await show(page, ["filters"]);
  await expect(ask(page).getByText("Read 6 of the 82 messages that can be read", { exact: true })).toBeVisible();
  await expect(ask(page).getByText(/of the 84 that match/)).toHaveCount(0);
});

test("panel: amounts from every message are a whole total", async ({ page }) => {
  await show(page, ["amountsAll"]);
  await expect(ask(page).getByText("Total", { exact: true })).toBeVisible();
  await expect(ask(page).getByText("From all 82 messages that can be read.")).toBeVisible();
  await expect(ask(page).getByRole("button", { name: /^Read all/ })).toHaveCount(0);
});

test("panel: a row without a message has no link, and an unknown currency is not guessed", async ({ page }) => {
  await show(page, ["unknown"]);
  const t = ask(page).getByRole("table");
  await expect(t.getByRole("button")).toHaveCount(1);
  await expect(t.getByRole("row", { name: /Office chairs/ })).toContainText("No source, left out of the total");
  await expect(t.getByRole("row", { name: /^Partial total/ })).toHaveText("Partial total120.50");
});

test("panel: an answer without a source is shown with a warning", async ({ page }) => {
  await show(page, ["uncited"]);
  await expect(ask(page).getByRole("heading", { name: "No source for this answer" })).toBeVisible();
  await expect(ask(page).getByText("Lena needs your sign-off by Friday at 15:00.")).toBeVisible();
});

test("panel: nothing found says what was tried and what could not be searched", async ({ page }) => {
  await show(page, ["nothing"]);
  await expect(ask(page).getByRole("heading", { name: "No messages match" })).toBeVisible();
  await expect(ask(page).getByText(/also looked without the sender and the dates/)).toBeVisible();
  await expect(ask(page).getByText("3 messages have no text on this computer, so their words could not be searched.")).toBeVisible();
});

test("panel: a filter that was dropped is said with the answer", async ({ page }) => {
  await show(page, ["loosened"]);
  await expect(ask(page).getByText("Nothing matched every filter, so this is without the sender.")).toBeVisible();
  await expect(ask(page).getByText("1 message has no text on this computer, so its words could not be searched.")).toBeVisible();
});

test("panel: a message that is held back says why", async ({ page }) => {
  await show(page, ["held"], ["setDialog"]);
  await expect(ask(page).getByRole("heading", { name: "This message stays on this computer" })).toBeVisible();
  await expect(ask(page).getByText(/contoso.example is on your never-send list/)).toBeVisible();
  await ask(page).getByRole("button", { name: "Privacy settings" }).click();
  expect((await calls(page))[0][0]).toBe("setDialog");
});

test("panel: a failure keeps the answer that was there", async ({ page }) => {
  await show(page, ["failedKept"], ["prepareReadAll"]);
  await expect(ask(page).getByRole("heading", { name: "Couldn’t reach your model" })).toBeVisible();
  await expect(ask(page).getByText(/Theo has approved the release notes/)).toBeVisible();
  await ask(page).getByRole("button", { name: "Try again" }).click();
  expect((await calls(page))[0][0]).toBe("prepareReadAll");
});

test("panel: several questions follow each other, and can be cleared", async ({ page }) => {
  await show(page, ["count", "answer"]);
  await expect(ask(page).getByRole("heading", { name: /How many mails|When does Lena/ })).toHaveCount(2);
  await ask(page).getByRole("button", { name: "Clear the questions" }).click();
  await expect(ask(page).getByRole("button", { name: "What do I need to do?" })).toBeVisible();
});

test("panel: nothing runs over the side at any width", async ({ page }) => {
  const names = Object.keys(TURNS) as TurnName[];
  for (const size of [{ width: 1440, height: 960 }, { width: 390, height: 844 }]) {
    await show(page, names, [], size);
    const over = await ask(page).or(page.getByRole("region", { name: "Reading" })).first().evaluate((el) => [...el.querySelectorAll("*")].filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === "auto").length);
    expect(over).toBe(0);
  }
});

test("panel: there is nothing to copy until there is an answer, or messages that are one", async ({ page }) => {
  await show(page, ["failed"]);
  await expect(ask(page).getByRole("button", { name: "Open as search" })).toBeVisible();
  await expect(ask(page).getByRole("button", { name: "Copy the answer" })).toHaveCount(0);
  await show(page, ["list"]);
  await expect(ask(page).getByRole("button", { name: "Copy the answer" })).toBeVisible();
});

// Reading every matching message, from the question to the agreement to the answer, and where else an answer shows.
import { test, expect, type Page } from "@playwright/test";
import { ask, calls, open, show, type Win } from "./askpage";
import { TURNS } from "./askturns";

test("read all: the confirmation says what goes where, and Cancel keeps the answer", async ({ page }) => {
  await show(page, ["confirm"], ["cancelReadAll", "confirmReadAll"]);
  const c = ask(page).getByRole("region", { name: "Read 82 messages?" });
  await expect(c).toBeFocused();
  await expect(c).toContainText("82 messages go to api.example.com");
  await expect(c).toContainText("In 14 requests, one after another");
  await expect(c).toContainText("2 held back: they stay on this computer");
  await expect(c.getByText("Subject: Your monthly receipt")).toHaveCount(0);
  await c.getByRole("button", { name: "See the exact text" }).click();
  await expect(c.getByText("Subject: Your monthly receipt")).toBeVisible();
  await c.getByRole("button", { name: "Cancel" }).click();
  await c.getByRole("button", { name: "Read", exact: true }).click();
  expect(await calls(page)).toEqual([["cancelReadAll", [1]], ["confirmReadAll", [1]]]);
});

test("read all: a worded answer may take a few requests more, a table never does", async ({ page }) => {
  const more = "A few more if a lot is found, to put the answer together";
  await show(page, ["confirm"]);
  await expect(ask(page).getByText("In 14 requests, one after another")).toBeVisible();
  await expect(ask(page).getByText(more)).toHaveCount(0);
  await show(page, ["confirmAnswer"]);
  await expect(ask(page).getByText(more)).toBeVisible();
});

test("read all: progress with Stop, the first answer still there", async ({ page }) => {
  await show(page, ["reading"], ["stopHanko"]);
  await expect(ask(page).getByRole("progressbar", { name: "Reading 24 of 82" })).toHaveAttribute("aria-valuenow", "24");
  await expect(ask(page).getByRole("table")).toBeVisible();
  await ask(page).getByRole("button", { name: "Stop" }).click();
  expect(await calls(page)).toEqual([["stopHanko", []]]);
});

test("read all: stopped part way keeps the part that was read and can be tried again", async ({ page }) => {
  await show(page, ["stopped"], ["prepareReadAll"]);
  await expect(ask(page).getByRole("heading", { name: "Stopped after 24 of 82 messages" })).toBeVisible();
  await expect(ask(page).getByText("Partial total")).toBeVisible();
  await ask(page).getByRole("button", { name: "Try again" }).click();
  expect(await calls(page)).toEqual([["prepareReadAll", [1]]]);
});

test("read all: a failure part way gives its reason", async ({ page }) => {
  await show(page, ["broke"]);
  await expect(ask(page).getByText("The AI service could not be reached. What was read so far is below.")).toBeVisible();
});

test("search: the answer is warned about when it has no source, and shows its amounts as a table", async ({ page }) => {
  await open(page);
  const put = (t: object) => page.evaluate((t) => (window as unknown as Win).hankomail.store.setState({ messageId: null, query: "Which invoices are due?", answer: { ...t, question: "Which invoices are due?" } }), t);
  const results = page.getByRole("region", { name: "Search" });
  await put(TURNS.uncited);
  await expect(results.getByText("No source for this answer")).toBeVisible();
  await expect(results.getByText("Read 6 of the 82 messages that can be read.")).toBeVisible();
  await put(TURNS.amounts);
  await expect(results.getByRole("table")).toContainText("Not confirmed, left out of the total");
  await put(TURNS.answer);
  await expect(results.getByText("The quoted words are not in this message")).toBeVisible();
  await put(TURNS.count);
  await expect(results.getByText("1,204", { exact: true })).toBeVisible();
});

test("compose: a reply drafted from an answer offers the answer as the instruction, and sends nothing by itself", async ({ page }) => {
  await show(page, ["answer"], ["startRewrite"]);
  await ask(page).getByRole("button", { name: "Draft reply from this" }).click();
  const prompt = page.getByRole("textbox", { name: "Describe your change…" });
  await expect(prompt).toHaveValue(/sign-off/);
  await expect(prompt).not.toHaveValue(/\[\d\]/);
  expect(await calls(page)).toEqual([]);
});

const put = async (page: Page, question: string) => {
  const field = ask(page).getByRole("textbox", { name: "Ask about your mail…" });
  await field.fill(question);
  await field.press("Enter");
};

test("sample mail: amounts, then every message read after a yes, with the buttons in sight", async ({ page }) => {
  await open(page);
  await ask(page).getByText("All allowed mail").click();
  await put(page, "Which invoices are due?");
  await expect(ask(page).getByText("Partial total").first()).toBeVisible();
  await ask(page).getByRole("button", { name: /^Read all \d+ messages$/ }).click();
  const yes = ask(page).getByRole("region", { name: /^Read \d+ messages\?$/ }).getByRole("button", { name: "Read", exact: true });
  await expect(yes).toBeInViewport({ ratio: 1 });
  await yes.click();
  await expect(ask(page).getByRole("progressbar")).toBeVisible();
  await expect(ask(page).getByText(/^Read all \d+ messages that can be read$/)).toBeVisible();
  await expect(ask(page).getByText("Total", { exact: true }).first()).toBeVisible();
});

test("sample mail: messages that match but cannot be read are never counted as read", async ({ page }) => {
  await open(page);
  await ask(page).getByText("All allowed mail").click();
  await put(page, "Which invoices are due?");
  const p = ask(page);
  const rest = p.getByText("3 of the 18 that match are held back or have no text here", { exact: true });
  await expect(p.getByText(/^18 messages match/)).toBeVisible();
  await expect(p.getByText("Read 6 of the 15 messages that can be read", { exact: true })).toBeVisible();
  await expect(rest).toBeVisible();
  await p.getByRole("button", { name: "Read all 15 messages" }).click();
  await p.getByRole("button", { name: "Read", exact: true }).click();
  await expect(p.getByText("Read all 15 messages that can be read", { exact: true })).toBeVisible();
  await expect(rest).toBeVisible();
  await expect(p.getByText(/matching messages/)).toHaveCount(0);
});

test("sample mail: reading every message can be stopped part way", async ({ page }) => {
  await open(page);
  await ask(page).getByText("All allowed mail").click();
  await put(page, "Which invoices are due?");
  await ask(page).getByRole("button", { name: /^Read all \d+ messages$/ }).click();
  await ask(page).getByRole("button", { name: "Read", exact: true }).click();
  await expect(ask(page).getByRole("progressbar")).not.toHaveAttribute("aria-valuenow", "0");
  await ask(page).getByRole("button", { name: "Stop" }).click();
  await expect(ask(page).getByRole("heading", { name: /^Stopped after \d+ of \d+ messages$/ })).toBeVisible();
});

test("sample mail: a count needs no model, and taking a filter away searches again", async ({ page }) => {
  await open(page);
  await ask(page).getByText("All allowed mail").click();
  await put(page, "How many mails from Lena?");
  await expect(ask(page).getByText(/^messages? match(es)?$/)).toBeVisible();
  await ask(page).getByRole("button", { name: "Remove filter From Lena" }).click();
  await expect(ask(page).getByRole("button", { name: "Remove filter From Lena" })).toHaveCount(0);
});

// Ask Hanko: what is being looked up, what an answer rests on, and what the user can do with it.
import { test, expect, type Page } from "@playwright/test";
import { ask, calls, open, show, type Win } from "./askpage";
import { TURNS, type TurnName } from "./askturns";

test("panel: while message details are unavailable the conversation scope is visible and can be changed", async ({ page }) => {
  await open(page);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState({ detail: null, thread: [] }));
  await expect(ask(page).getByRole("radio", { name: "This conversation", exact: true })).toBeChecked();
  await ask(page).getByText("All allowed mail", { exact: true }).click();
  await expect(ask(page).getByRole("textbox", { name: "Ask about your mail…" })).toBeVisible();
});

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

test("panel: an answer without a source is shown with a warning", async ({ page }) => {
  await show(page, ["uncited"]);
  await expect(ask(page).getByRole("heading", { name: "No source for this answer" })).toBeVisible();
  await expect(ask(page).getByText("Lena needs your sign-off by Friday at 15:00.")).toBeVisible();
});

test("panel: nothing runs over the side at any width", async ({ page }) => {
  const names = Object.keys(TURNS) as TurnName[];
  for (const size of [{ width: 1440, height: 960 }, { width: 390, height: 844 }]) {
    await show(page, names, [], size);
    const over = await ask(page).or(page.getByRole("region", { name: "Reading" })).first().evaluate((el) => [...el.querySelectorAll("*")].filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === "auto").length);
    expect(over).toBe(0);
  }
});

test("panel: each step is named as it happens, with one Stop", async ({ page }) => {
  await show(page, ["planning"], ["stopHanko"]);
  const p = ask(page);
  const now = async (name: TurnName, text: string) => {
    await page.evaluate((t) => (window as unknown as Win).hankomail.store.setState({ chat: [t] }), TURNS[name]);
    await expect(p.getByRole("status")).toContainText(text);
  };
  await now("planning", "Understanding the question");
  await now("searching", "Searching your mail: Lena sign-off");
  await now("opening", "Opening Launch checklist — final review");
  await expect(p.getByText("Done: Searching your mail: Lena sign-off")).toBeVisible();
  await now("remote", "Searching on the mail server: Lena sign-off");
  await now("collecting", "Reading 24 of 1,204 messages");
  await now("answering", "Reading what was found");
  await p.getByRole("button", { name: "Stop" }).click();
  expect((await calls(page))[0][0]).toBe("stopHanko");
});

test("panel: when the model looks up how best to answer, the panel says so", async ({ page }) => {
  await show(page, ["skill"]);
  await expect(ask(page).getByRole("status")).toContainText("Looking up how best to answer");
});

test("panel: while it works, the model's thought and the answer it writes show, and each search says what it found", async ({ page }) => {
  await show(page, ["writing"]);
  const p = ask(page);
  await expect(p.getByRole("status")).toContainText("Writing the answer");
  await expect(p.getByText("Done: Searching your mail: Lena sign-off, found 2 rows")).toBeVisible();
  await expect(p.getByText("The checklist names the day and the hour.")).toBeVisible();
  await expect(p.getByText("Lena needs your sign-off by Friday")).toBeVisible();
});

test("panel: the sample's model thinks aloud while a question runs", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const s = (window as unknown as Win).hankomail.store.getState();
    void s.setSetting("ai_consent", "yes");
    void s.askHanko("What came in this week?");
  });
  await expect(ask(page).getByText("Looking for what the question asks in your mail.")).toBeVisible();
});

test("panel: an answer shows its sources, each opening its message, and can be replied from", async ({ page }) => {
  await show(page, ["answer"], ["draftFromAnswer", "selectMessage"]);
  const p = ask(page);
  await expect(p.getByRole("heading", { name: "When does Lena need my sign-off?" })).toBeVisible();
  await p.getByRole("list", { name: "Sources" }).getByRole("button", { name: /Release notes are approved/ }).click();
  await p.getByRole("button", { name: "Draft reply from this" }).click();
  expect((await calls(page)).map(([n, a]) => [n, a[0]])).toEqual([["selectMessage", 4], ["draftFromAnswer", 1]]);
});

test("panel: mail the rules keep back is counted with the answer", async ({ page }) => {
  await show(page, ["leftOut"]);
  await expect(ask(page).getByText("3 messages on your never-send list were left out.")).toBeVisible();
});

test("panel: without an answer it says so, and there is nothing to copy", async ({ page }) => {
  await show(page, ["nothing"]);
  await expect(ask(page).getByRole("heading", { name: "No answer in these messages" })).toBeVisible();
  await expect(ask(page).getByRole("button", { name: "Copy the answer" })).toHaveCount(0);
  await show(page, ["answer"]);
  await expect(ask(page).getByRole("button", { name: "Copy the answer" })).toBeVisible();
});

test("panel: an answer that was cut off says why, and stays", async ({ page }) => {
  await show(page, ["incomplete"]);
  await expect(ask(page).getByRole("heading", { name: "This answer may not be complete" })).toBeVisible();
  await expect(ask(page).getByText("It stopped after 12 requests.")).toBeVisible();
  await expect(ask(page).getByText(/Theo has approved the release notes/)).toBeVisible();
});

test("panel: a partial mailbox search can still go on after the request limit", async ({ page }) => {
  await show(page, ["cut"], ["keepGoing"]);
  const turn = { ...TURNS.cut, result: { ...TURNS.cut.result, incomplete: "Some folders could not be searched." } };
  await page.evaluate((t) => (window as unknown as Win).hankomail.store.setState({ chat: [t] }), turn);
  await expect(ask(page).getByText(/Some folders could not be searched/)).toBeVisible();
  await expect(ask(page).getByRole("button", { name: "Keep going" })).toBeVisible();
});

test("panel: an answer that ran out of requests can go on", async ({ page }) => {
  await show(page, ["cut"], ["keepGoing"]);
  await expect(ask(page).getByText("It stopped after 12 requests.")).toBeVisible();
  await expect(ask(page).getByText(/Theo has approved the release notes/)).toBeVisible();
  await ask(page).getByRole("button", { name: "Keep going" }).click();
  expect(await calls(page)).toEqual([["keepGoing", [1]]]);
});

test("panel: figures the model read nowhere are named", async ({ page }) => {
  await show(page, ["unproven"]);
  await expect(ask(page).getByRole("heading", { name: "Check the figures" })).toBeVisible();
  await expect(ask(page).getByText("4711, 12.50", { exact: false })).toBeVisible();
});

test("panel: an answer keeps its lists and tables, and its numbers open messages", async ({ page }) => {
  await show(page, ["formatted"], ["selectMessage"]);
  const p = ask(page);
  await expect(p.getByRole("cell", { name: "Friday 15:00" })).toBeVisible();
  await expect(p.getByRole("listitem").filter({ hasText: "Yours by Friday" })).toBeVisible();
  await p.getByRole("button", { name: "Source 2" }).click();
  expect((await calls(page)).map(([n, a]) => [n, a[0]])).toEqual([["selectMessage", 4]]);
});

test("panel: a failure keeps the answer that was there", async ({ page }) => {
  await show(page, ["failedKept"], ["reask"]);
  await expect(ask(page).getByRole("heading", { name: "Couldn’t reach your model" })).toBeVisible();
  await expect(ask(page).getByText(/Theo has approved the release notes/)).toBeVisible();
  await ask(page).getByRole("button", { name: "Try again" }).click();
  expect(await calls(page)).toEqual([["reask", [1]]]);
});

test("panel: several questions follow each other, and can be cleared", async ({ page }) => {
  await show(page, ["conversation", "answer"]);
  await expect(ask(page).getByRole("heading", { name: /What do I need|When does Lena/ })).toHaveCount(2);
  await ask(page).getByRole("button", { name: "Clear the questions" }).click();
  await expect(ask(page).getByRole("button", { name: "What do I need to do?" })).toBeVisible();
});

const REVIEW = "Review AI request";
const asked = async (page: Page) => {
  await open(page);
  await page.evaluate(() => void (window as unknown as Win).hankomail.store.getState().setSetting("ai_preview", "on"));
  await ask(page).getByRole("button", { name: "What do I need to do?" }).click();
  return page.getByRole("dialog", { name: REVIEW });
};

test("panel: every request of a question waits for Send, and shows what goes out", async ({ page }) => {
  const review = await asked(page);
  await expect(review.getByLabel("The text to send")).toContainText("The question: What do I need to do?");
  await expect(review.getByLabel("The text to send")).not.toContainText("What was found");
  await review.getByRole("button", { name: "Send", exact: true }).click();
  await expect(review.getByLabel("The text to send")).toContainText("What was found");
  await expect(review.getByLabel("The text to send")).not.toContainText("Lena Meyer");
  await review.getByRole("button", { name: "Send", exact: true }).click();
  await expect(ask(page).getByRole("heading", { name: "Your next steps" })).toBeVisible();
});

test("panel: the rest of a question can be allowed at once", async ({ page }) => {
  const review = await asked(page);
  await review.getByRole("button", { name: "Allow the rest of this question" }).click();
  await expect(ask(page).getByRole("heading", { name: "Your next steps" })).toBeVisible();
  await expect(review).toHaveCount(0);
});

test("panel: Cancel in the review ends the question", async ({ page }) => {
  const review = await asked(page);
  await review.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(review).toHaveCount(0);
  await expect(ask(page).getByRole("button", { name: "Stop" })).toHaveCount(0);
  await expect(ask(page).getByRole("heading", { name: "Your next steps" })).toHaveCount(0);
});

const maximise = (page: Page) => page.evaluate(() => void (window as unknown as Win).hankomail.store.getState().toggleAskMax());

test("panel: maximised, it takes the reading pane's place and leaves no empty space", async ({ page }) => {
  await show(page, ["answer"]);
  await maximise(page);
  const list = await page.getByRole("region", { name: "Messages" }).boundingBox();
  const panel = await ask(page).boundingBox();
  expect(Math.abs(list!.x + list!.width - panel!.x)).toBeLessThanOrEqual(1);
});

test("panel: maximised, a source opens its message where it can be read", async ({ page }) => {
  await show(page, ["answer"]);
  await maximise(page);
  await ask(page).getByRole("list", { name: "Sources" }).getByRole("button", { name: /Release notes are approved/ }).click();
  await expect(page.getByRole("region", { name: "Reading" }).getByRole("heading", { name: "Release notes are approved" })).toBeVisible();
});

test("panel: maximised, Draft reply from this shows the reply", async ({ page }) => {
  await show(page, ["answer"]);
  await maximise(page);
  await ask(page).getByRole("button", { name: "Draft reply from this" }).click();
  await expect(page.getByRole("region", { name: "Reading" }).getByRole("textbox").first()).toBeVisible();
});

test("panel: a source opens its message even when another folder is showing", async ({ page }) => {
  await show(page, ["answer"]);
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Sent/ }).click();
  await expect(page.getByRole("region", { name: "Messages" }).getByText("Release notes are approved")).toHaveCount(0);
  await ask(page).getByRole("list", { name: "Sources" }).getByRole("button", { name: /Release notes are approved/ }).click();
  await expect(page.getByRole("region", { name: "Reading" }).getByRole("heading", { name: "Release notes are approved" })).toBeVisible();
});

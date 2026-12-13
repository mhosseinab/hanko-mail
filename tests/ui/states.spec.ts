// R6-1: each of the twelve states appears in its real condition, with the design's title.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => Record<string, (...a: unknown[]) => unknown> & { accounts: { id: number; displayName: string }[]; detail: unknown } ; setState: (s: unknown) => void };
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: Store } };

async function open(page: Page, screen = "shell") {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect(page.getByRole("list", { name: "Message list" }).getByText("Your monthly receipt").first()).toBeVisible();
}
const heading = (page: Page, name: string | RegExp) => expect(page.getByRole("heading", { name })).toBeVisible();
const run = (page: Page, fn: string) => page.evaluate(`(() => { const w = window.hankomail; const s = w.store.getState(); const b = w.backend; ${fn} })()`);

test("states: Inbox is clear — a filtered list with nothing in it", async ({ page }) => {
  await open(page);
  await run(page, `b.listMessages = async () => []; b.listPinned = async () => []; s.setOnly("flagged");`);
  await heading(page, "You’re all caught up");
  await page.getByRole("button", { name: "Back to all mail" }).click();
  await expect(page.getByRole("heading", { name: "You’re all caught up" })).toBeVisible(); // still empty: the stub lists nothing
});

test("states: Nothing selected — no message open", async ({ page }) => {
  await open(page);
  await heading(page, "Select a conversation to read");
  await page.getByRole("button", { name: "Open newest" }).click();
  await expect(page.getByRole("heading", { name: "Select a conversation to read" })).toHaveCount(0);
});

test("states: No results — a search that finds nothing", async ({ page }) => {
  await open(page);
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill("zebra quartz");
  await field.press("Enter");
  await heading(page, "No mail matches “zebra quartz”");
});

test("states: All selected — every message of the page ticked", async ({ page }) => {
  await open(page);
  await run(page, `b.listMessageIds = async () => Array.from({ length: 1284 }, (_, i) => i + 1); w.store.setState({ selected: s.visibleMessages().map((m) => m.id) });`);
  await heading(page, /^All \d+ on this page are selected$/);
  await expect(page.getByRole("button", { name: "Select all 1,284" })).toBeVisible();
});

test("states: Action completed — a toast after archiving", async ({ page }) => {
  await open(page);
  await run(page, `const id = s.visibleMessages()[0].id; s.moveMessages([id], { role: "archive" });`);
  await expect(page.getByText(/^1 message archived$/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Undo" })).toBeVisible();
});

test("states: Message sent — a toast with Undo after Send", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "New message" }).click();
  await page.getByRole("textbox", { name: "To", exact: true }).fill("lena@northstar.example");
  await page.getByRole("textbox", { name: "Subject" }).fill("Quick one");
  await page.getByRole("textbox", { name: "Message text" }).click();
  await page.keyboard.type("Hello.");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByText(/^Sending/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Undo" })).toBeVisible();
});

test("states: Offline — the network is down", async ({ page }) => {
  await open(page);
  await page.context().setOffline(true);
  await heading(page, "You’re offline");
  await page.context().setOffline(false);
  await heading(page, "Select a conversation to read");
});

test("states: Account attention — the server refused the sign-in", async ({ page }) => {
  await open(page);
  await run(page, `s.setProgress({ accountId: s.accounts[0].id, phase: "error", done: 0, total: 0, message: "The server did not accept the sign-in: NO [AUTHENTICATIONFAILED]" });`);
  const name = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().accounts[0].name);
  await heading(page, `Reconnect your ${name} account`);
  await expect(page.getByRole("button", { name: "Reconnect" })).toBeVisible();
});

test("states: AI off — an AI surface without consent", async ({ page }) => {
  await open(page);
  await run(page, `s.setSetting("ai_consent", "no"); s.toggleAsk();`);
  await heading(page, "A little help, when you want it");
});

test("states: AI working — a question being answered", async ({ page }) => {
  await open(page);
  await run(page, `s.setSetting("ai_consent", "yes"); s.setSetting("ai_preview", "off"); b.aiAsk = () => new Promise(() => {}); s.toggleAsk(); s.askHanko("What is due?");`);
  await heading(page, "Reading your mail…");
  await page.getByRole("region", { name: "Ask Hanko" }).getByRole("button", { name: "Stop" }).click();
  await expect(page.getByRole("heading", { name: "Reading your mail…" })).toHaveCount(0);
});

test("states: AI unavailable — the model cannot be reached", async ({ page }) => {
  await open(page);
  await run(page, `s.setSetting("ai_consent", "yes"); s.setSetting("ai_preview", "off"); b.aiAsk = () => Promise.reject("The AI service could not be reached."); s.toggleAsk(); s.askHanko("What is due?");`);
  await heading(page, "Couldn’t reach your model");
});

test("states: No grounded answer — an answer with no sources", async ({ page }) => {
  await open(page);
  await run(page, `s.setSetting("ai_consent", "yes"); s.setSetting("ai_preview", "off"); b.aiAsk = async () => ({ text: "", sources: [], held: null, tookMs: 5, leftOut: 0, incomplete: null }); s.toggleAsk(); s.askHanko("What is due?");`);
  await heading(page, "No answer in these messages");
});

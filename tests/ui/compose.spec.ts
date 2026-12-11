// R3-1: the composer — chips, saving, Undo after Send, ctrl-enter.
import { test, expect, type Page } from "@playwright/test";

type Out = { to: string; subject: string; html: string };
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { draft: { id?: number; html: string; to: string } | null; drafts: { id: number; html: string }[]; compose: () => void; openDraft: (id: number) => void } } }; sent: Out[] };
const composer = (page: Page) => page.getByRole("region", { name: "Reading" });
const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState());

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(page.getByRole("list", { name: "Message list" }).getByText("Launch checklist — final review").first()).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.sent = [];
    const real = w.hankomail.backend.sendMessage.bind(w.hankomail.backend);
    w.hankomail.backend.sendMessage = (out: unknown) => (w.sent.push(out as Out), real(out));
  });
  await page.getByRole("button", { name: "New message" }).click();
  await expect(composer(page).getByRole("heading", { name: "New message" })).toBeVisible();
}

test("compose: three typed recipients become three chips", async ({ page }) => {
  await open(page);
  const to = composer(page).getByRole("textbox", { name: "To", exact: true });
  await to.fill("lena@northstar.example");
  await to.press(",");
  await to.pressSequentially("theo@northstar.example;");
  await to.pressSequentially("nina@northstar.example");
  await to.press("Enter");
  for (const a of ["lena@northstar.example", "theo@northstar.example", "nina@northstar.example"]) await expect(composer(page).getByRole("button", { name: `Remove ${a}` })).toBeVisible();
  // Backspace in the empty field takes the last off; something that is not an address is marked.
  await to.press("Backspace");
  await expect(composer(page).getByRole("button", { name: "Remove nina@northstar.example" })).toHaveCount(0);
  await to.pressSequentially("not an address");
  await to.press("Tab");
  await expect(composer(page).locator("[aria-invalid=true]")).toHaveCount(1);
});

test("compose: a draft reopened has the same HTML", async ({ page }) => {
  await open(page);
  await composer(page).getByRole("textbox", { name: "To", exact: true }).fill("lena@northstar.example");
  await composer(page).getByRole("textbox", { name: "Subject" }).fill("Notes");
  const text = composer(page).getByRole("textbox", { name: "Message text" });
  await text.click();
  await page.keyboard.type("First line");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Control+b");
  await page.keyboard.type("bold part");
  await expect(composer(page).getByText("Saved")).toBeVisible({ timeout: 4000 });
  const before = (await state(page)).draft!;
  await composer(page).getByRole("button", { name: "Close" }).click();
  await expect.poll(async () => (await state(page)).draft).toBeNull();
  await page.evaluate((id) => (window as unknown as Win).hankomail.store.getState().openDraft(id), before.id!);
  await expect(text).toBeVisible();
  const after = (await state(page)).draft!;
  expect(after.html).toBe(before.html);
  expect(await text.evaluate((el) => el.innerHTML)).toContain("<strong>bold part</strong>");
});

test("compose: ctrl-enter sends, and Undo reopens the draft", async ({ page }) => {
  await open(page);
  await composer(page).getByRole("textbox", { name: "To", exact: true }).fill("lena@northstar.example");
  await composer(page).getByRole("textbox", { name: "Subject" }).fill("Quick one");
  await composer(page).getByRole("textbox", { name: "Message text" }).click();
  await page.keyboard.type("See you at three.");
  await page.keyboard.press("Control+Enter");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).sent.length)).toBe(1);
  const out = await page.evaluate(() => (window as unknown as Win).sent[0]);
  expect(out.to).toBe("lena@northstar.example");
  expect(out.html).toContain("See you at three.");
  await expect.poll(async () => (await state(page)).draft).toBeNull();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(composer(page).getByRole("heading", { name: "New message" })).toBeVisible();
  await expect(composer(page).getByRole("textbox", { name: "Subject" })).toHaveValue("Quick one");
  await expect(composer(page).getByText("See you at three.")).toBeVisible();
});

test("compose: reply fills the envelope and quotes the original read-only", async ({ page }) => {
  await open(page);
  await composer(page).getByRole("button", { name: "Close" }).click();
  await page.getByRole("list", { name: "Message list" }).getByText("Launch checklist — final review").first().click();
  await page.getByRole("region", { name: "Reading" }).getByRole("button", { name: "Reply", exact: true }).click();
  await expect(composer(page).getByRole("heading", { name: "Reply to Lena" })).toBeVisible();
  await expect(composer(page).getByRole("button", { name: "Remove Lena Meyer" })).toBeVisible();
  await expect(composer(page).getByRole("textbox", { name: "Subject" })).toHaveValue("Re: Launch checklist — final review");
  const quote = composer(page).getByRole("region", { name: "Quoted original" });
  await expect(quote.getByText("Could you review the three open items")).toBeVisible();
  await quote.getByRole("button", { name: "Edit quoted text" }).click();
  await expect(composer(page).getByRole("textbox", { name: "Message text" }).getByText("Could you review the three open items")).toBeVisible();
});

test("compose: From shows the name recipients will see, not the account's name", async ({ page }) => {
  await open(page);
  const from = composer(page).getByText("From", { exact: true }).locator("xpath=../..");
  await expect(from).toContainText("Alex Morgan");
  await expect(from).not.toContainText("Personal");
  await expect(from).not.toContainText("Work");
});

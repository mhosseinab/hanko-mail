// R5-2: Settings · Signatures — a saved signature keeps its HTML; the default goes into new mail.
import { test, expect, type Page } from "@playwright/test";

type Sig = { id: number; name: string; html: string };
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { signatures: Sig[]; setDialog: (d: null) => void } } }; saved: Sig[]; sent: { html: string; accountId: number }[] };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-signatures&theme=light");
  await expect(settings(page).getByRole("heading", { name: "Your signatures" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.saved = [];
    w.sent = [];
    const b = w.hankomail.backend;
    const save = b.saveSignature.bind(b);
    b.saveSignature = (sig: unknown) => (w.saved.push(sig as Sig), save(sig));
    const send = b.sendMessage.bind(b);
    b.sendMessage = (out: unknown) => (w.sent.push(out as { html: string; accountId: number }), send(out));
  });
}

test("signatures: a saved signature keeps its HTML", async ({ page }) => {
  await open(page);
  const text = settings(page).getByRole("textbox", { name: "Signature text" });
  // The saved signature is in the editor before the caret goes to its end.
  await expect(text).toContainText("Product lead");
  // Start-up reloads the signatures; until one is chosen the editor shows the first. Wait for
  // start-up, then choose it. The editor gets the focus without a click: ProseMirror settles a
  // click's selection a moment later, which on a slow machine moved the caret back after Control+End.
  await expect.poll(() => page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { ready: boolean } } } }).hankomail.store.getState().ready)).toBe(true);
  await settings(page).getByRole("button", { name: /^Work/ }).first().click();
  await expect(text).toContainText("Product lead");
  await text.focus();
  await expect(text).toBeFocused();
  await expect
    .poll(async () => {
      await page.keyboard.press("Control+End");
      return page.evaluate(() => {
        const r = getSelection()!;
        const t = r.anchorNode?.textContent ?? "";
        return t.endsWith("Northstar") && r.anchorOffset === t.length;
      });
    })
    .toBe(true);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Control+b");
  await page.keyboard.type("Call me on Fridays");
  await settings(page).getByRole("button", { name: "Save signature" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).saved.length)).toBe(1);
  const saved = await page.evaluate(() => (window as unknown as Win).saved[0]);
  expect(saved.html).toContain("<strong>Call me on Fridays</strong>");
  // Away and back: the editor shows what was saved.
  await settings(page).getByRole("button", { name: /^Personal/ }).click();
  await settings(page).getByRole("button", { name: new RegExp(`^${saved.name}`) }).click();
  await expect(text).toContainText("Call me on Fridays");
  expect(await text.evaluate((el) => el.innerHTML)).toContain("<strong>Call me on Fridays</strong>");
  const stored = await page.evaluate((name) => (window as unknown as Win).hankomail.store.getState().signatures.find((s) => s.name === name)!.html, saved.name);
  expect(stored).toBe(saved.html);
});

test("signatures: the default for new mail goes into a new message from that account", async ({ page }) => {
  await open(page);
  await settings(page).getByRole("button", { name: "New mail from Personal" }).click();
  await page.getByRole("menuitem", { name: "New mail: Work", exact: true }).click();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setDialog(null));
  await page.getByRole("button", { name: "New message" }).click();
  const pane = page.getByRole("region", { name: "Reading" });
  await pane.getByRole("textbox", { name: "To", exact: true }).fill("lena@northstar.example");
  await pane.getByRole("textbox", { name: "Message text" }).click();
  await page.keyboard.type("Hello");
  await page.keyboard.press("Control+Enter");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).sent.length)).toBe(1);
  const out = await page.evaluate(() => (window as unknown as Win).sent[0]);
  expect(out.accountId).toBe(1);
  expect(out.html).toContain("Product lead · Northstar");
});

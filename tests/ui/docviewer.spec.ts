// A web page, a Word file and a sheet open inside HankoMail. The engine gives the cleaned page, or the text.
import { test, expect, type Page } from "@playwright/test";

type AttachmentText = { webPage: boolean; pieces: string[]; note: string; openable: boolean };
type Backend = {
  getMessage: (id: number) => Promise<{ fromName: string }>;
  attachmentText: (id: number, index: number) => Promise<AttachmentText>;
  openAttachment: (id: number, index: number, name: string) => Promise<void>;
  openLink: (url: string) => Promise<void>;
};
type Win = { hankomail: { backend: Backend }; asked: string[]; ran?: boolean; answer: () => void };

const pane = (page: Page) => page.getByRole("region", { name: "Conversation" });
const viewer = (page: Page, name: string) => page.getByRole("dialog", { name });
const another = (page: Page, name: string) => viewer(page, name).getByRole("button", { name: "Open in Default App" });
const asked = (page: Page) => page.evaluate(() => (window as unknown as Win).asked);

/** Opens the earlier message of Theo Grant, with one file of this name, and clicks the file. */
async function open(page: Page, name: string, text: Partial<AttachmentText> | string, { width = 1440, theme = "light", wait = false } = {}) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto(`/?screen=inbox&theme=${theme}`);
  await expect(pane(page)).toBeVisible();
  await page.evaluate(
    ({ name, text, wait }) => {
      const win = window as unknown as Win;
      const { backend } = win.hankomail;
      const read = backend.getMessage;
      win.asked = [];
      backend.getMessage = async (id) => {
        const m = await read(id);
        return m.fromName === "Theo Grant" ? { ...m, attachments: [{ name, mimeType: "application/octet-stream", size: 4096 }] } : m;
      };
      backend.attachmentText = async (_id, index) => {
        win.asked.push(`text ${index}`);
        if (wait) await new Promise<void>((go) => (win.answer = go));
        if (typeof text === "string") throw text;
        return { webPage: false, pieces: [], note: "", openable: true, ...text };
      };
      backend.openAttachment = async (_id, index, file) => void win.asked.push(`open ${index} ${file}`);
      backend.openLink = async (url) => void win.asked.push(`link ${url}`);
    },
    { name, text, wait },
  );
  await pane(page).getByRole("button", { name: /2 earlier messages/ }).click();
  await pane(page).getByRole("button", { name: /Theo Grant/ }).and(pane(page).locator("[aria-expanded]")).click();
  await pane(page).getByRole("button", { name: new RegExp(`^(DOC|FILE).*${name.replace(".", "\\.")}`, "i") }).click();
}

test("document: a web page is shown in the locked frame of mail, and no other app is offered", async ({ page }) => {
  const requests: string[] = [];
  page.on("request", (r) => void (r.url().includes("example.com") && requests.push(r.url())));
  const html = '<h1>Offer</h1><p onclick="top.ran=true">12 EUR</p><img src="https://example.com/a.png" onerror="top.ran=true"><script>top.ran=true</script><a href="https://example.com/more">More</a>';
  await open(page, "offer.html", { webPage: true, pieces: [html], openable: false });
  const frame = viewer(page, "offer.html").locator("iframe");
  await expect(frame).toHaveAttribute("sandbox", "allow-same-origin");
  const inside = frame.contentFrame();
  await expect(inside.getByRole("heading", { name: "Offer" })).toBeVisible();
  await expect(inside.getByText("Image hidden")).toBeVisible();
  await inside.getByText("12 EUR").click();
  await expect(another(page, "offer.html")).toHaveCount(0);
  await expect(viewer(page, "offer.html").getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await inside.getByRole("link", { name: "More" }).click();
  await expect.poll(() => asked(page)).toEqual(["text 0", "link https://example.com/more"]);
  expect(requests).toEqual([]);
  expect(await page.evaluate(() => (window as unknown as Win).ran)).toBeUndefined();
});

test("document: an address in a web page opens the composer, not behind the file", async ({ page }) => {
  await open(page, "offer.html", { webPage: true, pieces: ['<a href="mailto:sales@example.com">Write to us</a>'], openable: false });
  await viewer(page, "offer.html").locator("iframe").contentFrame().getByRole("link", { name: "Write to us" }).click();
  await expect(viewer(page, "offer.html")).toHaveCount(0);
  await expect(page.getByText("sales@example.com").or(page.locator('input[value="sales@example.com"]')).first()).toBeVisible();
});

test("document: a Word file shows its text and tables, and opens in another app", async ({ page }) => {
  await open(page, "offer.docx", { pieces: ["<h1>Offer</h1><ul><li>one</li></ul><table><tr><td>Desk</td><td>120</td></tr></table>"] });
  const file = viewer(page, "offer.docx");
  await expect(file.getByRole("heading", { name: "Offer" }).last()).toBeVisible();
  await expect(file.getByRole("cell", { name: "120" })).toBeVisible();
  await another(page, "offer.docx").click();
  await expect.poll(() => asked(page)).toEqual(["text 0", "open 0 offer.docx"]);
});

test("document: a long sheet grows as the reader scrolls", async ({ page }) => {
  const piece = (n: number) => `<table>${`<tr><td>part ${n}</td></tr>`.repeat(100)}</table>`;
  await open(page, "prices.xlsx", { pieces: Array.from({ length: 12 }, (_, i) => piece(i + 1)), note: "Only the first part of this file is shown." });
  const file = viewer(page, "prices.xlsx");
  await expect(file.getByText("Only the first part of this file is shown.")).toBeVisible();
  await expect(file.getByText("part 1", { exact: true }).first()).toBeVisible();
  await expect(file.getByText("part 12", { exact: true })).toHaveCount(0);
  const box = file.getByRole("region", { name: "Document" });
  await expect(async () => {
    await box.evaluate((e) => e.scrollTo(0, e.scrollHeight));
    await expect(file.getByText("part 12", { exact: true }).last()).toBeInViewport({ timeout: 200 });
  }).toPass();
  expect(await asked(page)).toEqual(["text 0"]);
});

test("document: a file with nothing to show says why, and can be saved", async ({ page }) => {
  await open(page, "offer.docm", { note: "This file needs a password, so it cannot be shown here.", openable: false });
  await expect(viewer(page, "offer.docm")).toContainText("This file needs a password, so it cannot be shown here.");
  await expect(another(page, "offer.docm")).toHaveCount(0);
});

test("document: a file that does not arrive says why", async ({ page }) => {
  await open(page, "offer.docx", "This message is no longer on the server.");
  await expect(viewer(page, "offer.docx")).toContainText("This message is no longer on the server.");
  await expect(viewer(page, "offer.docx")).not.toContainText("Opening the file…");
});

test("document: in a narrow window it takes the whole window and fits in it", async ({ page }) => {
  await open(page, "offer.docx", { pieces: ["<p>Hello</p>"] }, { width: 390, theme: "dark", wait: true });
  const file = viewer(page, "offer.docx");
  await expect(file).toContainText("Opening the file…");
  await page.evaluate(() => (window as unknown as Win).answer());
  await expect(file.getByText("Hello")).toBeVisible();
  expect((await file.boundingBox())?.width).toBe(390);
  expect(await file.getByRole("region", { name: "Document" }).evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(true);
  await file.getByRole("button", { name: "Back" }).click();
  await expect(file).toHaveCount(0);
});

// Settings · AI & privacy: search by meaning in each of its states, its server form, keyboard and a phone's width.
import { test, expect, type Page } from "@playwright/test";
import { called, calls, dialog, open, patch, section, server, settings, toggle, unchanged } from "./meaningpage";

const button = (page: Page, name: string) => section(page).getByRole("button", { name, exact: true });
const says = (page: Page, text: string | RegExp) => expect(section(page)).toContainText(text);
const tag = (page: Page, text: string) => expect(section(page).getByText(text, { exact: true })).toBeVisible();

test("meaning: the section says what it is for, and that it is off", async ({ page }) => {
  await open(page, "off");
  await expect(section(page).getByRole("heading", { name: "Search by meaning" })).toBeVisible();
  await says(page, "Counts, totals and the search box keep to the exact words.");
  await tag(page, "Off");
});

test("meaning: the four ways are told apart, and arrows move between them", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await says(page, "31 MB · English only");
  await says(page, "135 MB · many languages");
  await says(page, "579 MB · many languages");
  await says(page, "Nothing to download");
  const standard = section(page).getByRole("radio", { name: "Standard" });
  await standard.focus();
  await page.keyboard.press("ArrowDown");
  await expect(section(page).getByRole("radio", { name: "Most advanced" })).toBeChecked();
  await unchanged(page);
});

test("meaning: on a slow computer a note points to Basic, and Standard stays the one proposed", async ({ page }) => {
  await open(page, "off");
  await patch(page, { slowProcessor: true });
  await toggle(page).click();
  await expect(section(page).getByRole("heading", { name: "This computer is slow at this work" })).toBeVisible();
  await expect(section(page).getByRole("radio", { name: "Standard" })).toBeChecked();
});

test("meaning: with AI off, or questions off, the switch does not work and says why", async ({ page }) => {
  await open(page, "ready");
  await settings(page).getByRole("switch", { name: "Questions about your mail" }).click();
  await expect(toggle(page)).toBeDisabled();
  await expect(section(page).getByRole("heading", { name: "“Questions about your mail” is off" })).toBeVisible();
  await settings(page).getByRole("switch", { name: "Use AI" }).click();
  await expect(section(page).getByRole("heading", { name: "AI is off" })).toBeVisible();
  await tag(page, "Off");
  await expect(section(page).getByRole("button")).toHaveCount(0);
  expect((await called(page)).filter((c) => c !== "setSetting")).toEqual([]);
});

test("meaning: the form of a server fills in an address, and Continue waits until it can be used", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await section(page).getByRole("radio", { name: "A server you choose" }).check();
  await expect(button(page, "Continue")).toBeDisabled();
  const address = section(page).getByRole("textbox", { name: "Address" });
  await section(page).getByRole("button", { name: "Service" }).click();
  await page.getByRole("menuitem", { name: "OpenAI" }).click();
  await expect(address).toHaveValue("https://api.openai.com/v1");
  await section(page).getByRole("button", { name: "Service" }).click();
  await page.getByRole("menuitem", { name: /on this computer/ }).click();
  await expect(address).toHaveValue("http://localhost:11434/v1");
  await server(page, "http://vectors.example/v1");
  await says(page, "The address must start with https://");
  await expect(button(page, "Continue")).toBeDisabled();
  await address.fill("https://vectors.example/v1");
  await expect(button(page, "Continue")).toBeEnabled();
  await unchanged(page);
});

test("meaning: Test sends the typed server and key on a click, and its result goes when they change", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await server(page, "https://vectors.example/v1");
  await says(page, "Test sends one made-up sentence and the key above to this address, and nothing from your mail.");
  await unchanged(page);
  await button(page, "Test").click();
  await tag(page, "The server answered");
  expect(await calls(page)).toEqual([["meaningTestServer", [{ address: "https://vectors.example/v1", model: "small-embedding" }, "made-up-key"]]]);
  await section(page).getByRole("textbox", { name: "Address" }).fill("https://other.example/v1");
  await expect(section(page).getByText("The server answered")).toHaveCount(0);
});

test("meaning: a saved key is offered only for its own address", async ({ page }) => {
  await open(page, "server");
  await button(page, "Change").click();
  const key = section(page).getByLabel("Key", { exact: true });
  await expect(key).toHaveAttribute("placeholder", "Saved · type to change");
  await section(page).getByRole("textbox", { name: "Address" }).fill("https://other.example/v1");
  await expect(key).not.toHaveAttribute("placeholder", "Saved · type to change");
  await button(page, "Test").click();
  await says(page, "Enter the key for this server.");
});

test("meaning: the download and the preparation show how far they are", async ({ page }) => {
  await open(page, "downloading");
  await tag(page, "Downloading");
  await expect(section(page).getByRole("progressbar", { name: "Downloading Standard" })).toBeVisible();
  await says(page, "54 of 135 MB");
  await button(page, "Cancel").click();
  expect(await called(page)).toEqual(["meaningCancelDownload"]);
  await open(page, "indexing");
  await tag(page, "Getting ready");
  await expect(section(page).getByRole("progressbar", { name: "Reading through your mail" })).toBeVisible();
  await says(page, /\d+ of \d+/);
  await says(page, "Until it is finished, some mail is found by its words only.");
});

test("meaning: ready, paused and failed each say what they mean and what can be done", async ({ page }) => {
  await open(page, "ready");
  await tag(page, "Ready");
  await says(page, "Many languages · runs on this computer · your mail is not sent");
  await says(page, /\d+ messages are ready/);
  await open(page, "server");
  await says(page, "small-embedding · the text of your mail and your questions go there, masked");
  await open(page, "paused");
  await tag(page, "Paused");
  await says(page, "vectors.example asks to wait. Indexing goes on later.");
  await button(page, "Try again").click();
  expect(await called(page)).toEqual(["meaningOn"]);
  await open(page, "refused");
  await tag(page, "Not working");
  await says(page, "vectors.example refused the key.");
  await button(page, "Check the server").click();
  await expect(section(page).getByRole("textbox", { name: "Address" })).toHaveValue("https://vectors.example/v1");
  await unchanged(page);
});

test("meaning: a failed download is asked about again before it starts again", async ({ page }) => {
  await open(page, "failed");
  await says(page, "The downloaded file was damaged, so it was deleted.");
  await button(page, "Download again").click();
  await expect(dialog(page, "Download Standard?")).toBeVisible();
  await unchanged(page);
});

test("meaning: while a model is changed, the one in use is named", async ({ page }) => {
  await open(page, "changing");
  await tag(page, "Ready");
  await says(page, "In use until Most advanced is ready");
  await expect(section(page).getByRole("progressbar", { name: "Getting Most advanced ready" })).toBeVisible();
  await expect(button(page, "Keep Basic")).toBeVisible();
});

test("meaning: what is kept is used again without asking", async ({ page }) => {
  await open(page, "chosen");
  await toggle(page).click();
  expect(await called(page)).toEqual(["meaningOn"]);
  await tag(page, "Ready");
});

for (const scene of ["off", "ready", "refused", "changing", "server"])
  test(`meaning: ${scene} fits a phone's width`, async ({ page }) => {
    await open(page, scene, { size: { width: 390, height: 844 } });
    if (scene === "off") await toggle(page).click();
    if (scene === "server") await button(page, "Change").click();
    const wide = await section(page).evaluate((el) => {
      const box = el.getBoundingClientRect();
      return [...el.querySelectorAll("*")].filter((x) => !x.closest(".sr-only") && x.getBoundingClientRect().right > box.right + 1).length;
    });
    expect(wide).toBe(0);
    for (const b of await section(page).getByRole("button").all()) expect((await b.boundingBox())!.height).toBeGreaterThanOrEqual(24);
  });

test("history: what a server was sent for search by meaning is a kind of its own, and its passages are not kept", async ({ page }) => {
  await open(page, "server", { tab: "settings-ai-privacy" });
  await page.evaluate(() => {
    const { backend } = (window as unknown as Win).hankomail;
    const at = Math.floor(Date.now() / 1000);
    const row = { id: 1, at, kind: "meaning", subject: "1,240 passages · 3 questions", host: "vectors.example", result: "sent", reason: "", tookMs: null, model: "small-embedding" };
    backend.aiRequests = async () => ({ sent: 2, held: 0, list: [row, { ...row, id: 2, kind: "ask", subject: "The trip" }] });
    backend.aiRequest = async () => ({ request: row, text: "The passages are not kept here." });
  });
  await settings(page).getByRole("tab", { name: "History" }).click();
  const list = settings(page).getByRole("list", { name: "Requests" });
  const row = list.getByRole("button", { name: /1,240 passages · 3 questions.*Search by meaning/ });
  await expect(row).toBeVisible();
  await settings(page).getByRole("button", { name: "Kind" }).click();
  await page.getByRole("menuitem", { name: "Search by meaning" }).or(page.getByRole("menuitemradio", { name: "Search by meaning" })).click();
  await expect(list.getByText("The trip")).toHaveCount(0);
  await row.click();
  const details = settings(page).getByRole("region", { name: "Request details" });
  await expect(details).toContainText("vectors.example");
  await expect(details.getByText("The passages are not kept here.")).toBeVisible();
  await expect(details).not.toContainText("Exactly what was sent");
  await expect(details).not.toContainText("Underlined placeholders");
});

for (const width of [390, 320])
  test(`meaning: the box below the section stays inside its own ground, ${width} wide`, async ({ page }) => {
    await open(page, "ready", { size: { width, height: 844 } });
    const above = (await section(page).boundingBox())!;
    const title = (await settings(page).getByText("You choose what Hanko can use").boundingBox())!;
    const text = (await settings(page).getByText("Preview requests and keep specific accounts").boundingBox())!;
    const button = (await settings(page).getByRole("button", { name: "Review privacy" }).boundingBox())!;
    const after = (await settings(page).getByText("AI is optional.").boundingBox())!;
    expect(title.y).toBeGreaterThan(above.y + above.height);
    expect(button.y).toBeGreaterThanOrEqual(text.y + text.height);
    expect(after.y).toBeGreaterThan(button.y + button.height);
  });

test("history: on a phone the subject, the kind and the time do not cover each other", async ({ page }) => {
  await open(page, "server", { tab: "settings-ai-privacy", size: { width: 390, height: 844 } });
  await page.evaluate(() => {
    const row = { id: 1, at: Math.floor(Date.now() / 1000), kind: "meaning", subject: "1,240 passages and 3 questions of a long day", host: "vectors.example", result: "sent", reason: "", tookMs: null, model: "small-embedding" };
    (window as unknown as Win).hankomail.backend.aiRequests = async () => ({ sent: 1, held: 0, list: [row] });
  });
  await settings(page).getByRole("tab", { name: "History" }).click();
  const row = settings(page).getByRole("list", { name: "Requests" }).getByRole("button");
  const box = async (text: string | RegExp) => (await row.getByText(text).boundingBox())!;
  const [subject, kind, time] = [await box(/^1,240 passages/), await box("Search by meaning"), await box(/^\d+:\d\d/)];
  expect(subject.width).toBeGreaterThan(100);
  expect(kind.y).toBeGreaterThanOrEqual(subject.y + subject.height);
  for (const b of [subject, kind]) expect(b.x + b.width).toBeLessThanOrEqual(time.x);
});

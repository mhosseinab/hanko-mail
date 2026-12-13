// Search by meaning: nothing is downloaded, sent or deleted before the user agreed to what the dialog says.
import { test, expect, type Page } from "@playwright/test";
import { called, calls, dialog, open, patch, section, server, state, toggle, unchanged, type Win } from "./meaningpage";

const button = (page: Page, name: string) => section(page).getByRole("button", { name, exact: true });

test("meaning: switching on only opens the choice, and Cancel changes nothing", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await expect(section(page).getByRole("radio", { name: "Standard" })).toBeChecked();
  await expect(section(page).getByText("Nothing is downloaded or sent until you agree in the next step.")).toBeVisible();
  await section(page).getByRole("radio", { name: "Basic" }).check();
  await button(page, "Cancel").click();
  await expect(section(page).getByRole("radio")).toHaveCount(0);
  await expect(toggle(page)).not.toBeChecked();
  await unchanged(page);
});

test("meaning: a model is downloaded only after Download in the dialog", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await button(page, "Continue").click();
  const d = dialog(page, "Download Standard?");
  await expect(d).toContainText("135 MB, from huggingface.co.");
  await expect(d).toContainText("Your mail is not sent anywhere.");
  await unchanged(page);
  await d.getByRole("button", { name: "Cancel" }).click();
  await expect(d).toHaveCount(0);
  await unchanged(page);
  await button(page, "Continue").click();
  await page.keyboard.press("Escape");
  await expect(d).toHaveCount(0);
  await unchanged(page);
  await button(page, "Continue").click();
  await d.getByRole("button", { name: "Download", exact: true }).click();
  await expect(section(page).getByText("Downloading Standard")).toBeVisible();
  expect(await calls(page)).toEqual([["meaningChoose", [{ kind: "local", id: "standard" }]]]);
  await expect(section(page).getByText("Ready", { exact: true })).toBeVisible({ timeout: 10_000 });
});

test("meaning: mail goes to a server only after Agree and start, and typing sends nothing", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await server(page, "https://vectors.example/v1");
  await unchanged(page);
  await button(page, "Continue").click();
  const d = dialog(page, "Send the text of your mail to vectors.example?");
  await expect(d).toContainText(/The text of \d+ messages is sent in the background, and new mail as it arrives\. Your questions are sent there too\./);
  await expect(d).toContainText("Personal details are masked on this computer first. Mail you hold back is never sent; it is found by its words only.");
  await expect(d).toContainText("Attached files are left out, because “Let the AI read attached files” is off.");
  await expect(d).toContainText(/About [\d,]+ tokens\. .*vectors\.example may charge you, and HankoMail does not know the price\./);
  await expect(d).toContainText("History shows one line a day for this, not every message.");
  await d.getByRole("button", { name: "Cancel" }).click();
  await unchanged(page);
  expect(await state(page, "meaningAsked")).toBeNull();
  await button(page, "Continue").click();
  await d.getByRole("button", { name: "Agree and start" }).click();
  await expect.poll(() => calls(page)).toEqual([["meaningChoose", [{ kind: "server", address: "https://vectors.example/v1", model: "small-embedding", key: "made-up-key", agreed: true }]]]);
  await expect(section(page).getByText("vectors.example", { exact: true })).toBeVisible();
});

test("meaning: a server cannot be agreed to before it is known what it would be sent", async ({ page }) => {
  await open(page, "off");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const real = w.hankomail.backend.meaningServerEstimate;
    w.hankomail.backend.meaningServerEstimate = () => new Promise((done) => (w.release = () => void real().then(done)));
  });
  await toggle(page).click();
  await server(page, "https://vectors.example/v1");
  await button(page, "Continue").click();
  const agree = dialog(page, /vectors\.example/).getByRole("button", { name: "Agree and start" });
  await expect(agree).toBeDisabled();
  await unchanged(page);
  await page.evaluate(() => (window as unknown as Win).release());
  await expect(agree).toBeEnabled();
});

test("meaning: with attached files on, the dialog for a server says they are included", async ({ page }) => {
  await open(page, "off", { files: "on" });
  await toggle(page).click();
  await server(page, "https://vectors.example/v1");
  await button(page, "Continue").click();
  const d = dialog(page, "Send the text of your mail and attached files to vectors.example?");
  await expect(d).toContainText("The text of attached files that can be read is included, because “Let the AI read attached files” is on.");
  await d.getByRole("button", { name: "Cancel" }).click();
  await unchanged(page);
});

test("meaning: a program on this computer is asked about too, with no word of tokens or a charge", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await server(page, "http://localhost:11434/v1", "small-embedding", "");
  await button(page, "Continue").click();
  const d = dialog(page, "Give the text of your mail to a program on this computer?");
  await expect(d).toContainText("the program at localhost:11434 needs the text of your mail");
  await expect(d).not.toContainText(/token|charge/i);
  await unchanged(page);
  await d.getByRole("button", { name: "Agree and start" }).click();
  await expect.poll(() => called(page)).toEqual(["meaningChoose"]);
});

test("meaning: changing the model asks first and says that the old one works until then", async ({ page }) => {
  await open(page, "ready");
  await button(page, "Change").click();
  await section(page).getByRole("radio", { name: "Most advanced" }).check();
  await button(page, "Continue").click();
  const d = dialog(page, "Change to Most advanced?");
  await expect(d).toContainText("Standard keeps working until that is done.");
  await expect(d).toContainText("When Most advanced is ready, Standard is deleted.");
  await d.getByRole("button", { name: "Cancel" }).click();
  await unchanged(page);
  await button(page, "Continue").click();
  await d.getByRole("button", { name: "Download and change" }).click();
  await expect(section(page).getByText("In use until Most advanced is ready")).toBeVisible();
  await button(page, "Keep Standard").click();
  await expect.poll(() => called(page)).toEqual(["meaningChoose", "meaningCancelDownload"]);
  await expect(section(page).getByText("Getting Most advanced ready")).toHaveCount(0);
});

test("meaning: building again asks first, and for a server says what is sent again", async ({ page }) => {
  await open(page, "ready");
  await button(page, "Build again").click();
  const here = dialog(page, "Prepare your mail again?");
  await expect(here).toContainText("Nothing is downloaded. Standard stays on this computer.");
  await here.getByRole("button", { name: "Cancel" }).click();
  await unchanged(page);
  await open(page, "server");
  await button(page, "Build again").click();
  const there = dialog(page, "Prepare your mail again?");
  await expect(there).toContainText(/The text of \d+ messages is sent to vectors\.example again, masked\./);
  await expect(there).toContainText(/About [\d,]+ tokens \(pieces of words\), which vectors\.example may charge for again\./);
  await unchanged(page);
  await there.getByRole("button", { name: "Send again" }).click();
  await expect.poll(() => called(page)).toEqual(["meaningReset"]);
});

test("meaning: building again names no token number while there is none", async ({ page }) => {
  await open(page, "server");
  await page.evaluate(() => ((window as unknown as Win).hankomail.backend.meaningServerEstimate = () => Promise.reject("no")));
  await button(page, "Build again").click();
  const d = dialog(page, "Prepare your mail again?");
  await expect(d).toContainText("vectors.example may charge for that again.");
  await expect(d).not.toContainText(/token/i);
});

test("meaning: building again on this computer's own server says nothing of tokens or a charge", async ({ page }) => {
  await open(page, "server");
  await patch(page, { server: "localhost" });
  await button(page, "Build again").click();
  await expect(dialog(page, "Prepare your mail again?")).not.toContainText(/token|charge/i);
});

test("meaning: switched off, what is kept can be removed, after asking", async ({ page }) => {
  await open(page, "ready");
  await toggle(page).click();
  await expect(section(page).getByText("Still on this computer")).toBeVisible();
  expect(await called(page)).toEqual(["meaningOff"]);
  await button(page, "Remove from this computer").click();
  const d = dialog(page, "Remove search by meaning from this computer?");
  await expect(d).toContainText("Your mail stays as it is.");
  await d.getByRole("button", { name: "Cancel" }).click();
  expect(await called(page)).toEqual(["meaningOff"]);
  await button(page, "Remove from this computer").click();
  await d.getByRole("button", { name: "Remove", exact: true }).click();
  await expect.poll(() => called(page)).toEqual(["meaningOff", "meaningRemove"]);
  await expect(section(page).getByText("Still on this computer")).toHaveCount(0);
});

test("meaning: leaving the page forgets a question that is open", async ({ page }) => {
  await open(page, "off");
  await toggle(page).click();
  await button(page, "Continue").click();
  await expect(dialog(page, "Download Standard?")).toBeVisible();
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setAiTab: (t: string) => void } } } }).hankomail.store.getState().setAiTab("memory"));
  await expect.poll(() => state(page, "meaningAsked")).toBeNull();
  await unchanged(page);
});

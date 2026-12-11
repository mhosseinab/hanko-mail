// R5-4: Settings · Rules — every condition and action kind can be created, saved and reloaded.
import { test, expect, type Page } from "@playwright/test";

type Rule = { name: string; fromContains: string; subjectContains: string; action: string; target: string };
type Win = { hankomail: { backend: { listRules: () => Promise<Rule[]> } } };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });

const CASES: { when: string; action: string; target?: string; expect: Partial<Rule> }[] = [
  { when: "From", action: "Move to folder", target: "Archive", expect: { fromContains: "x1.example", subjectContains: "", action: "move", target: "Archive" } },
  { when: "Subject", action: "Add label", target: "Travel", expect: { fromContains: "", subjectContains: "x2.example", action: "category", target: "Travel" } },
  { when: "From and subject", action: "Flag", expect: { fromContains: "x3.example", subjectContains: "invoice", action: "flag", target: "" } },
  { when: "From", action: "Mark as read", expect: { action: "read" } },
  { when: "Subject", action: "Delete", expect: { action: "delete" } },
];

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-rules&theme=light");
  await expect(settings(page).getByRole("heading", { name: "Your rules" })).toBeVisible();
}

test("rules: every condition and action kind can be created, saved and reloaded", async ({ page }) => {
  await open(page);
  for (const [i, c] of CASES.entries()) {
    await settings(page).getByRole("button", { name: "New rule" }).click();
    await settings(page).getByRole("textbox", { name: "Name" }).fill(`Rule ${i}`);
    await settings(page).getByRole("button", { name: "When" }).click();
    await page.getByRole("menuitem", { name: c.when, exact: true }).click();
    const first = c.when === "From and subject" ? "From contains" : "Text";
    await settings(page).getByRole("textbox", { name: first }).fill(`x${i + 1}.example`);
    if (c.when === "From and subject") await settings(page).getByRole("textbox", { name: "Subject contains" }).fill("invoice");
    await settings(page).getByRole("button", { name: "Then" }).click();
    await page.getByRole("menuitem", { name: c.action, exact: true }).click();
    if (c.target && c.action === "Move to folder") {
      await settings(page).getByRole("button", { name: "Folder" }).click();
      // The folders are grouped under their account, as in Move to.
      const picker = page.getByRole("dialog", { name: "Folder" });
      await expect(picker.getByText(/^Personal · /)).toBeVisible();
      await picker.getByRole("menuitem", { name: c.target }).first().click();
    } else if (c.target) {
      await settings(page).getByRole("button", { name: "Label" }).click();
      await page.getByRole("menuitem", { name: c.target, exact: true }).click();
    }
    await settings(page).getByRole("button", { name: "Save rule" }).click();
    await expect(settings(page).getByText(`Rule ${i}`, { exact: true })).toBeVisible();
  }
  const stored = await page.evaluate(() => (window as unknown as Win).hankomail.backend.listRules());
  for (const [i, c] of CASES.entries()) {
    const r = stored.find((x) => x.name === `Rule ${i}`)!;
    expect(r).toMatchObject(c.expect);
  }
  // Reloaded into the form unchanged.
  await settings(page).getByRole("button", { name: "Edit" }).nth(stored.findIndex((x) => x.name === "Rule 2")).click();
  await expect(settings(page).getByRole("button", { name: "When" })).toHaveText("From and subject");
  await expect(settings(page).getByRole("textbox", { name: "Subject contains" })).toHaveValue("invoice");
});

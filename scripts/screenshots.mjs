// Takes the screenshots used in the README and on the website.
//
//   pnpm dev            (in another terminal: the interface on sample mail)
//   node scripts/screenshots.mjs
//
// Each picture is one of the design's screens (src/app/screens.ts), opened with
// `?screen=<name>&theme=light|dark` on the sample backend, so the pictures show no
// real messages and always the same state. Needs a Chromium: set CHROME to its
// path, or have Playwright's browsers installed (`pnpm exec playwright install chromium`).
import { existsSync, mkdirSync, readdirSync, copyFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright-core";

const url = process.env.HANKOMAIL_URL ?? "http://localhost:1420";
const out = new URL("../docs/", import.meta.url).pathname;
const features = join(out, "features");
const site = new URL("../website/src/assets/screens/", import.meta.url).pathname;

function findChrome() {
  if (process.env.CHROME) return process.env.CHROME;
  const cache = join(homedir(), ".cache", "ms-playwright");
  for (const dir of existsSync(cache) ? readdirSync(cache).filter((d) => d.startsWith("chromium-")).sort().reverse() : []) {
    for (const sub of ["chrome-linux64", "chrome-linux"]) {
      const file = join(cache, dir, sub, "chrome");
      if (existsSync(file)) return file;
    }
  }
  return undefined; // Playwright finds its own browser
}

const browser = await chromium.launch({ executablePath: findChrome() });
mkdirSync(features, { recursive: true });

/** Opens a design screen and waits until it is drawn. */
async function screen(page, name, theme) {
  await page.goto(`${url}/?screen=${name}&theme=${theme}`);
  await page.locator(`html[data-screen="${name}"]`).waitFor();
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(600); // the sample mail arrives a moment after the frame
}

/** The whole window: [file, screen]. Light and dark. */
const WINDOWS = [
  ["inbox", "inbox"],
  ["warning", "warnings"],
  ["mailing", "newsletter"],
  ["welcome", "setup"],
];

/** One part of a screen, for the feature table: [file, screen, the part's role and accessible name]. Light only. */
const PARTS = [
  ["accounts.png", "inbox", ["region", "Folders"]],
  ["search.png", "search", ["region", "Search"]],
  ["phishing.png", "warnings", ["region", "Reading"]],
  ["trackers.png", "newsletter", ["region", "Reading"]],
  ["writing.png", "compose", ["region", "Reading"]],
  ["organise.png", "move", ["dialog", "Move to"]],
  ["privacy.png", "settings-ai-privacy", ["region", "Settings"]],
];

for (const theme of ["light", "dark"]) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  for (const [file, name] of WINDOWS) {
    await screen(page, name, theme);
    await page.screenshot({ path: join(out, theme === "dark" ? `${file}-dark.png` : `${file}.png`) });
  }
  if (theme === "light") {
    for (const [file, name, [role, label]] of PARTS) {
      await screen(page, name, theme);
      const target = page.getByRole(role, { name: label, exact: true }).first();
      await target.screenshot({ path: join(features, file) });
    }
  }
  await context.close();
}

/** The banner at the top of the README, also sized for GitHub's social preview. */
const cover = await browser.newContext({ viewport: { width: 1280, height: 640 }, deviceScaleFactor: 2 });
const page = await cover.newPage();
await page.goto(new URL("./cover.html", import.meta.url).href);
await page.evaluate(() => document.fonts.ready);
await page.waitForTimeout(300);
await page.screenshot({ path: join(out, "cover.png") });
await cover.close();
await browser.close();

// The website shows the light ones.
if (existsSync(join(site, ".."))) {
  mkdirSync(site, { recursive: true });
  for (const file of ["inbox.png", "inbox-dark.png", "warning.png", "welcome.png"]) copyFileSync(join(out, file), join(site, file));
  copyFileSync(join(features, "search.png"), join(site, "search.png"));
}
console.log(`Screenshots written to ${out}`);

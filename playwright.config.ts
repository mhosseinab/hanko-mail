import { defineConfig } from "@playwright/test";

// The visual checks of the redesign (docs/plans/redesign-plan.md, section 3).
// References live in design/figma/ and are never written by a test run.
export default defineConfig({
  testDir: "tests/ui",
  snapshotPathTemplate: "design/figma/{arg}{ext}",
  updateSnapshots: "none",
  fullyParallel: true,
  reporter: [["./tests/ui/summary.ts"], ["line"]],
  // Without hinting, text has the same width on every Linux machine: with it, CI's runner drew some labels 3 px off the references.
  use: { baseURL: "http://localhost:1420", deviceScaleFactor: 1, trace: "off", launchOptions: { args: ["--font-render-hinting=none"] } },
  webServer: { command: "pnpm dev", url: "http://localhost:1420", reuseExistingServer: true, timeout: 60_000 },
});

import { defineConfig } from "@playwright/test";

// The visual checks of the redesign (docs/plans/redesign-plan.md, section 3).
// References live in design/figma/ and are never written by a test run.
export default defineConfig({
  testDir: "tests/ui",
  snapshotPathTemplate: "design/figma/{arg}{ext}",
  updateSnapshots: "none",
  fullyParallel: true,
  reporter: [["./tests/ui/summary.ts"], ["line"]],
  use: { baseURL: "http://localhost:1420", deviceScaleFactor: 1, trace: "off" },
  webServer: { command: "pnpm dev", url: "http://localhost:1420", reuseExistingServer: true, timeout: 60_000 },
});

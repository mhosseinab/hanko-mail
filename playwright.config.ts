import { defineConfig } from "@playwright/test";

// The UI tests, on the sample backend. HANKOMAIL_UI_PORT gives a worktree its own dev server, so
// parallel worktrees never test each other's; without it, whatever answers on 1420 is reused.
const ownPort = process.env.HANKOMAIL_UI_PORT || "";
const port = ownPort || "1420";
// Calendar specs run in two time zones; every other spec keeps the one project it always had.
const calendarSpecs = /calendar[^/]*\.spec\.ts$/;
export default defineConfig({
  testDir: "tests/ui",
  fullyParallel: true,
  reporter: [["./tests/ui/summary.ts"], ["line"]],
  use: { baseURL: `http://localhost:${port}`, deviceScaleFactor: 1, trace: "off" },
  projects: [
    { name: "", testIgnore: calendarSpecs },
    { name: "tz-berlin", testMatch: calendarSpecs, use: { timezoneId: "Europe/Berlin" } },
    { name: "tz-la", testMatch: calendarSpecs, use: { timezoneId: "America/Los_Angeles" } },
  ],
  // Vite itself, not `pnpm dev`: pnpm puts the script in its own process group, which Playwright's
  // stop does not reach, so Vite kept the output open and the run never ended.
  webServer: {
    command: `node node_modules/vite/bin/vite.js${ownPort ? ` --port ${ownPort} --strictPort` : ""}`,
    url: `http://localhost:${port}`,
    reuseExistingServer: !ownPort,
    timeout: 60_000,
  },
});

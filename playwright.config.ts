import { defineConfig } from "@playwright/test";

// The UI tests, on the sample backend. HANKOMAIL_UI_PORT gives a worktree its own dev server, so
// parallel worktrees never test each other's; without it, whatever answers on 1420 is reused.
const ownPort = process.env.HANKOMAIL_UI_PORT || "";
const port = ownPort || "1420";
export default defineConfig({
  testDir: "tests/ui",
  fullyParallel: true,
  reporter: [["./tests/ui/summary.ts"], ["line"]],
  use: { baseURL: `http://localhost:${port}`, deviceScaleFactor: 1, trace: "off" },
  webServer: {
    command: ownPort ? `pnpm dev --port ${ownPort} --strictPort` : "pnpm dev",
    url: `http://localhost:${port}`,
    reuseExistingServer: !ownPort,
    timeout: 60_000,
  },
});

import { defineConfig } from "@playwright/test";

// The UI tests, on the sample backend.
export default defineConfig({
  testDir: "tests/ui",
  fullyParallel: true,
  reporter: [["./tests/ui/summary.ts"], ["line"]],
  use: { baseURL: "http://localhost:1420", deviceScaleFactor: 1, trace: "off" },
  webServer: { command: "pnpm dev", url: "http://localhost:1420", reuseExistingServer: true, timeout: 60_000 },
});

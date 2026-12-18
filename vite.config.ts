import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Node's process, without its type package (the config runs in Node; the app never sees it).
declare const process: { env: Record<string, string | undefined> };

// Tauri expects a fixed port and ignores its own Rust sources when watching. HANKOMAIL_UI_PORT moves
// the browser-only dev server, so parallel worktrees can each run the UI tests.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: Number(process.env.HANKOMAIL_UI_PORT) || 1420,
    strictPort: true,
    // The usage counter is a project of its own; their local databases change constantly.
    watch: { ignored: ["**/src-tauri/**", "**/.cloud/**"] },
  },
  test: { environment: "node", include: ["src/**/*.test.ts", "src/**/*.test.tsx"] },
});

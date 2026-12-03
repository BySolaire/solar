import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests/browser",
  workers: 1,
  // On a loaded CI runner, the first visit to a view compiles it on the cold
  // dev server, and a test can run past its time limit with no change to the
  // web app (lot D, 2026-12-03: the same code passed before and after). One
  // retry in CI absorbs that; a test that only passes on retry is still
  // listed as "flaky" in the job log, so it stays visible.
  retries: process.env.CI ? 1 : 0,
  use: {
    baseURL: "http://127.0.0.1:1435",
    viewport: { width: 1000, height: 800 },
    trace: "retain-on-failure",
  },
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    { name: "webkit", use: { browserName: "webkit" } },
  ],
  webServer: {
    command: "npm run dev -- --host 127.0.0.1 --port 1435",
    url: "http://127.0.0.1:1435/tests/browser/transcript.html",
    reuseExistingServer: false,
  },
});

// Runs against site/dist on a local static server, or against BASE_URL when it is set
// (the post-deploy smoke test sets it to the live site).
import { defineConfig, devices } from "@playwright/test";

const live = process.env.BASE_URL;
const port = 4173;

export default defineConfig({
  testDir: "tests",
  timeout: 30_000,
  retries: live ? 2 : 0,
  reporter: [["list"]],
  use: { baseURL: live ?? `http://127.0.0.1:${port}`, trace: "off" },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] } },
    { name: "phone", use: { ...devices["Pixel 7"] } },
  ],
  webServer: live
    ? undefined
    : {
        command: `python3 -m http.server ${port} --bind 127.0.0.1 --directory ../site/dist`,
        url: `http://127.0.0.1:${port}/`,
        reuseExistingServer: true,
        stderr: "ignore",
      },
});

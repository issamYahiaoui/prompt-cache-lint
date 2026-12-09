import { expect, test } from "@playwright/test";

test("opens with the default example linted", async ({ page }) => {
  await page.goto("/playground/");
  await expect(page.getByRole("button", { name: "Tool order" })).toHaveAttribute("aria-pressed", "true");
  const result = page.locator("#result");
  await expect(result.locator(".state.fail")).toHaveText("1 error");
  const finding = result.locator(".findings figure").first();
  await expect(finding.locator("figcaption")).toContainText("error · tool-order · pasted#2");
  await expect(finding).toContainText("Lost ~1,213 cached tokens, est. $0.0029");
  await expect(finding.locator(".t-del")).toContainText("- Find an order by its number.");
  await expect(finding.locator(".t-add")).toContainText("+ Stock level of a product");
  await expect(result.locator(".tree")).toBeVisible();
});

test("lints an edited input", async ({ page }) => {
  await page.goto("/playground/");
  await expect(page.locator("#result .state.fail")).toBeVisible();
  const system = (text) =>
    JSON.stringify({
      model: "claude-sonnet-5-5",
      system: [{ type: "text", text: `${text} ${"Answer briefly and cite the policy. ".repeat(200)}` }],
      messages: [{ role: "user", content: "Where is my order?" }],
    });
  await page.getByLabel("Requests").fill(`${system("You are the support bot.")}\n${system("You are the returns bot.")}\n`);
  await expect(page.getByRole("button", { name: "Tool order" })).toHaveAttribute("aria-pressed", "false");
  const finding = page.locator("#result .findings figure").first();
  await expect(finding.locator("figcaption")).toContainText("system-changed · pasted#2");
  await expect(finding.locator(".t-del")).toContainText("- suppor");
  await expect(finding.locator(".t-add")).toContainText("+ return");
});

test("shows a readable error and recovers", async ({ page }) => {
  await page.goto("/playground/");
  await page.getByLabel("Requests").fill('{"model": ');
  await expect(page.getByRole("alert")).toContainText("pasted: not JSON or JSON Lines");
  await page.getByRole("button", { name: "Clean" }).click();
  await expect(page.locator("#result .state.ok")).toHaveText("No cache breakers found");
});

test("presets load and the keyboard reaches them", async ({ page }) => {
  await page.goto("/playground/");
  await expect(page.locator("#result .state.fail")).toBeVisible();
  await page.getByRole("button", { name: "System prompt" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#result .findings figcaption").first()).toContainText("system-changed");
  await page.getByRole("button", { name: "Timestamp" }).click();
  await expect(page.locator("#result .findings figcaption").first()).toContainText("volatile-early");
});

test("pages are dark by default and the theme switch is remembered", async ({ page }) => {
  await page.goto("/");
  const html = page.locator("html");
  await expect(html).not.toHaveAttribute("data-theme", "light");
  const toggle = page.getByRole("button", { name: "Light theme" });
  await expect(toggle).toHaveText("");
  await toggle.click();
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.goto("/playground/");
  await expect(html).toHaveAttribute("data-theme", "light");
});

test("home page links the playground and serves the sample report", async ({ page, request }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Try it in your browser" }).click();
  await expect(page).toHaveURL(/\/playground\/?$/);
  for (const path of ["/report.json", "/report.sarif", "/report.txt", "/demo.gif", "/walkthrough.mp4", "/playground/thrift.wasm"]) {
    expect((await request.get(path)).ok(), path).toBe(true);
  }
});

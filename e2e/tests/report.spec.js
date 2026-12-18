import { expect, test } from "@playwright/test";

// The page `prompt-cache-lint --format html` writes, as the site publishes it for the broken fixtures.

test("the home page links the HTML report", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "HTML report" }).click();
  // Workers static assets redirect `/report.html` to its canonical `/report`; a plain server does not.
  await expect(page).toHaveURL(/\/report(\.html)?$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Prompt cache report");
});

test("the report lists each finding with its changed bytes", async ({ page }) => {
  await page.goto("/report.html");
  const rows = page.locator("section:has(#findings) table.data tbody tr");
  await expect(rows.first()).toBeVisible();
  const count = await rows.count();
  await expect(page.locator("ol.findings > li")).toHaveCount(count);
  await expect(page.locator("ol.findings code[data-lang=diff] .t-del").first()).toBeVisible();
  await expect(page.locator("ol.findings code[data-lang=diff] .t-add").first()).toBeVisible();
  await expect(page.locator(".tree")).toBeVisible();
});

test("findings sort by cost and filter by text", async ({ page }) => {
  await page.goto("/report.html");
  const table = page.locator("section:has(#findings) table.data");
  await table.getByRole("button", { name: "Est. cost" }).click();
  await table.getByRole("button", { name: "Est. cost" }).click();
  const costs = await table.locator("tbody tr td:last-child").evaluateAll((cells) =>
    cells.map((cell) => cell.dataset.value).filter(Boolean).map(Number),
  );
  expect(costs.length).toBeGreaterThan(0);
  expect(costs).toEqual([...costs].sort((a, b) => b - a));
  await page.getByRole("searchbox", { name: "Filter findings" }).fill("tool-order");
  for (const row of await table.locator("tbody tr:visible").all()) await expect(row).toContainText("tool-order");
});

test("report sections keep the page rhythm", async ({ page }) => {
  await page.goto("/report.html");
  const gaps = await page.evaluate(() =>
    [...document.querySelectorAll("main > .sec")].map((sec) => {
      const box = (node) => node.getBoundingClientRect();
      const [title, intro] = sec.querySelectorAll(".head > *");
      return {
        section: Math.round(box(sec).top - box(sec.previousElementSibling).bottom),
        heading: Math.round(box(intro).top - box(title).bottom),
        content: Math.round(box(sec.children[1]).top - box(sec.querySelector(".head")).bottom),
      };
    }),
  );
  expect(gaps.length).toBe(3);
  for (const gap of gaps) expect(gap).toEqual({ section: 88, heading: 12, content: 24 });
});

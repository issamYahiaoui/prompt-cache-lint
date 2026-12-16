import { expect, test } from "@playwright/test";

// Every page keeps one left and one right edge: the brand, headings and blocks start where the
// brand does, and blocks end where the theme icon does (not its 44px hit area).
const edges = () => {
  const box = (node) => node.getBoundingClientRect();
  const left = box(document.querySelector(".brand")).left;
  const theme = box(document.querySelector(".top .theme"));
  const right = theme.right - (theme.width - 20) / 2;
  const misses = [];
  for (const node of document.querySelectorAll("main .head > *, main > section > .block, main > .sec > .block")) {
    if (Math.abs(box(node).left - left) > 0.5) misses.push(`left of ${node.tagName}: ${box(node).left} vs ${left}`);
  }
  for (const node of document.querySelectorAll("main > section > .block, main > .sec > .block")) {
    if (Math.abs(box(node).right - right) > 0.5) misses.push(`right of ${node.tagName}: ${box(node).right} vs ${right}`);
  }
  if (document.documentElement.scrollWidth > innerWidth) misses.push("page scrolls sideways");
  return misses;
};

for (const path of ["/", "/playground/", "/report.html", "/404.html"]) {
  test(`${path} keeps one left and one right edge`, async ({ page }) => {
    await page.goto(path);
    expect(await page.evaluate(edges)).toEqual([]);
  });
}

test("block captions keep their controls 16px from the edge", async ({ page }) => {
  await page.goto("/");
  const inset = await page.evaluate(() => {
    const block = document.querySelector("[data-demo]").closest(".block").getBoundingClientRect();
    const button = document.querySelector("[data-demo]").getBoundingClientRect();
    return block.right - 1 - (button.right - (button.width - 16) / 2);
  });
  expect(Math.abs(inset - 16)).toBeLessThan(0.6);
});

test("the API select and the Lint button have the same height", async ({ page }) => {
  await page.goto("/playground/");
  const [select, button] = await Promise.all([
    page.locator("#provider").boundingBox(),
    page.locator(".controls .btn").boundingBox(),
  ]);
  expect(button.height).toBe(select.height);
  expect(button.y + button.height).toBe(select.y + select.height);
});

import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";

const cell = (p: Page, r: number, c: number) => p.locator(".grid-row").nth(r).locator(".grid-cell").nth(c);
const run = (p: Page) => p.locator(".modal-foot button.primary");
const picked = (p: Page) => p.locator(".modal .transfer-col").last().locator(".transfer-item");
const menu = async (p: Page, name: string, item: string) => {
  await p.locator("button.menu-trigger", { hasText: name }).click();
  await p.locator(".drop-btn", { hasText: item }).first().click();
};
const openFile = async (p: Page, name: string, text: string) => {
  const chooser = p.waitForEvent("filechooser");
  await menu(p, "File", "Open File");
  await (await chooser).setFiles({ name, mimeType: "text/csv", buffer: Buffer.from(text) });
};
const openTool = async (p: Page, query: string) => {
  await p.keyboard.press("Control+k");
  await expect(p.locator(".cmd-input")).toHaveValue("");
  await p.keyboard.type(query);
  await p.keyboard.press("Enter");
  await expect(p.locator(".modal")).toBeVisible();
};

test.beforeEach(async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible({ timeout: 25_000 });
});

test("asks before a blank sheet replaces unsaved work, then starts at the first cell", async ({ page }) => {
  await cell(page, 0, 0).click();
  await page.keyboard.type("x");
  await page.keyboard.press("Enter");
  await expect(page.getByText("• Unsaved")).toBeVisible();
  await page.locator(".grid-scroll").evaluate((el) => el.scrollTo(0, 1200));
  await menu(page, "File", "New Blank Dataset");
  await expect(page.getByRole("dialog")).toContainText("This window has unsaved work");
  await page.keyboard.press("Escape");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();
  await menu(page, "File", "New Blank Dataset");
  await page.getByRole("button", { name: "Replace Data" }).click();
  await expect(page.getByText("0 Rows × 0 Vars")).toBeVisible();
  expect(await page.locator(".grid-scroll").evaluate((el) => el.scrollTop)).toBe(0);
  await expect(page.locator(".status-bar")).toContainText("R1C1");
  // Nothing unsaved now: a sample opens at once
  await menu(page, "File", "Clinical");
  await expect(page.getByText(/60 Rows/)).toBeVisible();
});

test("a double click on Run adds one analysis", async ({ page }) => {
  await openTool(page, "Descriptive Statistics");
  await run(page).dblclick();
  await expect(page.locator(".out-card")).toHaveCount(1);
  await page.waitForTimeout(400);
  await expect(page.locator(".out-card")).toHaveCount(1);
});

test("windows start with sensible variables in the user's own data", async ({ page }) => {
  await openFile(page, "a.csv", "Hasta No,Son Test,Ön Test\n1,12,10\n2,15,11\n3,14,13\n4,18,12\n");
  await expect(page.getByText("4 Rows × 3 Vars")).toBeVisible();
  await openTool(page, "Paired-Samples t");
  await expect(page.locator(".modal select").nth(0)).toHaveValue("Ön Test");
  await expect(page.locator(".modal select").nth(1)).toHaveValue("Son Test");
  await page.locator(".modal select").nth(2).selectOption("greater");
  await expect(page.locator(".modal")).toContainText("Ön Test is higher on average than Son Test");
  await page.keyboard.press("Escape");
  await openTool(page, "Recode");
  await expect(page.locator(".modal textarea")).toHaveValue("");
  await expect(page.locator(".modal input").first()).toHaveValue("");
  await page.keyboard.press("Escape");

  await openFile(page, "b.csv", "Saat,Not\n1,50\n2,55\n3,64\n4,70\n5,72\n");
  await expect(page.getByText("5 Rows × 2 Vars")).toBeVisible();
  await openTool(page, "Linear Regression");
  await expect(page.locator(".modal select").first()).toHaveValue("Not");
  await expect(picked(page)).toHaveText(["Saat"]);
  await page.locator(".modal select").first().selectOption("Saat");
  await expect(picked(page)).toHaveText(["Not"]);
  await page.keyboard.press("Escape");

  await openFile(page, "c.csv", "Katılımcı,Yaş,S1,S2,S3,S4\n1,20,3,4,3,4\n2,22,2,2,3,2\n3,21,5,4,5,5\n4,25,1,2,1,2\n5,23,4,4,4,3\n");
  await expect(page.getByText("5 Rows × 6 Vars")).toBeVisible();
  await openTool(page, "Reliability");
  await expect(picked(page)).toHaveText(["S1", "S2", "S3", "S4"]);
});

test("the calculator keeps a number per mode and names a blank box", async ({ page }) => {
  await openTool(page, "Probability");
  const value = page.locator(".modal input[type=number]").first();
  await expect(value).toHaveValue("1.96");
  await page.locator(".modal select").nth(1).selectOption("inv");
  await expect(value).toHaveValue("0.95");
  await page.locator(".modal select").first().selectOption("t");
  await page.locator(".modal input[type=number]").nth(1).fill("");
  await run(page).click();
  await expect(page.locator(".toast")).toContainText("Enter the degrees of freedom (df) first");
  await page.locator(".modal input[type=number]").nth(1).fill("12");
  await run(page).click();
  await expect(page.locator(".out-card").first()).toContainText("1.782");
});

test("a project with damaged analyses still opens with the others", async ({ page }) => {
  await openTool(page, "Descriptive Statistics");
  await run(page).click();
  await expect(page.locator(".out-card")).toHaveCount(1);
  const download = page.waitForEvent("download");
  await menu(page, "File", "Save Project");
  const project = JSON.parse(readFileSync((await (await download).path())!, "utf8"));
  const good = project.outputs[0];
  project.outputs = [
    { id: "a", time: "" },
    { ...good, id: "b", result: { title: "No tables" } },
    { ...good, id: "c", result: { ...good.result, tables: [{ caption: "x" }], charts: [{ title: "x", chart_type: "histogram" }, { title: "y", chart_type: "heatmap", payload: { matrix: [[null, 1], [1]], labels: ["a", "b"] } }] } },
    null,
    good,
  ];
  await openFile(page, "bozuk.sigma", JSON.stringify(project));
  await expect(page.locator(".toast")).toContainText("2 saved analyses were damaged and left out");
  await page.getByRole("button", { name: "Output Viewer" }).click();
  await expect(page.locator(".out-card")).toHaveCount(3);
  await expect(page.locator(".out-card").last()).toContainText("Descriptive");
});

test("keyboard focus stays with a button and AltGr characters start typing", async ({ page }) => {
  await cell(page, 0, 0).click();
  await page.evaluate(() =>
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "@", ctrlKey: true, altKey: true, bubbles: true, cancelable: true }))
  );
  await expect(page.locator(".inline-input")).toHaveValue("@");
  await page.keyboard.press("Escape");
  await page.locator(".toolbar button", { hasText: "Descriptives" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".modal")).toContainText("Descriptive");
  await expect(page.locator(".inline-input")).toHaveCount(0);
  await page.keyboard.press("Escape");

  // After a mouse click on Undo, Enter opens the cell instead of undoing again
  await cell(page, 0, 0).click();
  for (const value of ["x", "y"]) {
    await page.keyboard.type(value);
    await page.keyboard.press("Enter");
  }
  await expect(cell(page, 1, 0)).toHaveText("y");
  await page.locator(".toolbar button[title*=Undo]").click();
  await expect(cell(page, 1, 0)).toHaveText("POL-1002");
  await page.keyboard.press("Enter");
  await expect(page.locator(".inline-input")).toHaveCount(1);
  await expect(cell(page, 0, 0)).toHaveText("x");
});

test("copied cells carry real numbers for Excel", async ({ page }) => {
  await openFile(page, "d.csv", "Kod,Puan,Tarih\n007,2.5,2026-12-25\n1-2,8.37,2026-12-26\n");
  await expect(page.getByText("2 Rows × 3 Vars")).toBeVisible();
  await page.evaluate(() => {
    window.addEventListener("copy", (e) => ((window as unknown as { html: string }).html = e.clipboardData!.getData("text/html")));
  });
  await cell(page, 0, 0).click();
  await cell(page, 1, 2).click({ modifiers: ["Shift"] });
  await page.keyboard.press("Control+c");
  await expect(page.locator(".toast")).toContainText("Copied 2×3 cells");
  const html = await page.evaluate(() => (window as unknown as { html: string }).html);
  expect(html).toContain('<td x:num="2.5">2.5</td>');
  expect(html).toContain(`<td style="mso-number-format:'\\@'">007</td>`);
  expect(html).toContain("<td>2026-12-25</td>");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("007\t2.5\t2026-12-25\n1-2\t8.37\t2026-12-26");
});

test("a new result is shown even when an older one was being read", async ({ page }) => {
  const cards = page.locator(".out-card");
  for (const n of [1, 2, 3]) {
    await openTool(page, "Descriptive Statistics");
    await run(page).click();
    await expect(cards).toHaveCount(n);
  }
  const main = page.locator(".output-main");
  await main.evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect.poll(() => main.evaluate((el) => el.scrollTop)).toBeGreaterThan(100);
  // Closing or re-running an older result keeps the place
  await cards.last().getByRole("button", { name: "Re-run" }).click();
  await expect(page.locator(".toast")).toContainText("Re-ran");
  expect(await main.evaluate((el) => el.scrollTop)).toBeGreaterThan(100);
  await openTool(page, "Histogram");
  await run(page).click();
  await expect(cards).toHaveCount(4);
  await expect.poll(() => main.evaluate((el) => el.scrollTop)).toBe(0);
  await expect(cards.first()).toContainText("Histogram");
  await page.waitForTimeout(500);
  expect(await main.evaluate((el) => el.scrollTop)).toBe(0);
});

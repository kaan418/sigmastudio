import { expect, test, type Page } from "@playwright/test";

const cell = (p: Page, r: number, c: number) => p.locator(".grid-row").nth(r).locator(".grid-cell").nth(c);
const vars = (p: Page) => p.locator(".var-table tbody tr:not(.passive)");
const rowNum = (p: Page, r: number) => p.locator(".grid-rownum").nth(r);

test.beforeEach(async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible({ timeout: 25_000 });
});

test("copies and pastes between cells, also while a cell is open for editing", async ({ page }) => {
  await expect(cell(page, 0, 0)).toHaveText("POL-1001");
  await cell(page, 0, 0).click();
  await page.keyboard.press("Control+c");
  await cell(page, 1, 0).click();
  await page.keyboard.press("Control+v");
  await expect(cell(page, 1, 0)).toHaveText("POL-1001");

  // Double-clicked cells: the whole value is copied and replaced
  await cell(page, 2, 0).dblclick();
  await page.keyboard.press("Control+c");
  await page.keyboard.press("Escape");
  await cell(page, 3, 0).dblclick();
  await page.keyboard.press("Control+v");
  await page.keyboard.press("Enter");
  await expect(cell(page, 3, 0)).toHaveText("POL-1003");

  // A block pasted into an open cell goes to the grid
  await page.evaluate(() => navigator.clipboard.writeText("A\r\nB\r\n"));
  await cell(page, 4, 0).dblclick();
  await page.keyboard.press("Control+v");
  await expect(cell(page, 4, 0)).toHaveText("A");
  await expect(cell(page, 5, 0)).toHaveText("B");
  await expect(cell(page, 6, 0)).toHaveText("POL-1007");
});

test("Clear removes whole rows and variables but only empties cells", async ({ page }) => {
  await rowNum(page, 1).click();
  await page.keyboard.press("Delete");
  await expect(page.getByText("79 Rows × 12 Vars")).toBeVisible();
  await expect(cell(page, 1, 0)).toHaveText("POL-1003");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();

  await page.locator(".grid-hcell").nth(1).click({ button: "right" });
  await page.locator(".context-menu-item", { hasText: "Clear" }).click();
  await expect(page.getByText("80 Rows × 11 Vars")).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();

  await cell(page, 1, 0).click();
  await page.keyboard.press("Delete");
  await expect(cell(page, 1, 0)).toHaveText("");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();

  // Clearing a stray value returns the variables it created to unused
  await cell(page, 0, 13).click();
  await page.keyboard.type("5");
  await page.keyboard.press("Enter");
  await expect(page.getByText("80 Rows × 14 Vars")).toBeVisible();
  await cell(page, 0, 13).click();
  await page.keyboard.press("Delete");
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();
  await expect(cell(page, 0, 13)).toHaveClass(/passive/);

  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  await expect(rowNum(page, 0)).toHaveClass(/passive/);
});

test("Variable View copies fields and whole variables", async ({ page }) => {
  await page.getByRole("button", { name: "Variable View" }).click();
  const label = (r: number) => vars(page).nth(r).locator("input[aria-label^='Label for']");
  const source = await label(1).inputValue();
  expect(source).not.toBe("");
  await label(1).click();
  await page.keyboard.press("Control+c");
  await label(2).click();
  await page.keyboard.press("Control+v");
  await expect(label(2)).toHaveValue(source);
  await page.keyboard.press("Tab");

  await vars(page).nth(1).locator(".var-rownum").click();
  await page.keyboard.press("Control+c");
  await page.locator(".var-table tbody tr").nth(12).locator(".var-rownum").click();
  await page.keyboard.press("Control+v");
  await expect(vars(page)).toHaveCount(13);
  await vars(page).nth(12).locator(".var-rownum").click();
  await page.keyboard.press("Delete");
  await expect(vars(page)).toHaveCount(12);
});

test("results fit a narrow window and the Output Tree can be hidden", async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 700 });
  await page.locator(".toolbar button", { hasText: "t-Test" }).click();
  await page.locator(".modal-foot button.primary").click();
  const card = page.locator(".out-card").first();
  await expect(card).toContainText("Independent Samples t-Test");
  await expect(card).not.toContainText("Non-normal data?");
  const overflow = await page.locator(".output-main").evaluate((el) => el.scrollWidth - el.clientWidth);
  expect(overflow).toBeLessThanOrEqual(1);
  const before = (await card.boundingBox())!.width;
  await page.getByRole("button", { name: "Hide Output Tree" }).click();
  expect((await card.boundingBox())!.width).toBeGreaterThan(before + 100);
  await page.getByRole("button", { name: "Show Output Tree" }).click();
  await expect(page.getByRole("button", { name: "Hide Output Tree" })).toBeVisible();
});

test("asks before a file replaces unsaved data in the browser tab", async ({ page }) => {
  await cell(page, 0, 0).click();
  await page.keyboard.press("Delete");
  await expect(cell(page, 0, 0)).toHaveText("");
  const openCsv = async (accept: boolean) => {
    page.once("dialog", (d) => (accept ? d.accept() : d.dismiss()));
    await page.locator("button.menu-trigger", { hasText: "File" }).click();
    const chooser = page.waitForEvent("filechooser");
    await page.locator(".drop-btn", { hasText: "Open File" }).click();
    await (await chooser).setFiles({ name: "kucuk.csv", mimeType: "text/csv", buffer: Buffer.from("X,Y\n1,2\n3,4\n") });
  };
  await openCsv(false);
  await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible();
  await openCsv(true);
  await expect(page.getByText("2 Rows × 2 Vars")).toBeVisible();
  await expect(page).toHaveTitle(/kucuk\.csv/);
});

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

test("paste fills every selected cell", async ({ page }) => {
  const column = async (c: number, from: number, to: number) => {
    const out: string[] = [];
    for (let r = from; r <= to; r++) out.push((await cell(page, r, c).textContent()) ?? "");
    return out;
  };
  const select = async (r1: number, c1: number, r2: number, c2: number) => {
    await cell(page, r1, c1).click();
    await cell(page, r2, c2).click({ modifiers: ["Shift"] });
  };
  const age = await column(3, 0, 12);

  // One value into ten cells; the cell below stays
  await cell(page, 0, 3).click();
  await page.keyboard.press("Control+c");
  await select(1, 3, 10, 3);
  await page.keyboard.press("Control+v");
  await expect(cell(page, 10, 3)).toHaveText(age[0]);
  expect(await column(3, 0, 12)).toEqual([...Array(11).fill(age[0]), age[11], age[12]]);
  await page.keyboard.press("Control+z");
  await expect(cell(page, 10, 3)).toHaveText(age[10]);
  expect(await column(3, 0, 12)).toEqual(age);

  // The right-click menu does the same, over several columns
  await cell(page, 0, 3).click();
  await page.keyboard.press("Control+c");
  await select(2, 7, 4, 8);
  await cell(page, 3, 7).click({ button: "right" });
  await page.locator(".context-menu-item", { hasText: "Paste" }).click();
  await expect(cell(page, 4, 8)).toHaveText(age[0]);
  await expect(cell(page, 2, 7)).toHaveText(age[0]);
  await page.keyboard.press("Control+z");

  // Two values repeat over six cells, and go in once when the selection does not fit them
  await page.evaluate(() => navigator.clipboard.writeText("1\r\n2\r\n"));
  await select(0, 3, 5, 3);
  await page.keyboard.press("Control+v");
  await expect(cell(page, 5, 3)).toHaveText("2.00");
  expect(await column(3, 0, 6)).toEqual(["1.00", "2.00", "1.00", "2.00", "1.00", "2.00", age[6]]);
  await page.keyboard.press("Control+z");
  await expect(cell(page, 5, 3)).toHaveText(age[5]);
  await select(0, 3, 4, 3);
  await page.keyboard.press("Control+v");
  await expect(cell(page, 1, 3)).toHaveText("2.00");
  expect(await column(3, 2, 6)).toEqual(age.slice(2, 7));
  await page.keyboard.press("Control+z");
  await expect(cell(page, 1, 3)).toHaveText(age[1]);

  // A short list goes in once when a whole column is selected
  await page.locator(".grid-hcell", { hasText: /^Age/ }).first().click();
  await page.keyboard.press("Control+v");
  await expect(cell(page, 1, 3)).toHaveText("2.00");
  expect(await column(3, 2, 6)).toEqual(age.slice(2, 7));
  await page.keyboard.press("Control+z");
  await expect(cell(page, 1, 3)).toHaveText(age[1]);

  // Unused cells below the data are filled too
  await page.locator("button.menu-trigger", { hasText: "File" }).click();
  await page.locator(".drop-btn", { hasText: "New Blank" }).click();
  await page.locator(".modal-foot button.primary, .modal-foot button.danger").first().click();
  await page.evaluate(() => navigator.clipboard.writeText("1"));
  await select(0, 0, 11, 0);
  await page.keyboard.press("Control+v");
  await expect(page.getByText("12 Rows × 1 Vars")).toBeVisible();
  expect(await column(0, 0, 11)).toEqual(Array(12).fill("1.00"));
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

const openText = async (page: Page, name: string, text: string) => {
  await page.locator("button.menu-trigger", { hasText: "File" }).click();
  const chooser = page.waitForEvent("filechooser");
  await page.locator(".drop-btn", { hasText: "Open File" }).click();
  await (await chooser).setFiles({ name, mimeType: "text/csv", buffer: Buffer.from(text) });
};
const openTool = async (page: Page, query: string) => {
  await page.keyboard.press("Control+k");
  await expect(page.locator(".cmd-input")).toHaveValue("");
  await page.keyboard.type(query);
  await page.keyboard.press("Enter");
  await expect(page.locator(".modal")).toBeVisible();
};
const run = (page: Page) => page.locator(".modal-foot button.primary").click();

test("Undo takes back the edit but keeps a filter that was set after it", async ({ page }) => {
  await openText(page, "notlar.csv", "ad,puan\nAli,10\nVeli,20\nCan,30\n");
  await expect(page.getByText("3 Rows × 2 Vars")).toBeVisible();
  await cell(page, 0, 1).click();
  await page.keyboard.type("15");
  await page.keyboard.press("Enter");
  await expect(cell(page, 0, 1)).toHaveText("15.00");
  await openTool(page, "Select Cases");
  await page.locator(".modal select").first().selectOption("puan");
  await page.locator(".modal select").nth(1).selectOption(">");
  await page.locator(".modal input").last().fill("18");
  await run(page);
  await expect(page.getByText("2/3 Rows × 2 Vars")).toBeVisible();
  await cell(page, 0, 0).click();
  await page.keyboard.press("Control+z");
  await expect(cell(page, 0, 1)).toHaveText("10.00");
  await expect(page.getByText("2/3 Rows × 2 Vars")).toBeVisible();
  await page.keyboard.press("Control+y");
  await expect(cell(page, 0, 1)).toHaveText("15.00");
  await expect(page.getByText("2/3 Rows × 2 Vars")).toBeVisible();
});

test("repeated column names are told apart and the column summary follows edits", async ({ page }) => {
  await openText(page, "cift.csv", "puan,puan\n10,1\n20,2\n30,3\n");
  await expect(page.locator(".toast")).toContainText("Repeated column names were renamed: puan_2");
  await page.locator(".grid-header-row").getByText("puan_2", { exact: true }).click();
  const peek = page.locator(".peek-bar, .quick-peek, [class*=peek]").first();
  await expect(peek).toContainText("2.00");
  await cell(page, 0, 1).click();
  await page.keyboard.type("7");
  await page.keyboard.press("Enter");
  await expect(peek).toContainText("4.00");
});

test("outputs stay unsaved after a data export and are cleared only after asking", async ({ page }) => {
  await page.locator(".toolbar button", { hasText: "t-Test" }).click();
  await run(page);
  await expect(page.locator(".out-card")).toHaveCount(1);
  await page.locator("button.menu-trigger", { hasText: "File" }).click();
  const download = page.waitForEvent("download");
  await page.locator(".drop-btn", { hasText: ".csv" }).last().click();
  await download;
  await expect(page.locator(".toast")).toContainText("use Save Project to keep them");
  await expect(page.getByText("• Unsaved")).toBeVisible();

  await page.getByRole("button", { name: "Clear all outputs" }).click();
  await expect(page.getByRole("dialog")).toContainText("removes the 1 analysis");
  await page.keyboard.press("Escape");
  await expect(page.locator(".out-card")).toHaveCount(1);
  await page.getByRole("button", { name: "Clear all outputs" }).click();
  await page.getByRole("button", { name: "Clear Outputs", exact: true }).click();
  await expect(page.locator(".out-card")).toHaveCount(0);
});

test("Variable View keeps what is typed right after a rename", async ({ page }) => {
  await page.getByRole("button", { name: "Variable View" }).click();
  await page.getByLabel("Name for variable 1", { exact: true }).fill("Police");
  await page.getByLabel(/^Label for/).first().click();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Poliçe numarası", { delay: 40 });
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("Label for Police")).toHaveValue("Poliçe numarası");
  await expect(page.getByLabel("Name for variable 1", { exact: true })).toHaveValue("Police");

  const decimals = page.getByLabel(/^Decimals for/).nth(2);
  await decimals.click();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("4");
  await expect(decimals).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(decimals).toHaveValue("5");

  const codes = page.getByLabel(/^Missing codes for/).nth(2);
  await codes.fill("97-99");
  await page.keyboard.press("Tab");
  await expect(page.locator(".toast")).toContainText("A range is written 97 THRU 99");
  await expect(codes).toHaveValue("");
  await codes.fill("97 thru 99, -1");
  await page.keyboard.press("Tab");
  await expect(codes).toHaveValue("97 thru 99, -1");
});

test("one-sample t needs a test value and remembers it with its variable", async ({ page }) => {
  await openText(page, "notlar.csv", "vize,final\n40,50\n55,60\n70,80\n65,75\n");
  await expect(page.getByText("4 Rows × 2 Vars")).toBeVisible();
  const mu0 = page.getByPlaceholder("Enter the value to test");
  await openTool(page, "One-Sample t");
  await expect(mu0).toHaveValue("");
  await run(page);
  await expect(page.locator(".toast")).toContainText("Enter the test value");
  await page.locator(".modal select").first().selectOption("final");
  await mu0.fill("52.5");
  await run(page);
  await expect(page.locator(".out-card").first()).toContainText("52.5");
  await expect(page.locator(".modal")).toHaveCount(0);
  await openTool(page, "One-Sample t");
  await expect(mu0).toHaveValue("52.5");
  await expect(page.locator(".modal select").first()).toHaveValue("final");
});

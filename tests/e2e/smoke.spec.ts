import { expect, test } from "@playwright/test";

test.describe("SigmaStudio Web WASM Smoke Suite", () => {
  test("boots WASM demo, checks menubar dropdowns, multi-cell selection, stats, Plot Studio, Syntax, Recipes, and export", async ({
    page,
  }) => {
    const pageErrors: Error[] = [];
    page.on("pageerror", (err) => pageErrors.push(err));

    await page.goto("/");

    // 1. WASM Demo boot & 80x12 dataset load
    await expect(page.getByText("80 Rows × 12 Vars")).toBeVisible({ timeout: 25_000 });
    await expect(page.getByText("POL-1001")).toBeVisible();

    // 2. Menubar dropdown visibility & non-clipping check for all 5 menus
    const menubarBox = await page.locator("header.menubar").boundingBox();
    expect(menubarBox).not.toBeNull();
    for (const label of ["File", "Data", "Transform", "Analyze", "Graphs"]) {
      await page.locator("button.menu-trigger", { hasText: label }).click();
      const dropdown = page.locator(".menu-item.open .dropdown");
      await expect(dropdown).toBeVisible();
      const dropBox = await dropdown.boundingBox();
      expect(dropBox).not.toBeNull();
      expect(dropBox!.height).toBeGreaterThan(40);
      expect(dropBox!.y + dropBox!.height).toBeGreaterThan(menubarBox!.y + menubarBox!.height + 10);
    }
    await page.keyboard.press("Escape");

    // 3. Multi-cell selection, Delete clear, and Ctrl+Z undo restore
    const firstCell = page.locator(".grid-row").first().locator(".grid-cell").first();
    await firstCell.click();
    await expect(page.locator("footer.status-bar")).toContainText("R1C1");
    await page.keyboard.press("Shift+ArrowRight");
    await page.keyboard.press("Shift+ArrowDown");
    await expect(page.locator("footer.status-bar")).toContainText("R1C1:R2C2 (2R × 2C)");
    await page.keyboard.press("Delete");
    await expect(firstCell).toHaveText("");
    await page.keyboard.press("Control+z");
    await expect(firstCell).toHaveText("POL-1001");

    // 4. Independent Samples t-Test -> Welch default, APA 7, Effect Sizes 95% CI, ECharts canvas
    await page.locator(".toolbar button", { hasText: "t-Test" }).click();
    await page.locator(".modal-foot button.primary").click();
    await expect(page.locator(".out-card").first()).toContainText("Independent Samples t-Test");
    await expect(page.locator(".out-card").first()).toContainText("Welch");
    await expect(page.locator(".out-card").first()).toContainText("Effect Sizes (95% CI)");
    await expect(page.locator(".out-card").first()).toContainText("Hedges' g");
    await expect(page.locator(".out-card canvas").first()).toBeVisible();

    // 5. One-Way ANOVA -> Both Levene rows + ANOVA Effect Sizes
    await page.locator(".toolbar button", { hasText: "ANOVA" }).click();
    await page.locator(".modal-foot button.primary").click();
    const anovaCard = page.locator(".out-card").first();
    await expect(anovaCard).toContainText("One-Way ANOVA");
    await expect(anovaCard).toContainText("Based on Mean (Classic SPSS)");
    await expect(anovaCard).toContainText("Based on Median (Brown–Forsythe)");
    await expect(anovaCard).toContainText("ANOVA Effect Sizes (95% CI)");
    await expect(anovaCard).toContainText("Omega-squared");

    // 6. Linear Regression with categorical predictor + reference category picker
    await page.locator(".toolbar button", { hasText: "Regression" }).click();
    const availList = page.locator(".transfer-col").first();
    await availList.locator(".transfer-item", { hasText: /^Region$/ }).click();
    await page.locator(".transfer-actions button").first().click();
    await expect(page.getByText("Reference Categories (Dummy Coding)")).toBeVisible();
    await page.locator(".modal-foot button.primary").click();
    const regCard = page.locator(".out-card").first();
    await expect(regCard).toContainText("Linear Regression");
    await expect(regCard).toContainText("Region [");
    await expect(regCard.locator("canvas").first()).toBeVisible();

    // 7. Plot Studio modal -> switch to APA Grayscale and apply
    await regCard.locator("button", { hasText: "Plot Studio" }).first().click();
    await expect(page.locator(".plot-studio-modal")).toBeVisible();
    await page.locator(".plot-theme-pill", { hasText: "APA Grayscale" }).click();
    await page.locator(".plot-studio-modal .modal-foot button.primary").click();
    await expect(regCard.locator(".chart-theme-badge")).toHaveText("APA Grayscale");

    // 8. Syntax Runner & Recipes modal
    await page.locator(".toolbar button", { hasText: "Syntax" }).click();
    await page.locator("textarea.syntax-editor").fill("DESCRIPTIVES Claim_Amount Age");
    await page.locator(".modal-foot button.primary").click();
    await expect(page.locator(".out-card").first()).toContainText("Descriptive Statistics");
    await page.keyboard.press("Escape");

    await page.locator(".toolbar button", { hasText: "Recipes" }).click();
    await expect(page.locator(".recipe-modal")).toBeVisible();
    await page.locator(".recipe-tab", { hasText: "Apply Recipe" }).click();
    await page.keyboard.press("Escape");

    // 9. Export Markdown download + zero uncaught page errors
    const dlPromise = page.waitForEvent("download");
    await page.locator(".out-card").first().locator("button", { hasText: ".md" }).click();
    const dl = await dlPromise;
    expect(dl.suggestedFilename()).toMatch(/\.md$/);

    expect(pageErrors).toEqual([]);
  });
});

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

    // 5. One-Way ANOVA -> SPSS Options (Levene Both, Brown-Forsythe) + Holm, BH FDR, LSD, Duncan, Dunnett
    await page.locator(".toolbar button", { hasText: "ANOVA" }).click();
    await page.locator(".modal-body label", { hasText: /\bHolm\b/ }).click();
    await page.locator(".modal-body label", { hasText: /BH \(FDR\)/ }).click();
    await page.locator(".modal-body label", { hasText: /\bLSD\b/ }).click();
    await page.locator(".modal-body label", { hasText: /\bDuncan\b/ }).click();
    await page.locator(".modal-body label", { hasText: /\bDunnett\b/ }).click();
    await page.locator(".modal-body label", { hasText: /Brown–Forsythe/ }).click();
    await page.locator(".modal-body select").nth(4).selectOption("both");
    await page.locator(".modal-foot button.primary").click();
    const anovaCard = page.locator(".out-card").first();
    await expect(anovaCard).toContainText("One-Way ANOVA");
    await expect(anovaCard).toContainText("Based on Mean");
    await expect(anovaCard).toContainText("Based on Median (Brown–Forsythe)");
    await expect(anovaCard).toContainText("Brown–Forsythe ANOVA");
    await expect(anovaCard).toContainText("ANOVA Effect Sizes (95% CI)");
    await expect(anovaCard).toContainText("Omega-squared");
    await expect(anovaCard).toContainText("Holm–Bonferroni Post-Hoc");
    await expect(anovaCard).toContainText("Benjamini–Hochberg (FDR) Post-Hoc");
    await expect(anovaCard).toContainText("Fisher's LSD Post-Hoc");
    await expect(anovaCard).toContainText("Duncan Homogeneous Subsets");
    await expect(anovaCard).toContainText("Dunnett t Post-Hoc");

    // 6. Linear Regression with categorical predictor + HC3 Robust SE + Q-Q + Cook's D + sample-note
    await page.locator(".toolbar button", { hasText: "Regression" }).click();
    const availList = page.locator(".transfer-col").first();
    await availList.locator(".transfer-item", { hasText: /^Region$/ }).click();
    await page.locator(".transfer-actions button").first().click();
    await expect(page.getByText("Reference Categories (Dummy Coding)")).toBeVisible();
    await page.locator(".modal-body label", { hasText: /HC3 Robust Standard Errors/ }).click();
    await page.locator(".modal-foot button.primary").click();
    const regCard = page.locator(".out-card").filter({ hasText: "Linear Regression" }).first();
    await expect(regCard).toContainText("Linear Regression");
    await expect(regCard).toContainText("Region [");
    await expect(regCard).toContainText("HC3 Heteroskedasticity-Consistent SE");
    await expect(regCard).toContainText("Top Influential Observations");
    await expect(regCard.locator(".sample-note")).toContainText("Sample: N =");
    await expect(regCard.locator("canvas").first()).toBeVisible();

    // 6b. Hierarchical Regression (2 Blocks) -> Delta R2 & Delta F
    await page.locator("button.menu-trigger", { hasText: "Analyze" }).click();
    await page.locator(".menu-item.open .drop-btn", { hasText: /Hierarchical Regression/ }).click();
    await page.locator(".modal-foot button.primary").click();
    const hierCard = page.locator(".out-card").first();
    await expect(hierCard).toContainText("Hierarchical Regression (2 Blocks)");
    await expect(hierCard).toContainText("Model Summary & Block Change");

    // 6c. Power Analysis Wizard (One-Way ANOVA k=3 + Power Curve)
    await page.locator("button.menu-trigger", { hasText: "Analyze" }).click();
    await page.locator(".menu-item.open .drop-btn", { hasText: /Power & Sample Size/ }).click();
    await page.locator(".modal-body select").first().selectOption("one_way_anova");
    await page.locator(".modal-foot button.primary").click();
    const pwCard = page.locator(".out-card").first();
    await expect(pwCard).toContainText("Exact Power & Sample Size Analysis");
    await expect(pwCard).toContainText("One-Way ANOVA");
    await expect(pwCard.locator("canvas").first()).toBeVisible();

    // 6d. Reliability -> Cronbach's alpha + McDonald's omega
    await page.locator("button.menu-trigger", { hasText: "Analyze" }).click();
    await page.locator(".menu-item.open .drop-btn", { hasText: /Reliability \(Cronbach/ }).click();
    await page.locator(".modal-foot button.primary").click();
    const relCard = page.locator(".out-card").first();
    await expect(relCard).toContainText("McDonald's Omega (ω)");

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

    // 9. Export Markdown download
    const dlPromise = page.waitForEvent("download");
    await page.locator(".out-card").first().locator("button", { hasText: ".md" }).click();
    const dl = await dlPromise;
    expect(dl.suggestedFilename()).toMatch(/\.md$/);

    // 10. v0.3.5: Fisher's Exact Test (2x2) + Filter/Split modal-foot clear + Data View right-click menu
    await page.locator("button.menu-trigger", { hasText: "Analyze" }).click();
    await page.locator(".menu-item.open .drop-btn", { hasText: /Fisher's Exact Test/ }).click();
    await page.locator(".modal-body select").nth(1).selectOption("Policy_Type");
    await page.locator(".modal-foot button.primary").click();
    await expect(page.locator(".out-card").first()).toContainText("Fisher's Exact Test (2×2)");

    await page.getByRole("button", { name: "Split", exact: true }).click();
    await page.locator(".modal-body select").first().selectOption("Gender");
    await page.locator(".modal-foot button.primary").click();
    await page.locator("button.menu-trigger", { hasText: "Data" }).click();
    await page.locator(".menu-item.open .drop-btn", { hasText: /Split File/ }).click();
    await expect(page.locator(".modal-foot button", { hasText: "Turn Off Split" })).toBeVisible();
    await page.locator(".modal-foot button", { hasText: "Turn Off Split" }).click();

    await page.locator("button[aria-label='Data View']").click();
    await page.locator(".grid-row").first().locator(".grid-cell").first().click({ button: "right" });
    await expect(page.locator(".context-menu")).toBeVisible();
    await expect(page.locator(".context-menu-item", { hasText: "Insert Cases" })).toBeVisible();
    await page.keyboard.press("Escape");

    expect(pageErrors).toEqual([]);
  });
});

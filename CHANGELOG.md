# Changelog

All notable changes to **SigmaStudio** are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.6] - 2026-12-26

Accuracy and everyday-use release. Statistical corrections were checked against R 4.6.1 and have regression tests.

### Added
- **Several windows:** Open and drag & drop start a new window when data is already loaded, so nothing is overwritten; *File → New Window* opens an empty one. Each window has its own data, undo history and outputs, and shows its file name in the title bar. In the browser demo, Open asks before replacing unsaved data.
- **Copy & paste everywhere:** `Ctrl+C` / `Ctrl+V` act on the whole value of a double-clicked cell and of Variable View fields; click a row number in Variable View to copy a variable's properties.
- **Measurement-level warning** when the dependent variable of a mean- or rank-based test is set to Nominal.
- **Excel worksheets:** a workbook with several sheets asks which one to open (it used to open the first one silently).
- **Missing-value ranges:** `97 THRU 99`, `LO THRU 0` and `90 THRU HI` work next to single codes in Variable View.
- **Output Tree** can be hidden, and result tables scroll inside their card in narrow windows.
- **Charts** show how many rows were used and how many were left out for missing values; boxplots show outliers.
- **Grouping check:** One-Way ANOVA and Kruskal–Wallis point to *Data → Stack Columns* when the grouping variable looks like a column of scores.
- **Logistic regression** warns about perfect separation.

### Changed
- **Clear:** whole rows and variables (selected by their number or name) are removed and their slots become unused again; clearing cells only empties them. Unused rows and variables left at the end by a stray value are released too.
- **Category order:** groups, tables and Split File follow the Turkish alphabet (İzmir before Muğla), and numeric codes their value (2 before 10).
- **One-tailed wording:** proportion, variance and summarized tests state the tested direction in the decision and APA text.
- **Assumption badges:** the generic "Non-normal data?" and "Skewed groups?" suggestions are gone; the warning appears only when a check fails.
- **Linear Mixed Model:** AIC/BIC use, and are labelled with, the estimation method in use (REML or ML).
- Third-party product names were removed from the app and documentation; `.sav` files are supported as before.
- **Dialogs** start with sensible variables from your own data, name a box that was left blank, and run once per click.
- **Unsaved work:** New Blank, sample data and updates ask before replacing or closing it.
- **Long analyses** run beside the window, which stays responsive; a failed calculation gives a message instead of closing the app.
- **New results** scroll into view even when an older one was being read.
- **Chart axes** follow the data instead of always starting at 0.

### Fixed
- **Goodness-of-Fit:** Expected proportions are matched to categories in ascending / A–Z order instead of order of appearance; decimal commas (`0,2; 0,3; 0,5`) are accepted.
- **Kendall's τ-b:** *p*-value uses the tie-corrected variance.
- **Kolmogorov–Smirnov:** *p*-value uses the Lilliefors correction for estimated mean and SD.
- **Two-Way ANOVA:** Type III sums of squares (was Type II); empty factor combinations return a clear error.
- **Probability calculator:** inverse Binomial and Poisson values no longer close the app when the answer is 0 (e.g. Poisson λ = 1, *p* = 0.05).
- **Wilcoxon Signed-Rank:** Equal differences in decimal data are ranked as ties.
- **Varimax:** Kaiser normalization. **K-Means:** multiple reproducible starts, best solution kept.
- **Median CI (Graphical Summary):** exact order-statistic interval with at least the stated coverage.
- **Dunnett:** finer numerical integration (4-decimal agreement with exact values).
- **Confidence levels:** labels show the exact level (97.5%), and logistic-regression odds-ratio and summarized *z*-test intervals follow the chosen α and direction.
- **Factorial DoE:** adjusted R² is no longer reported as 1 for saturated designs. **Cox:** clear message for text covariates.
- **Display:** *p* below .001 reads `< .001`, small coefficients keep 4 significant digits, unavailable values are blank instead of 0, one-tailed tests are reported as such.
- **R code:** generated scripts now reproduce the displayed numbers (direction, confidence level, group order, post-hoc choice, missing values).
- **`.sav` missing values:** ranges such as 97–99 are read and written; they used to be ignored, so the codes counted as real data. Missing codes of text variables are read too.
- **Undo** takes back only the last data change; a filter or split set after it stays on.
- **Repeated column names** get a number (`score`, `score_2`) and a notice; choosing the second one used to analyse the first.
- **Excel dates and times** are read as `2026-12-24` / `14:30` text instead of serial numbers.
- **One-sample *t* and one-variance tests** no longer suggest the sample data's value for your own data; an empty value gives a clear message, and the last variable and value are remembered.
- **Column summary** follows edits, undo and filters.
- **Variable View** keeps what is typed right after a rename, and the Decimals field keeps the focus.
- **Unsaved work:** exporting data no longer marks analyses as saved, and *Clear all outputs* asks first.
- **Import:** Windows-1254 and UTF-16 text files, tab-separated files (`.tsv`, `.tab`, `.txt`), quoted delimiters, and `1.234.567` / `1.250` thousands grouping in decimal-comma columns.
- **Single-value groups** are kept in One-Way ANOVA and Kruskal–Wallis, as in R.
- **Large samples:** chi-square critical values and Tukey / Games–Howell *p*-values are exact for large degrees of freedom.
- **Constant data** reads as undefined instead of a made-up number.
- **Control charts, capability and trend** keep the place of empty cells.
- **Files without a header row** keep their first row as data; extra fields in CSV rows are kept; `NA` in a text column counts as missing.
- **Excel:** numbers next to text cells keep their value, copied cells and exported CSV files open correctly with a decimal comma, and text files named `.xlsx` / `.xls` open as text.
- **`.sav`:** older Turkish files, dates, long text and labels of long codes; a note appears when something does not fit the format.
- **Damaged projects** open with their usable analyses or are refused with a message.
- **Data tools:** Unstack keeps pairs together, transforms keep full precision, Recode `ELSE` and empty targets work, Append keeps labels and missing codes, Compute accepts names with spaces.
- **Residual Q–Q plots** use the same plotting positions as the Q–Q chart.
- **Paste** fills every selected cell: one copied value goes into all of them, and a larger block repeats when it fits.
- **Keyboard:** Enter returns to the sheet after a click on a toolbar button, and AltGr characters start typing in a cell.

## [0.3.5] - 2026-12-14

Data/Variable View parity (active/passive 40-block buffer + right-click context menus), standard `Based on Mean` Levene default, `One-Way ANOVA: Options` (including Brown–Forsythe $F^*$ & Means Plot), 5 new One-Way ANOVA Post-Hoc tests (LSD, Scheffé, Tamhane's T2, Dunnett, Duncan), 2×2 Fisher's Exact Test with Assumption Guard fallback, and Filter/Split modal clear UX.

### Added
- **Data View & Variable View (`dataset.rs`, `DataGridPane.tsx`, `VariableViewPane.tsx`, `App.tsx`):** Blank datasets now open cleanly (`0×0` active) with a 40-row/column dimmed passive buffer that auto-activates only when non-empty values are entered, grows in 40-block increments on `Enter`/navigation, excludes passive space from analyses/exports, and supports right-click context menus (`Cut`, `Copy`, `Paste`, `Clear`, `Insert Cases` / `Insert Variable`) plus `Ctrl+X`.
- **One-Way ANOVA: Options & 5 New Post-Hoc Tests (`compare_means.rs`, `pipeline.rs`, `MeansAnovaDialogs.tsx`):** Added `OneWayAnovaOptions` (Levene method selector `Based on Mean` / `Based on Median` / `Both`, Descriptives, Homogeneity of variance, Welch, Brown–Forsythe robust $F^*$, Means Plot, and Missing Values mode) and 5 new Post-Hocs (**Fisher's LSD**, **Scheffé**, **Tamhane's T2**, **Dunnett** with Control Category & 2-sided / `<` / `>` directions via 2D Gauss–Legendre integration, and **Duncan** Homogeneous Subsets).
- **2×2 Fisher's Exact Test & Guard Fallback (`relationships.rs`, `guards.rs`, `MenuBar.tsx`):** Added exact hypergeometric 2×2 Fisher's Exact Test (two-sided, left-tailed, right-tailed *p*, Odds Ratio, 95% Woolf CI) and wired the sparse 2×2 Chi-Square Assumption Guard card to launch it in one click.
- **Filter & Split Clear UX (`AnalysisDialogModal.tsx`, `dialogState.ts`):** Added one-click **Clear Filter** and **Turn Off Split** buttons directly inside `.modal-foot` when active.
- **Dev Build Cache Lightening (`Cargo.toml`):** Added `[profile.dev]` (`debug = "line-tables-only"`, `[profile.dev.package."*"]` `debug = false`, `opt-level = 1`) to reduce `%LOCALAPPDATA%\sigmastudio-target` disk growth.

### Changed
- **Levene Default (`compare_means.rs`):** Switched Independent Samples t-Test and One-Way ANOVA default Levene variance check to `Based on Mean` (the classic default).
- **Dependency Security Fix (`a2307b8`):** Ships updated `zip` (9.9.0), `rust_xlsxwriter` (0.105.0), and `serde_json` (1.0.157) in `v0.3.5` release binaries.
- **README Cleanup (`README.md`):** Removed the `"Production Unwrap 0"` badge.

## [0.3.4] - 2026-12-10

Exact Power & Sample Size Wizard, Hierarchical Linear Regression & OLS Diagnostics (Cook's Distance, Leverage, Residuals Q-Q, HC3 Robust SE), McDonald's Omega ($\omega$ & $\omega_{\text{std}}$), Holm–Bonferroni & Benjamini–Hochberg (FDR) multiple-testing corrections, automatic Missing-Value Sample Transparency, CI security auditing, and community governance files.

### Added
- **Exact Power & Sample Size Wizard (`stats/quality_ts.rs`, `MultivariateQualityDialogs.tsx`, `EChartBox.tsx`):** Replaced approximate power formulas with exact noncentral $t$, noncentral $F$, noncentral $\chi^2$, and Fisher $z$ distributions across 6 test families (`two_sample_t`, `one_sample_t`, `paired_t`, `one_way_anova`, `correlation`, `chi_square`), supporting solving for **Sample Size ($N$)**, **Statistical Power ($1-\beta$)**, or **Minimum Detectable Effect Size**, complete with interactive **Power Curve** (`dist_curve`), input bounds validation, and R `pwr` / `POWER` command syntax output.
- **Hierarchical Linear Regression & OLS Diagnostics (`stats/relationships.rs`, `MultivariateQualityDialogs.tsx`, `EChartBox.tsx`):** Added sequential block-by-block OLS regression (`Hierarchical Regression`) reporting $\Delta R^2$, $\Delta F$, $p(\Delta F)$, common listwise $N$, and per-block coefficients; added **Residuals Q-Q Plot**, **Leverage ($h_{ii}$)**, **Cook's Distance ($D_i$)** bar chart with $4/n$ threshold & Top Influential Cases table, and **HC3 Heteroskedasticity-Consistent Robust Standard Errors** computed in centered/scaled coordinates with leverage-1 (`1 - h_i <= 1e-10`) `AssumptionGuard` protection.
- **McDonald's Omega (`stats/advanced/multivariate.rs`):** Added single-factor **McDonald's $\omega$** (unstandardized) and **$\omega_{\text{std}}$** (standardized) alongside Cronbach's $\alpha$ in Reliability Analysis, with orthogonal-scale (`ω = 0.0`), constant-item (`"— (N/A: constant item)"`), 2-item (`"— (needs ≥3)"`), Heywood boundary, and mixed-sign `AssumptionGuard` handling.
- **Holm–Bonferroni & Benjamini–Hochberg (FDR) Corrections (`stats/mod.rs`, `compare_means.rs`, `advanced/anova.rs`, `relationships.rs`, `nonparam_prob.rs`):** Added `adjust_p_values` (with `NaN`-safe filtering/preservation) across One-Way ANOVA post-hoc, Repeated Measures ANOVA pairwise comparisons, Kruskal–Wallis Dunn post-hoc, and Correlation Matrices.
- **Missing-Value Sample Transparency (`pipeline.rs`, `OutputViewerPane.tsx`):** Added automatic `sample_note` (`Sample: N = ...`) across analyses, handling Split File subgroup aggregation, Descriptives/Frequencies min–max $N$, One-Way ANOVA / Kruskal–Wallis singleton-group exclusion, raw group matching in Two Variances / Two Proportions, zero-denominator exclusion in Ratio Statistics, and numeric-vs-categorical checks in Logistic Regression.
- **Security & Governance (`SECURITY.md`, `CODE_OF_CONDUCT.md`, `.github/workflows/ci.yml`):** Added `SECURITY.md`, `CODE_OF_CONDUCT.md`, and a `security-audit` CI job running `cargo audit` and `npm audit --package-lock-only --audit-level=moderate`.
- **R Cross-Validation & Regression Suite (`crates/sigma-core/tests/v034_stats.rs`):** Added 11 regression tests verified against R (`pwr`, `sandwich::vcovHC(type="HC3")`, `psych::omega`, `p.adjust`) (**124/124** workspace tests passing).

### Changed
- **Release Asset Cleanup (`.github/workflows/release.yml`):** Replaced per-name macOS duplicate asset loops with a single paginated query, numeric ID validation, and non-fatal delete warning.
- **Chart Palette & Accessibility (`EChartBox.tsx`, `MeansAnovaDialogs.tsx`, `MultivariateQualityDialogs.tsx`):** Made Cook's Distance bars/threshold respect active `themePalette` and APA Grayscale mode, guarded `dist_curve` reference lines with `Number.isFinite`, added `aria-pressed` to Hierarchical block buttons, and updated ANOVA/Kruskal-Wallis hints to list Holm & BH (FDR).

### Fixed
- **Reference Categories Modal Scroll & Clipping (`src/styles.css`, `MultivariateQualityDialogs.tsx`):** Prevented Flexbox `.modal-body` from crushing `.opt-panel` containers (`flex-shrink: 0` + `min-height: 0`) and added `.ref-cat-body` (`max-height: 180px; overflow-y: auto`) so mouse-wheel scrolling works cleanly in Linear, Hierarchical, and Logistic Regression dialogs.
- **Version Consistency (`src/components/RecipeModal.tsx`, `package-lock.json`):** Updated remaining `0.3.3` version strings to `0.3.4`.

## [0.3.3] - 2026-12-10

Statistical depth (exact effect size CIs, desktop-parity One-Way ANOVA Levene table, native categorical predictor dummy coding), Spreadsheet-style multi-cell Data Grid UX & blank desktop startup with unsaved close guard, WASM bundle optimization, ECharts 6.1, Playwright E2E CI, and UI modularization/accessibility.

### Added
- **Exact 95% Effect Size Confidence Intervals (`crates/sigma-core/src/stats/mod.rs`, `compare_means.rs`, `relationships.rs`):** Noncentral $t$ inversion (`noncentral_t_ci`) for One-Sample, Independent-Samples, and Paired-Samples $t$-Test Cohen's $d$/$d_z$ and Hedges' $g$/$g_z$; noncentral $F$ inversion (`noncentral_f_ci` with O(1) Patnaik large-$\lambda$ bound) for One-Way ANOVA $\eta^2$ and $\omega^2$; Fisher $z$ 95% CI for pairwise Pearson correlations (`pearson_r_ci`).
- **One-Way ANOVA Levene Parity (`compare_means.rs`):** Dedicated *Test of Homogeneity of Variances (Levene)* table reporting both *Based on Mean (classic)* and *Based on Median (Brown–Forsythe)* while preserving existing table indices and Assumption Guard robustness.
- **Native Categorical Predictor Dummy Coding (`regression.rs`, `relationships.rs`, `guards.rs`, `pipeline.rs`, `MultivariateQualityDialogs.tsx`):** Automatic one-hot/reference dummy encoding for `Text`, `Nominal`, and `Ordinal` predictors in Linear and Binary Logistic Regression with per-predictor **Reference Category** selection, recipe column remapping, and `info` Assumption Guard summary.
- **Multi-Cell Grid Selection & Spreadsheet-Style Navigation (`dataset.rs`, `DataGridPane.tsx`, `App.tsx`):** Rectangular mouse drag, row/column header & `#` corner selection, `Shift+Arrows`, `Ctrl+Arrows` (`find_edge_cell`), `Ctrl+Shift+Arrows`, `Ctrl+A`, `Ctrl+C`, `Ctrl+V` (sparse-preserving `paste_tsv`), and `Delete`/`Backspace` (`clear_range`) with single-step Undo.
- **Unsaved Changes Close Guard (`App.tsx`, `AppModals.tsx`, `src-tauri/capabilities/default.json`):** `isDirty` tracking with Tauri `onCloseRequested` 3-way modal (*Save & Close* / *Discard & Close* / *Cancel*) on Desktop and `beforeunload` warning on Web.
- **Playwright E2E Smoke Suite (`tests/e2e/smoke.spec.ts`, `.github/workflows/ci.yml`):** Automated browser verification covering WASM boot, menubar non-clipping, multi-cell grid, statistical analyses, Plot Studio, Syntax Runner, Recipes, and exports.

### Changed
- **Blank Desktop Startup (`src-tauri/src/lib.rs`):** Desktop app now opens with a clean 50×8 spreadsheet (`Dataset::new_blank`), while the WASM browser demo keeps the 80-row sample dataset.
- **WASM Size Optimization & Streaming Loader (`Cargo.toml`, `scripts/build-wasm.mjs`, `src/wasmApi.ts`, `.github/workflows/pages.yml`):** Added `[profile.wasm]` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`), optional `wasm-opt -Oz`, Brotli `.wasm.br` pre-compression, streaming download progress banner, and queued sample clicks during boot.
- **UI Modularization & ECharts 6.1 (`src/components/*`, `package.json`):** Split `App.tsx` panes into `MenuBar`, `Toolbar`, `DataGridPane`, `VariableViewPane`, `OutputViewerPane`, and `AppModals`; upgraded `echarts` to `6.1.0`; added ARIA attributes and `:focus-visible` focus rings.
- **R 4.6.1 Cross-Validation (`crates/sigma-core/tests/v033_stats.rs`):** Added 5 regression tests verified against R 4.6.1 (**113/113** workspace tests passing).

### Fixed
- **MenuBar & Split View Keyboard Isolation:** Prevented open menu dropdowns and `.output-layout` text selections in Split View from triggering underlying Data Grid shortcuts (`Arrow*`, `Ctrl+C`, `Ctrl+A`, `Ctrl+V`).
- **Extreme-$F$ Bound & Load Cleanup:** Bounded downward Poisson iteration and large-$\lambda$ evaluation in `noncentral_f_cdf`, wrapped `findEdgeCell` in `safeRun`, and ensured `queuedSampleLabel` clears cleanly in `finally`.

## [0.3.2] - 2026-12-09

Hotfix release restoring menubar dropdown visibility across Desktop and WASM Web Demo.

### Fixed
- **Menubar Dropdown Clipping:** Removed `overflow: hidden` from `.menubar` (`overflow: visible; position: relative; flex-shrink: 0;`) and added `white-space: nowrap` to `.menu-trigger` in `src/styles.css` so `File`, `Data`, `Transform`, `Analyze`, and `Graphs` dropdown menus render cleanly above the toolbar and data grid without clipping.

## [0.3.1] - 2026-12-09

Academic polish, responsive UI refinement, and documentation/showcase refresh.

### Changed
- **APA 7 $p$-Value Formatting (`fmt_p_apa`):** All APA summary sentences across `sigma-core` now format $p$-values per APA 7 (`p < .001`, leading zero omitted such as `p = .042`, `p > .999`), eliminating `p = 0.0000`.
- **Welch's $t$-Test as Default:** Independent Samples $t$-Test (`two_sample_t`) now uses Welch's $t$-test by default instead of Levene-gated Student/Welch switching; Levene's test and Student's $t$-test remain in the table with an explicit *"Assume equal variances (Student's t-test)"* checkbox in the dialog.
- **Responsive Menubar & Toolbar:** Added responsive breakpoints (`1360px`, `1080px`, `860px`) so `Search analyses... Ctrl+K` and toolbar controls fit cleanly without clipping in `1280px` and narrow WASM browser viewports.
- **Code Hygiene:** Removed unused `ln_const` dead code in `studentized_range_sf`.

### Added
- **Categorical Predictor Guard (`check_categorical_predictors`):** Linear and Binary Logistic Regression now emit an Assumption Guard warning whenever `Nominal` or `Ordinal` numeric columns are passed as continuous predictors.
- **Verification (`v031_polish.rs`):** Added 3 regression tests verifying APA 7 $p$-formatting, Welch-default / Student opt-in + legacy JSON deserialization, and Nominal/Ordinal regression guards (**108/108** workspace tests passing).

### Fixed
- **WASM Demo Menu:** Hidden the desktop-only *Check for Updates* menu item, About button, and updater modal when running in browser WASM demo mode.
- **Documentation & Showcase:** Fixed `B<sub>1</sub>–B<sub>95</sub>` rendering and test-count consistency in `README.md` and `VALIDATION.md`, and refreshed `v0.3.1` screenshots and `docs/demo.gif`.

## [0.3.0] - 2026-12-07

Major statistical, visualization, workflow automation, and browser-demo release — adding Data Wrangling, Deterministic Assumption Guard, Plot Studio, `.sigmarecipe` pipelines, a 100% client-side WASM web demo, MANOVA, Linear Mixed Models (HLM), Cox Proportional Hazards, $2^k$ Factorial DoE, Weibull Reliability MLE, and a Mini-Syntax Runner in pure Rust (`sigma-core`).

### Added
- **Data Wrangling Suite:**
  - **Missing Value Pattern Analysis (`missing_value_pattern`):** Case/variable completeness summary, top missingness patterns, and an interactive Missing Matrix heatmap.
  - **Outlier Detection & Handling (`handle_outliers`):** IQR ($1.5\times\text{IQR}$ / $3\times$), Z-Score, and Modified Z-Score (MAD) detection with **Flag**, **Winsorize**, **Set Missing**, and **Filter** actions plus value labels.
  - **Text & Deduplication Utilities:** **Clean Text Columns** (trim, collapse whitespace, case normalization with missing-code preservation), **Split Text Column** (delimiter split with max-parts & collision-safe naming), and **Remove Duplicate Rows** (full or subset key).
- **Deterministic Assumption Guard (`stats/guards.rs` + `AssumptionGuardBanner`):** Automatic non-AI diagnostic checks across parametric, correlation, regression, chi-square, and ANCOVA outputs (normality, variance/sphericity, VIF multicollinearity, expected cell counts, homogeneity of slopes) with **1-click nonparametric or robust fallback actions**.
- **Plot Studio & Publication Exports (`PlotStudioModal`):** Live chart theme editor (*Default*, *APA Grayscale*, *Nature / NPG*, *Colorblind-Safe*, *Minimal Dark*), custom titles/subtitles/axis labels, font & aspect-ratio presets, plus **300 DPI PNG** and script-sanitized **Vector SVG** export.
- **Reproducible Analysis Recipes (`.sigmarecipe`, `pipeline.rs`, `recipe.rs`, `RecipeModal`):** Export dataset-agnostic workflows (transforms, filters, splits, analyses, and chart styles) and apply them to new datasets with automatic column normalization/mapping, derived-column tracking, and atomic rollback on transform errors.
- **100% Client-Side WASM Browser Demo (`crates/sigma-wasm`, `build:web`, `.github/workflows/pages.yml`):** Full statistical core compiled to WebAssembly (`wasm32-unknown-unknown`) for zero-backend GitHub Pages demos alongside updated `docs/demo.gif` and UI screenshots.
- **Advanced Academic & Quality Models:**
  - **One-Way MANOVA:** Pillai's Trace, Wilks' Lambda, Hotelling–Lawley Trace, and Roy's Largest Root with exact/approximated $F$-tests.
  - **Linear Mixed Models / HLM:** Random-intercept models via REML and ML estimation with Intraclass Correlation Coefficient (ICC).
  - **Cox Proportional Hazards Regression:** Breslow tie handling, Hazard Ratios, 95% CIs, Wald/LR tests, and interactive **Forest Plot**.
  - **$2^k$ Factorial Design of Experiments (`doe.rs`):** Replicated OLS effects/ANOVA and unreplicated **Lenth PSE** with standardized-effects **Pareto Chart** (`doe_pareto`).
  - **2-Parameter Weibull Reliability Analysis (`weibull.rs`):** Exact MLE with right censoring, shape ($\beta$), scale ($\eta$), MTTF, and $B_1$–$B_{95}$ reliability percentiles.
  - **Mini-Syntax / Script Runner (`syntax.rs` + `SyntaxModal`):** Batch command-syntax execution with parse validation and atomic dataset rollback on error.
- **Command Palette & Verification:** Expanded searchable Command Palette (`Ctrl+K`) to **77 commands** and expanded the automated Rust verification suite to **105 workspace tests** (`99` `sigma-core` + `6` `sigma-wasm`).

### Changed
- **Internal Architecture Refactor:** Split `crates/sigma-core/src/stats/advanced.rs` into 6 focused modules under `crates/sigma-core/src/stats/advanced/` and split `src/components/AnalysisDialogs.tsx` into 8 modular dialog files under `src/components/dialogs/`.

## [0.2.0] - 2026-12-04

Full quality engineering, ANCOVA, repeated-measures, survival analysis, external file merging, rich PNG-embedded reporting, small-sample exact permutation tests, and signed opt-in in-app updates — built in 100% pure Rust (`sigma-core`) with zero `.unwrap()`/`.expect()` calls.

### Added
- **Signed Opt-In In-App Updater (`tauri-plugin-updater` + `tauri-plugin-process`):** Cryptographically verified GitHub Releases updates via **File → Check for Updates** (zero background network calls; strictly opt-in to preserve offline-first privacy).
- **Embedded High-DPI ECharts PNGs in Word (`.docx`) & HTML Reports:** Print-ready light-mode `pixelRatio: 2` chart snapshots embedded natively into OpenXML `.docx` (`word/media/chart*.png`) and standalone `.html` reports.
- **Data Preparation — Merge / Join External File (`Data → Merge / Join External File`):** Left Join, Inner Join (with automatic collision-safe column suffixes and missing-key isolation), and vertical Append Rows across `.csv`, `.xlsx`, `.sav`, and `.sigma` files with full Undo support.
- **One-Way ANCOVA (`Analyze → One-Way ANCOVA`):** Type III Sum of Squares, Estimated Marginal Means (EMM) with exact covariate-adjusted standard errors & CIs, Homogeneity of Regression Slopes interaction diagnostic, EMM interval plot, and parallel regression lines plot.
- **Attribute Control Charts (`p-Chart` & `u-Chart`):** Variable or constant subgroup sizes ($n_i$), stepped 3σ control limits, Test 1 OOC detection, and Nelson Rule 2 run detection.
- **Gage R&R Study (Crossed ANOVA — AIAG MSA 4th Ed.):** Balanced Two-Way Random-Effects ANOVA with automatic $p > 0.25$ interaction pooling, Variance Components, `%Contribution`, `%Study Var (6×SD)`, optional `%Tolerance`, `ndc`, Components of Variation chart, and Operator × Part Interaction Plot.
- **Process Capability Analysis (`Cp`, `Cpk`, `CPL`, `CPU`, `Pp`, `Ppk`, `PPL`, `PPU`, `Cpm`):** Full AIAG normal capability suite supporting both Individuals ($\overline{MR}/d_2$) and Subgroup ($\bar{R}/d_2$, $n=2\dots10$) within-variation, Observed & Expected Within/Overall PPM out-of-spec rates, exact AIAG `Z.bench = Φ⁻¹(1 − P_total)` (within & overall), and an interactive ECharts Capability Histogram overlaid with Overall & Within Normal curves plus LSL/USL/Target lines.
- **Xbar-R Subgroup Control Charts (SPC):** ASTM E2587 subgroup X-bar and Range (R) control charts ($A_2, D_3, D_4, d_2$ for $n=2\dots10$) with out-of-control point detection.
- **Repeated Measures ANOVA (One-Way Within-Subjects):** Full within-subjects ANOVA with **Greenhouse-Geisser $\hat{\varepsilon}$** sphericity correction, Partial $\eta^2$, Bonferroni-adjusted pairwise paired $t$-tests, and dynamic CI Profile Plot.
- **Kaplan-Meier Survival Analysis & Exact Mantel-Cox Log-Rank Test:** Survival tables with Greenwood SE and dynamic CI, Median Survival, Restricted Mean Survival Time (RMST), multi-group exact Mantel-Cox Log-Rank $\chi^2$ test, and interactive step survival curves with censored-case markers.
- **Likert Reverse Coding (`Transform → Reverse Code`):** Multi-column scale inversion (`(Min + Max) - x`) with 1-click presets (`1–5`, `1–7`, `0–4`, `1–10`), in-place or `REV_<var>` output, full `missing_codes` preservation, automatic `value_labels` key inversion, and atomic rollback on error.
- **Small-Sample Exact Permutation $p$-Values ($n \le 25$):** Exact DP permutation distributions (tie-aware!) for **Mann–Whitney $U$** ($n_1 + n_2 \le 25$) and **Wilcoxon Signed-Rank** ($n_{\text{nonzero}} \le 25$), displayed alongside asymptotic $p$-values.
- **Performance, UX & CI/Release Improvements:** Eliminated redundant double-cloning on dataset mutations in `src-tauri` (50% lower edit/transform allocation overhead), debounced overlapping toast timers, added `Escape` dismissal for modals/menus, added `paths-ignore: ['**.md']` to `ci.yml`, and fixed parallel matrix release drafts via a preliminary single-draft `create-release` job in `release.yml`.
- **Verification Suite Expanded to 59 Automated Rust Tests:** Expanded `crates/sigma-core/tests/v02_features.rs` to 18 tests covering Process Capability, Xbar-R, p/u-Charts, Gage R&R, ANCOVA, Repeated Measures ANOVA, Kaplan-Meier + Log-Rank, Likert Reverse Coding, Merge/Join + Append, DOCX/HTML embedded PNG charts, exact permutation $p$-values, and independent audit regressions.

## [0.1.0] - 2026-12-02

Initial public open-source release of **SigmaStudio Desktop** — a fast, offline statistical workbench built in 100% pure Rust (`sigma-core`) and Tauri v2.

### Added
- **Pure-Rust Statistical Engine (`sigma-core`):** 30+ procedures covering Descriptive Statistics (15 selectable metrics + optional Group By), Frequencies (`Display frequency tables`, Bar/Pie/Histogram, 13 optional metrics), Normality (Shapiro–Wilk AS R94, Anderson–Darling, K–S + Q-Q Plot), Graphical Summary, Ratio Statistics (PRD/COD), Means & Eta ($\eta^2$), One-Sample / Independent (Brown–Forsythe Levene + Student & Welch) / Paired $t$-Tests, One-Way ANOVA (Welch + Tukey HSD, Bonferroni, Games–Howell), Two-Way ANOVA (Type II SS + Interaction Plot), 1/2-Proportions, 1/2-Variances, 6 Summarized Hypothesis Tests, Correlation Matrix (Pearson/Spearman/Kendall + Heatmap), Partial Correlation, Multiple Linear Regression (centered/scaled SVD OLS, VIF, Durbin–Watson, `PRE_`/`RES_` saving), Binary Logistic Regression (IRLS + Odds Ratios), Crosstabs Chi-Square & Cramér's $V$, Goodness-of-Fit, Cronbach's $\alpha$, Factor Analysis / PCA (KMO, Bartlett, Varimax, Scree), K-Means + Silhouette, Nonparametric tests (Mann–Whitney $U$, Wilcoxon, Kruskal–Wallis + Dunn, Friedman, McNemar), Probability Calculator (6 distributions), Power & Sample Size, I-MR Control Charts (SPC $d_2=1.128, D_4=3.267$), and Time Series (Trend, MA, ACF, Forecast).
- **Numerical Stability & Zero-Panic Core:** Welford + Chan–Golub–LeVeque compensated two-pass variance, centered/scaled SVD OLS, full `missing_codes` support across all analyses and transforms, and `0` `.unwrap()` / `.expect()` calls in production Rust code.
- **Mathematical Certification Suite (41 Automated Rust Tests):**
  - 10 official public-domain **NIST StRD** benchmarks (`NumAcc1`–`NumAcc4`, `SiRstv`, `AtmWtAg`, `Norris`, `Pontius`, `Longley`, `Wampler1`) verified to 6–14 significant digits (`tests/nist.rs`).
  - 36 frozen **SciPy & Statsmodels** cross-validation fixtures (`tests/golden.rs`).
  - 12 edge-case, zero-variance, and ReadStat `.sav` interoperability tests (`tests/edge_cases.rs`).
- **Native File Formats & Reporting:** Pure-Rust `.sav` reader/writer (compression modes 0, 1, and ZLIB mode 2/ `.zsav`, UTF-8 labels, value labels, missing codes), Excel `.xlsx`, CSV, 1-click Copy for **APA 7**, TSV tables, R code, and command syntax, plus native Word `.docx` and HTML report export.
- **Reproducible `.sigma` Projects & 1-Click `Re-run All`:** Save full workspace state (data, metadata, Split File, Select Cases, transform log, and Output Viewer analyses) and refresh all outputs in one click.
- **3 Built-in Sample Datasets:** *Insurance Claims & Risk* (80 rows), *Manufacturing Quality (SPC)* (60 batches), and *Clinical Trial (Pre/Post)* (60 patients).
- **Desktop Workbench UX & Security:** Graphite Cobalt Light & Dark themes, Split View (`Data ⇄ Output`), Column Quick Peek with inline sparklines, *Which Test Should I Use?* wizard, Study Hints toggle, windowed scroll-driven IPC for large datasets, full keyboard navigation (`Ctrl+K`, `Ctrl+H`, `Ctrl+Z/Y`, `Ctrl+V`), strict offline Tauri CSP, and `About & Legal` disclaimer modal.
- **Documentation & Automation:** `METHODOLOGY.md`, `VALIDATION.md`, `CONTRIBUTING.md`, GitHub Actions CI (`ubuntu`/`windows`/`macos`) & multi-OS Release workflows with automatic `SHA256SUMS.txt`, and structured Issue templates.

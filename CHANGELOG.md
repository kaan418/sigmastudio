# Changelog

All notable changes to **SigmaStudio** are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-04

Full quality engineering, ANCOVA, repeated-measures, survival analysis, external file merging, rich PNG-embedded reporting, small-sample exact permutation tests, and signed opt-in in-app updates — built in 100% pure Rust (`sigma-core`) with zero `.unwrap()`/`.expect()` calls.

### Added
- **Signed Opt-In In-App Updater (`tauri-plugin-updater` + `tauri-plugin-process`):** Cryptographically verified GitHub Releases updates via **File → Check for Updates** (zero background network calls; strictly opt-in to preserve offline-first privacy).
- **Embedded High-DPI ECharts PNGs in Word (`.docx`) & HTML Reports:** Print-ready light-mode `pixelRatio: 2` chart snapshots embedded natively into OpenXML `.docx` (`word/media/chart*.png`) and standalone `.html` reports.
- **Data Preparation — Merge / Join External File (`Data → Merge / Join External File`):** Left Join, Inner Join (with automatic collision-safe column suffixes and missing-key isolation), and vertical Append Rows across `.csv`, `.xlsx`, `.sav`, and `.sigma` files with full Undo support.
- **One-Way ANCOVA (`Analyze → One-Way ANCOVA`):** Type III Sum of Squares, Estimated Marginal Means (EMM) with exact covariate-adjusted standard errors & CIs, Homogeneity of Regression Slopes interaction diagnostic, EMM interval plot, and parallel regression lines plot.
- **Attribute Control Charts (`p-Chart` & `u-Chart`):** Variable or constant subgroup sizes ($n_i$), stepped 3σ control limits, Test 1 OOC detection, and Nelson Rule 2 run detection.
- **Gage R&R Study (Crossed ANOVA — AIAG MSA 4th Ed.):** Balanced Two-Way Random-Effects ANOVA with automatic $p > 0.25$ interaction pooling, Variance Components, `%Contribution`, `%Study Var (6×SD)`, optional `%Tolerance`, `ndc`, Components of Variation chart, and Operator × Part Interaction Plot.
- **Process Capability Analysis (`Cp`, `Cpk`, `CPL`, `CPU`, `Pp`, `Ppk`, `PPL`, `PPU`, `Cpm`):** Full AIAG/Minitab normal capability suite supporting both Individuals ($\overline{MR}/d_2$) and Subgroup ($\bar{R}/d_2$, $n=2\dots10$) within-variation, Observed & Expected Within/Overall PPM out-of-spec rates, exact AIAG `Z.bench = Φ⁻¹(1 − P_total)` (within & overall), and an interactive ECharts Capability Histogram overlaid with Overall & Within Normal curves plus LSL/USL/Target lines.
- **Xbar-R Subgroup Control Charts (SPC):** Minitab/ASTM E2587 subgroup X-bar and Range (R) control charts ($A_2, D_3, D_4, d_2$ for $n=2\dots10$) with out-of-control point detection.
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
- **Native File Formats & Reporting:** Pure-Rust SPSS `.sav` reader/writer (compression modes 0, 1, and ZLIB mode 2/ `.zsav`, UTF-8 labels, value labels, missing codes), Excel `.xlsx`, CSV, 1-click Copy for **APA 7**, TSV tables, R code, and SPSS syntax, plus native Word `.docx` and HTML report export.
- **Reproducible `.sigma` Projects & 1-Click `Re-run All`:** Save full workspace state (data, metadata, Split File, Select Cases, transform log, and Output Viewer analyses) and refresh all outputs in one click.
- **3 Built-in Sample Datasets:** *Insurance Claims & Risk* (80 rows), *Manufacturing Quality (SPC)* (60 batches), and *Clinical Trial (Pre/Post)* (60 patients).
- **Desktop Workbench UX & Security:** Graphite Cobalt Light & Dark themes, Split View (`Data ⇄ Output`), Column Quick Peek with inline sparklines, *Which Test Should I Use?* wizard, Study Hints toggle, windowed scroll-driven IPC for large datasets, full keyboard navigation (`Ctrl+K`, `Ctrl+H`, `Ctrl+Z/Y`, `Ctrl+V`), strict offline Tauri CSP, and `About & Legal` disclaimer modal.
- **Documentation & Automation:** `METHODOLOGY.md`, `VALIDATION.md`, `CONTRIBUTING.md`, GitHub Actions CI (`ubuntu`/`windows`/`macos`) & multi-OS Release workflows with automatic `SHA256SUMS.txt`, and structured Issue templates.

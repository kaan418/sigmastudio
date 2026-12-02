# Changelog

All notable changes to **SigmaStudio** are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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

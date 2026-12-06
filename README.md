<div align="center">

<img src="src-tauri/icons/128x128.png" width="76" height="76" alt="SigmaStudio Logo" />

# SigmaStudio

**Fast, offline, open-source statistical workbench built in 100% pure Rust & Tauri v2.**

*Inspired by classic academic (SPSS) and quality-engineering (Minitab) workflows — with zero Python/R runtime dependencies, native `.sav` support, NIST StRD validation, and 1-click APA 7 & Word `.docx` reports.*

[![License: MIT](https://img.shields.io/badge/License-MIT-2563EB.svg)](LICENSE)
[![CI](https://github.com/kaan418/sigmastudio/actions/workflows/ci.yml/badge.svg)](https://github.com/kaan418/sigmastudio/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kaan418/sigmastudio?color=2563EB)](https://github.com/kaan418/sigmastudio/releases)
[![NIST StRD](https://img.shields.io/badge/NIST%20StRD-10%2F10%20Certified-10B981.svg)](VALIDATION.md)
[![Tests](https://img.shields.io/badge/Tests-59%2F59%20Passing-10B981.svg)](VALIDATION.md)
[![Zero Panic](https://img.shields.io/badge/Production%20Unwrap-0-0F172A.svg)](METHODOLOGY.md)

</div>

---

<div align="center">
  <img src="docs/demo.gif" alt="SigmaStudio Desktop Walkthrough — Data View, ANOVA, SPC I-MR Control Chart, Dark Mode Regression" width="900" />
</div>

### Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/03-split-view-anova.png" alt="Split View — Data and One-Way ANOVA" width="100%" /><br/>
      <sub><b>Split View (Data ⇄ Output)</b> · Live One-Way ANOVA, APA 7 &amp; Assumption Badges</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/05-spc-imr-control-chart.png" alt="Manufacturing Quality SPC I-MR Control Chart" width="100%" /><br/>
      <sub><b>Quality Control (SPC)</b> · I-MR Control Chart with 3σ UCL/LCL &amp; out-of-control flags</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/04-output-anova-boxplot.png" alt="Output Viewer with Post-Hoc Tables and Boxplot" width="100%" /><br/>
      <sub><b>Output Viewer</b> · 1-Click <code>Re-run All</code>, Post-Hoc Tables &amp; Interactive Boxplot</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/06-dark-mode-regression.png" alt="Dark Graphite Cobalt Mode — SVD Linear Regression" width="100%" /><br/>
      <sub><b>Dark Graphite Cobalt</b> · Centered/Scaled SVD Regression, VIF &amp; Residuals</sub>
    </td>
  </tr>
</table>

## Why SigmaStudio?

Traditional statistical desktop suites are either expensive, proprietary, or ship multi-gigabyte runtimes just to run a $t$-test or control chart. **SigmaStudio** compiles the entire statistical engine (`sigma-core`), pure-Rust SPSS `.sav` reader/writer, Excel/CSV I/O, and `.docx` report generator into a single native binary.

| Feature | **SigmaStudio** | SPSS | Minitab | JASP / jamovi |
|---|---:|---:|---:|---:|
| **License & Cost** | **MIT (Free & Open Source)** | Proprietary (Paid) | Proprietary (Paid) | GPL / AGPL (Free) |
| **Core Engine** | **100% Pure Rust (`f64`)** | C++ / Java | C++ | R runtime bundled |
| **Installer Size** | **~3.7–5.6 MB** (Windows `.exe`/`.msi`, macOS `.dmg`, Linux `.deb`) | 2+ GB | 1+ GB | 1.5 – 4 GB |
| **Cold Startup Time** | **< 1 second** | 10–25 seconds | 5–15 seconds | 5–12 seconds |
| **Academic + Quality (SPC)** | **Both (35+ tests, SPC/Capability, Survival, RM-ANOVA)** | Academic focus | Quality/SPC focus | Academic focus |
| **Native `.sav` Read & Write** | **Pure Rust (Modes 0, 1, 2/ZLIB)** | Native | Import only | Read only (ReadStat) |
| **Reproducible `.sigma` + Re-run All** | **Yes (1-click refresh all outputs)** | Syntax scripts | Project file | Yes |
| **Offline & Privacy** | **100% Offline · Strict CSP · Zero Telemetry** | License server | License server | Offline |

---

## Highlights

- **35+ Statistical Procedures (Pure Rust):**
  - **Descriptive & Exploration:** Descriptives (15 selectable metrics + Group By), Frequencies (`Display frequency tables`, Bar/Pie/Histogram, 13 optional stats), Normality (Shapiro–Wilk AS R94, Anderson–Darling, K–S + Q-Q Plot), Minitab Graphical Summary, Ratio Statistics (PRD/COD), Means & Eta ($\eta^2$).
  - **Compare Means, Proportions & Variances:** One-Sample $t$, Independent Samples $t$ (Brown–Forsythe Levene + Student & Welch), Paired $t$, One-Way ANOVA (Welch + Tukey HSD, Bonferroni, Games–Howell), Two-Way ANOVA (Type II SS + Interaction Plot), **Repeated Measures ANOVA** (Within-Subjects + Greenhouse–Geisser $\varepsilon$ + Bonferroni), 1/2-Proportions, 1/2-Variances, and 6 Minitab Summarized Hypothesis Tests (no raw data needed).
  - **Relationships & Multivariate:** Pearson / Spearman / Kendall Correlation Matrix + Heatmap, Partial Correlation, Multiple Linear Regression (centered/scaled SVD OLS, VIF, Durbin–Watson, `PRE_`/`RES_` saving), Binary Logistic Regression (IRLS + Odds Ratios), Crosstabs Chi-Square & Cramér's $V$, Goodness-of-Fit, Cronbach's $\alpha$, Factor Analysis / PCA (KMO, Bartlett, Varimax, Scree), K-Means + Silhouette.
  - **Nonparametric, Quality (SPC), Survival & Time Series:** Mann–Whitney $U$, Wilcoxon Signed-Rank, Kruskal–Wallis $H$ (+ Dunn), Friedman (+ Kendall's $W$), McNemar, Probability Calculator (6 distributions), Power & Sample Size, I-MR & **Xbar-R Control Charts** (ASTM E2587), **Process Capability (`Cp, Cpk, Pp, Ppk, Cpm`, PPM)**, **Kaplan–Meier Survival Analysis (+ Exact Mantel–Cox Log-Rank)**, Time Series (Trend, MA, ACF, Forecast).
- **15 Data & Transform Tools:** Compute Variable (recursive-descent parser with scientific notation & functions), Recode, **Likert Reverse Code** (`1–5`/`1–7`/custom), Sort, Filter / Select Cases, Split File, Standardize (Z-Score), Missing Imputation, Find & Replace (`Ctrl+H`), Remove Duplicates, Clean Empty Rows, Rank Cases, `ln` / `√x`, Stack / Unstack, Aggregate by Group.
- **Built-in First-10-Seconds Experience:** Ships with **3 ready-to-analyze built-in datasets** under **File → Sample Datasets**:
  1. *Insurance Claims & Policy Risk* (80 rows — Regression, ANOVA, Logistic, Crosstabs)
  2. *Manufacturing Quality Control (SPC)* (60 batches — I-MR Control Chart, Pareto, Two-Way ANOVA)
  3. *Clinical Trial (Pre/Post Study)* (60 patients — Paired $t$, Wilcoxon, Friedman, Kruskal–Wallis)
- **Reproducible `.sigma` Projects & 1-Click `Re-run All`:** Save your dataset, value labels, missing codes, Split/Filter state, transform log, and every Output Viewer card into a single `.sigma` file. Edit your data later and click **Re-run All** to refresh every table and chart automatically.
- **Study Mode & Modern UX:** Toggleable Study Hints, *Which Test Should I Use?* wizard, Column Quick Peek with inline sparklines, Split View (`Data ⇄ Output`), full Excel/SPSS keyboard navigation, windowed scroll-driven IPC (handles 100k+ rows smoothly), 1-click Copy for **APA 7**, **TSV tables**, **R code**, and **SPSS syntax**, plus native **Word `.docx`** & **HTML** report export.

---

## Mathematical Validation

SigmaStudio is validated automatically on every build against four independent benchmarks (see [VALIDATION.md](VALIDATION.md) and [METHODOLOGY.md](METHODOLOGY.md)):

1. **10 Official NIST StRD Datasets** (`NumAcc1`–`NumAcc4`, `SiRstv`, `AtmWtAg`, `Norris`, `Pontius`, `Longley`, `Wampler1`) — matching NIST's 500-digit certified values to **6–14 significant digits** (e.g., `Longley` intercept `-3482258.634596` matches NIST to 13 significant digits via centered/scaled SVD).
2. **36 Frozen SciPy & Statsmodels Reference Fixtures** (`crates/sigma-core/tests/golden.rs`).
3. **12 Edge-Case, Zero-Panic & ReadStat `.sav` Interop Tests** (`crates/sigma-core/tests/edge_cases.rs`), with **0 `.unwrap()`** and **0 `.expect()`** in production Rust code.
4. **v0.2.0 Quality, Repeated-Measures, Survival & Likert Verification Suite** (`crates/sigma-core/tests/v02_features.rs`) cross-checked against SciPy, AIAG, ASTM E2587, and exact Mantel–Cox reference values.

---

## Installation & Verification

Download the latest installer for **Windows** (`.msi` / `.exe`), **macOS** (`.dmg` Apple Silicon & Intel), or **Linux** (`.AppImage` / `.deb`) from the [GitHub Releases](https://github.com/kaan418/sigmastudio/releases) page.

### Unsigned Binary Notice & SHA-256 Verification
SigmaStudio is an independent open-source project without a paid code-signing certificate yet, so OS security prompts may appear on first launch:
- **Verify Integrity:** Every release includes a `SHA256SUMS.txt` file generated directly by GitHub Actions. Verify your installer with `sha256sum` (Linux/macOS) or `Get-FileHash <file> -Algorithm SHA256` (Windows PowerShell).
- **Windows SmartScreen:** Click **More info → Run anyway**.
- **macOS Gatekeeper:** Right-click `SigmaStudio.app` → **Open** (or run `xattr -cr /Applications/SigmaStudio.app`).

---

## Building from Source

### Prerequisites
- [Rust](https://rustup.rs/) (stable toolchain)
- [Node.js](https://nodejs.org/) (v20+)
- Platform Tauri v2 prerequisites ([Tauri docs](https://v2.tauri.app/start/prerequisites/))

### Commands
```bash
# 1. Run all 59 Rust statistical & NIST StRD certification tests (~0.06s)
cargo test -p sigma-core

# 2. Install frontend dependencies and start desktop dev mode
npm ci
npm run tauri dev

# 3. Build optimized production release
npm run tauri build
```

---

## Roadmap

- **v0.2.0 (Current):**
  - Process Capability Analysis ($C_p, C_{pk}, P_p, P_{pk}, C_{pm}$, AIAG $Z_{\text{bench}}$, PPM), Xbar-R Subgroup Control Charts (ASTM E2587), Attribute Control Charts ($p$-chart, $u$-chart), and Crossed Gage R&R ANOVA (AIAG MSA / `ndc`)
  - One-Way ANCOVA (Type III SS, EMMs, Homogeneity of Slopes), Repeated Measures ANOVA (Greenhouse–Geisser $\varepsilon$ + Bonferroni), and Kaplan–Meier Survival Analysis (Greenwood SE, RMST, exact Mantel–Cox Log-Rank)
  - Data Prep: Merge / Join External File (Left/Inner Join & Append Rows) and Likert Scale Reverse Coding
  - Embedded high-DPI ECharts PNGs inside exported `.docx` and `.html` reports
  - Small-sample exact permutation $p$-values for Mann–Whitney $U$ and Wilcoxon Signed-Rank ($n \le 25$)
  - Opt-in in-app **Check for Updates** (`tauri-plugin-updater` with signed GitHub Releases)
- **v0.3.0+:**
  - Advanced SPSS & Minitab models: MANOVA, Mixed Models (HLM), Cox Proportional Hazards, Design of Experiments (DoE), and Reliability / Weibull
  - Browser WASM live demo of `sigma-core` and reproducible mini-syntax runner

---

## License & Legal Disclaimer

Licensed under the [MIT License](LICENSE).

> **Warranty Disclaimer:** This software is provided **"AS IS"**, without warranty of any kind, express or implied. Users are solely responsible for independently verifying statistical results used in critical, commercial, regulatory, financial, or medical decisions.
>
> **Trademarks:** SigmaStudio is an independent open-source project and is not affiliated with, sponsored by, or endorsed by IBM (SPSS) or Minitab, LLC. All third-party product names and trademarks belong to their respective owners.

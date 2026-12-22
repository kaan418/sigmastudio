<div align="center">

<img src="src-tauri/icons/128x128.png" width="76" height="76" alt="SigmaStudio Logo" />

# SigmaStudio

**Fast, offline, open-source statistical workbench built in 100% pure Rust & Tauri v2.**

*Inspired by classic academic (SPSS) and quality-engineering (Minitab) workflows — with zero Python/R runtime dependencies, native `.sav` support, NIST StRD validation, and 1-click APA 7 & Word `.docx` reports.*

[![License: MIT](https://img.shields.io/badge/License-MIT-2563EB.svg)](LICENSE)
[![CI](https://github.com/kaan418/sigmastudio/actions/workflows/ci.yml/badge.svg)](https://github.com/kaan418/sigmastudio/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kaan418/sigmastudio?color=2563EB)](https://github.com/kaan418/sigmastudio/releases)
[![Live WASM Demo](https://img.shields.io/badge/Live%20Demo-Browser%20WASM-10B981.svg)](https://kaan418.github.io/sigmastudio/)
[![NIST StRD](https://img.shields.io/badge/NIST%20StRD-10%2F10%20Certified-10B981.svg)](VALIDATION.md)
[![Tests](https://img.shields.io/badge/Tests-130%2F130%20Passing-10B981.svg)](VALIDATION.md)

</div>

> **Try it in your browser (No Install):** Launch the [**Live SigmaStudio WebAssembly Demo**](https://kaan418.github.io/sigmastudio/) — runs the exact `sigma-core` pure-Rust engine 100% client-side in your browser (`~3.7 MB` raw / `~560 KB` Brotli `.wasm`), with zero server uploads and drag-and-drop support for `.sav`, `.csv`, `.sigma`, and `.sigmarecipe`.

---

<div align="center">
  <img src="docs/demo.gif" alt="SigmaStudio v0.3 Walkthrough — Quick Peek, Assumption Guard, Plot Studio, Reproducible Recipes, Dark Mode SPC I-MR, Split View Regression" width="900" />
</div>

### Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/01-data-quick-peek.png" alt="Data View with Inline Quick Peek Sparkline & Client-Side WASM Mode" width="100%" /><br/>
      <sub><b>Data View &amp; Quick Peek</b> · 1⇄A Value Labels, inline distribution sparklines &amp; browser WASM mode</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/02-assumption-guard.png" alt="Deterministic Assumption Guard & 1-Click Nonparametric Fallback" width="100%" /><br/>
      <sub><b>Assumption Guard</b> · Deterministic Shapiro–Wilk / Levene / VIF checks with 1-click nonparametric fallback</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/03-plot-studio.png" alt="Plot Studio — Publication Chart Editor with Journal Themes & 300 DPI Export" width="100%" /><br/>
      <sub><b>Plot Studio</b> · Journal presets (APA Grayscale, Nature / NPG, Colorblind-Safe), 300 DPI PNG &amp; Vector SVG</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/04-analysis-recipe.png" alt="Reproducible Analysis Recipes (.sigmarecipe) Modal" width="100%" /><br/>
      <sub><b>Analysis Recipes (<code>.sigmarecipe</code>)</b> · Record, share, auto-map columns, and atomically replay pipelines on new datasets</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/05-spc-imr-dark.png" alt="Dark Graphite Cobalt Mode — SPC I-MR Control Chart" width="100%" /><br/>
      <sub><b>Dark Graphite Cobalt · SPC</b> · I-MR Control Chart with 3σ UCL/LCL &amp; out-of-control alerts</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/06-split-view-regression.png" alt="Split View — Data Grid & SVD Linear Regression" width="100%" /><br/>
      <sub><b>Split View (Data ⇄ Output)</b> · Centered/scaled SVD Regression, Durbin–Watson check &amp; APA 7 summary</sub>
    </td>
  </tr>
</table>

## Why SigmaStudio?

Traditional statistical desktop suites are either expensive, proprietary, or ship multi-gigabyte runtimes just to run a $t$-test or control chart. **SigmaStudio** compiles the entire statistical engine (`sigma-core`), pure-Rust SPSS `.sav` reader/writer, Excel/CSV I/O, and `.docx` report generator into a single native binary.

| Feature | **SigmaStudio** | IBM SPSS | Minitab | JASP | jamovi |
|---|---|---|---|---|---|
| **License** | **MIT (Free & OSS)** | Proprietary (Paid) | Proprietary (Paid) | AGPL-3.0 / GPL-2.0 (Free) | AGPL-3.0 (Free) |
| **Core Engine** | **100% Pure Rust (`f64`)** | C++ / Java | C++ | C++ / Bundled R | Bundled R |
| **Download / Disk Footprint** | **~5.6–8.5 MB installer** | 4 GB min. disk | ~1–1.5 GB installer (2 GB disk) | ~1.2–1.5 GB installer (4 GB disk) | ~300–450 MB installer |
| **Client-Side Browser Mode** | **Yes (100% local WASM)** | No | Cloud web app (server-side) | No | Cloud (server-side) |
| **Domain Focus** | **Academic + Quality/SPC** | Academic & Enterprise | Quality/SPC & Industry | Academic + QC module | Academic (R modules) |
| **`.sav` Read & Write** | **Read & Write (Pure Rust)** | Native | No (via CSV/Excel) | Read only | Read & Write |
| **Reproducible Projects** | **`.sigma` + `.sigmarecipe`** | Syntax (`.sps`) | Project file (`.mpx`) | `.jasp` | `.omv` |
| **Offline & Account** | **100% Offline · No account** | Offline after activation | Offline after activation | Offline | Offline (desktop) |

---

## Highlights

- **40+ Statistical Procedures (Pure Rust):**
  - **Descriptive & Exploration:** Descriptives (15 selectable metrics + Group By), Frequencies (`Display frequency tables`, Bar/Pie/Histogram, 13 optional stats), Normality (Shapiro–Wilk AS R94, Anderson–Darling, K–S + Q-Q Plot), Minitab Graphical Summary, Ratio Statistics (PRD/COD), Means & Eta ($\eta^2$).
  - **Compare Means, Proportions & Variances:** One-Sample $t$, Independent Samples $t$ (SPSS Based-on-Mean Levene + Student & Welch), Paired $t$, One-Way ANOVA (SPSS Options: Based-on-Mean/Median Levene, Welch & Brown–Forsythe $F^*$, Means Plot + 10 Post-Hoc tests: Tukey HSD, Bonferroni, Holm–Bonferroni, Benjamini–Hochberg FDR, LSD, Scheffé, Duncan, Dunnett, Games–Howell, Tamhane's T2), Two-Way ANOVA (Type III SS + Interaction Plot), **Repeated Measures ANOVA** (Within-Subjects + Greenhouse–Geisser $\varepsilon$ + Bonferroni / Holm / BH FDR), **One-Way ANCOVA**, **One-Way MANOVA** (Pillai, Wilks, Hotelling–Lawley, Roy), **Linear Mixed Models / HLM** (REML/ML Random Intercept, ICC, BLUP), 1/2-Proportions, 1/2-Variances, and 6 Minitab Summarized Hypothesis Tests (no raw data needed).
  - **Relationships & Multivariate:** Pearson / Spearman / Kendall Correlation Matrix (+ Holm / BH FDR & Heatmap), Partial Correlation, Multiple Linear Regression (centered/scaled SVD OLS, VIF, Durbin–Watson, Residuals Q-Q, Leverage $h_{ii}$, Cook's Distance $D_i$ chart & influential cases, optional HC3 Robust SE, `PRE_`/`RES_` saving), **Hierarchical Linear Regression** (sequential blocks with $\Delta R^2$, $\Delta F$, $p(\Delta F)$), Binary Logistic Regression (IRLS + Odds Ratios), Crosstabs Chi-Square & Cramér's $V$, **2×2 Fisher's Exact Test** (exact hypergeometric *p* & Odds Ratio + Assumption Guard fallback), Goodness-of-Fit, **Cronbach's $\alpha$ & McDonald's $\omega$ ($\omega$ & $\omega_{\text{std}}$)**, Factor Analysis / PCA (KMO, Bartlett, Varimax, Scree), K-Means + Silhouette.
  - **Nonparametric, Quality (SPC), DoE, Survival & Reliability:** Mann–Whitney $U$, Wilcoxon Signed-Rank, Kruskal–Wallis $H$ (+ Dunn Bonferroni / Holm / BH FDR), Friedman (+ Kendall's $W$), McNemar, Probability Calculator (6 distributions), **Exact Power & Sample Size Wizard** (noncentral $t/F/\chi^2$ & Fisher $z$, solving for $N$, Power, or Minimum Detectable Effect Size + interactive Power Curve), I-MR & **Xbar-R Control Charts** (ASTM E2587), $p$-Chart & $u$-Chart, Crossed Gage R&R, **Process Capability (`Cp, Cpk, Pp, Ppk, Cpm`, PPM)**, **Design of Experiments ($2^k$ Factorial + Lenth PSE + Pareto)**, **Kaplan–Meier Survival (+ Exact Mantel–Cox Log-Rank)**, **Cox Proportional Hazards** (Breslow HR, Harrell's $C$), **Weibull Reliability MLE** (right-censoring, $\beta/\eta$, MTTF, B<sub>1</sub>–B<sub>95</sub>), and Time Series (Trend, MA, ACF, Forecast).
- **20+ Data Wrangling & Transform Tools:** Compute Variable (recursive-descent parser with scientific notation & functions), Recode, **Likert Reverse Code** (`1–5`/`1–7`/custom), **Outlier Handling** (IQR / Z-score / Modified Z MAD: Flag, Remove, Set Missing, Winsorize), **Missing Value Pattern** matrix, **Clean Text** (trim, collapse whitespace, case conversion), **Split Column by Delimiter**, Sort, Filter / Select Cases, Split File, Standardize (Z-Score), Missing Imputation, Find & Replace (`Ctrl+H`), Remove Duplicates, Clean Empty Rows, Rank Cases, `ln` / `√x`, Stack / Unstack, Aggregate by Group, and **Merge / Join External File**.
- **Deterministic Assumption Guard & Sample Transparency (Zero AI):** Automatically checks normality (Shapiro–Wilk), homogeneity of variance (Levene), expected cell counts, multicollinearity (VIF), and ANCOVA slope homogeneity across core tests — surfacing exact test metrics with **1-click nonparametric/robust alternative buttons** plus automatic per-output **Sample Transparency** (`Sample: N = ...`, excluded/missing counts).
- **Plot Studio & Publication Exports:** Live chart theme editor (*APA Grayscale*, *Nature / NPG*, *Colorblind-Safe*, *Minimal Dark*), custom titles/subtitles/axis labels, font & aspect ratio presets, plus **300 DPI PNG** and **Vector SVG** export.
- **Reproducible `.sigma` Projects, `.sigmarecipe` Pipelines & Mini-Syntax Runner:** Save your dataset and every Output Viewer card into `.sigma` with 1-click **Re-run All**, export dataset-agnostic **`.sigmarecipe`** workflows with automatic column normalization/mapping and atomic rollback on error, or execute batch SPSS/Minitab-style commands in the built-in **Syntax / Script Runner**.
- **Study Mode, Command Palette (`Ctrl+K`) & Built-in Samples:** Toggleable Study Hints, *Which Test Should I Use?* wizard, Column Quick Peek with inline sparklines, Split View (`Data ⇄ Output`), **79 searchable commands**, **3 ready-to-analyze built-in datasets** (*Insurance Claims*, *Manufacturing QC*, *Clinical Trial*), full Excel/SPSS keyboard navigation, windowed scroll-driven IPC (100k+ rows), 1-click Copy for **APA 7**, **TSV**, **R code**, and **SPSS syntax**, plus **Word `.docx`** & **HTML** export.

---

## Mathematical Validation

SigmaStudio is validated automatically on every build against five independent benchmarks (see [VALIDATION.md](VALIDATION.md) and [METHODOLOGY.md](METHODOLOGY.md)):

1. **10 Official NIST StRD Datasets** (`NumAcc1`–`NumAcc4`, `SiRstv`, `AtmWtAg`, `Norris`, `Pontius`, `Longley`, `Wampler1`) — matching NIST's 500-digit certified values to **6–14 significant digits** (e.g., `Longley` intercept `-3482258.634596` matches NIST to 13 significant digits via centered/scaled SVD).
2. **36 Frozen SciPy & Statsmodels Reference Fixtures** (`crates/sigma-core/tests/golden.rs`).
3. **12 Edge-Case, Zero-Panic & ReadStat `.sav` Interop Tests** (`crates/sigma-core/tests/edge_cases.rs`), with **0 `.unwrap()`** and **0 `.expect()`** in production Rust code.
4. **v0.2.0 Quality, Repeated-Measures, Survival & Likert Verification Suite** (`crates/sigma-core/tests/v02_features.rs` — 18 tests) cross-checked against SciPy, AIAG, ASTM E2587, and exact Mantel–Cox reference values.
5. **v0.3.x Wrangling, Assumption Guards, Plot Studio, Recipes, Advanced Models, DoE, Weibull, Syntax & Statistical Depth** (`crates/sigma-core/tests/v03_*.rs` — 40 tests, `v031_polish.rs` — 3 tests, `v033_stats.rs` — 5 tests, `v034_stats.rs` — 11 tests, `v035_stats.rs` — 6 tests, `v036_accuracy.rs` — 14 tests, `v036_import.rs` — 13 tests, plus `crates/sigma-wasm` — 6 host tests = **157/157** workspace tests) cross-checked against R (`pwr`, `sandwich::vcovHC(type="HC3")`, `psych::omega`, `p.adjust`, `fisher.test`), Statsmodels, and SciPy.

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
# 1. Run all workspace Rust tests (157/157: NIST StRD, SciPy/R Golden, v0.2/v0.3 & WASM bindings)
cargo test --workspace --locked

# 2. Install frontend dependencies and start desktop dev mode
npm ci
npm run tauri dev

# 3. Build optimized production desktop release OR client-side WASM web demo
npm run tauri build
npm run build:web
```

---

## Roadmap

- **v0.2.0:**
  - Process Capability Analysis ($C_p, C_{pk}, P_p, P_{pk}, C_{pm}$, AIAG $Z_{\text{bench}}$, PPM), Xbar-R Subgroup Control Charts (ASTM E2587), Attribute Control Charts ($p$-chart, $u$-chart), and Crossed Gage R&R ANOVA (AIAG MSA / `ndc`)
  - One-Way ANCOVA (Type III SS, EMMs, Homogeneity of Slopes), Repeated Measures ANOVA (Greenhouse–Geisser $\varepsilon$ + Bonferroni), and Kaplan–Meier Survival Analysis (Greenwood SE, RMST, exact Mantel–Cox Log-Rank)
  - Data Prep: Merge / Join External File (Left/Inner Join & Append Rows) and Likert Scale Reverse Coding
  - Embedded high-DPI ECharts PNGs inside exported `.docx` and `.html` reports
  - Small-sample exact permutation $p$-values for Mann–Whitney $U$ and Wilcoxon Signed-Rank ($n \le 25$)
  - Opt-in in-app **Check for Updates** (`tauri-plugin-updater` with signed GitHub Releases)
- **v0.3.0:**
  - Internal module refactoring (`stats/advanced/` & `components/dialogs/`)
  - Data Wrangling suite (Missing Pattern, Outliers via IQR/Z-Score/MAD, Clean Text, Split Column, Remove Duplicates)
  - Deterministic Assumption Guard + 1-click nonparametric/robust fallback actions
  - Plot Studio (journal themes, custom typography/aspect ratio, 300 DPI PNG & Vector SVG export)
  - Reproducible `.sigmarecipe` pipelines & 100% client-side WASM Browser Demo (`sigma-wasm`)
  - Advanced SPSS & Minitab models: One-Way MANOVA, Linear Mixed Models (HLM), Cox Proportional Hazards, $2^k$ Factorial DoE + Lenth PSE, 2-Parameter Weibull Reliability MLE, and Mini-Syntax / Script Runner
- **v0.3.1:**
  - APA 7 $p$-value formatting (`p < .001`, no leading zero) across all statistical summaries
  - Welch's $t$-test as default for Independent Samples $t$-test (with explicit Student opt-in)
  - Categorical (`Nominal`/`Ordinal`) predictor Assumption Guard warning in linear & logistic regression
  - Responsive menubar/toolbar layout for `1280px` / narrow WASM viewports & desktop-only updater hidden in web demo
- **v0.3.2:**
  - Hotfix restoring menubar dropdown visibility (`File`, `Data`, `Transform`, `Analyze`, `Graphs`) across Desktop and WASM Web Demo
- **v0.3.3:**
  - Exact 95% effect size CIs (noncentral $t$ for Cohen's $d$/$d_z$ & Hedges' $g$/$g_z$, noncentral $F$ for ANOVA $\eta^2$/$\omega^2$, Fisher $z$ for Pearson $r$), SPSS-parity One-Way ANOVA Levene table (Mean + Median/Brown–Forsythe), and native categorical (`Text`/`Nominal`/`Ordinal`) dummy coding with Reference Category selection
  - Blank Desktop startup, Excel/SPSS multi-cell grid selection & keyboard navigation (`Shift`/`Ctrl+Arrow`, `Ctrl+A`/`C`/`V`, `Delete`), and unsaved-changes close guard
  - WASM size optimization (`[profile.wasm]` + Brotli + streaming progress), ECharts `6.1`, Playwright E2E smoke suite in CI, and modularized/accessible UI components
- **v0.3.4:**
  - Exact Power & Sample Size Wizard (noncentral $t/F/\chi^2$ + Fisher $z$, solving for $N$, Power, or Minimum Detectable Effect Size + interactive Power Curve)
  - Hierarchical Linear Regression (block-by-block $\Delta R^2$, $\Delta F$, $p(\Delta F)$) & OLS Diagnostics (Residuals Q-Q, Leverage $h_{ii}$, Cook's Distance $D_i$ chart & influential cases, optional HC3 Robust SE)
  - McDonald's Omega ($\omega$ & $\omega_{\text{std}}$) alongside Cronbach's $\alpha$, plus Holm–Bonferroni & Benjamini–Hochberg (FDR) multiple-testing adjustments across ANOVA, RM-ANOVA, Kruskal–Wallis Dunn, and Correlation
  - Automatic Missing-Value Sample Transparency (`Sample: N = ...`), CI security audit (`cargo-audit`, `npm audit --package-lock-only`), `SECURITY.md`, and `CODE_OF_CONDUCT.md`
- **v0.3.6 (Current):**
  - Accuracy release: Type III two-way ANOVA, tie-corrected Kendall $p$, Lilliefors-corrected K–S, Kaiser-normalized Varimax, multi-start K-Means, category-ordered Goodness-of-Fit proportions
  - Generated R code reproduces the on-screen results; very small $p$-values read `< .001`
  - CSV/TSV import detects tabs and Windows-1254 / UTF-16 files
- **v0.3.5:**
  - SPSS-style Data View & Variable View (`0×0` active blank startup with 40-row/col passive buffer, auto-expansion, right-click `Cut`/`Copy`/`Paste`/`Clear`/`Insert Cases`/`Insert Variable` context menus)
  - SPSS-standard `Based on Mean` Levene default, `One-Way ANOVA: Options` (Levene selector, Descriptives, Homogeneity, Welch, Brown–Forsythe $F^*$, Means Plot, Missing Values), and 5 new Post-Hocs (**LSD**, **Scheffé**, **Tamhane's T2**, **Dunnett**, **Duncan**)
  - Exact 2×2 **Fisher's Exact Test** with 1-click Assumption Guard fallback from sparse 2×2 Chi-Square, plus Filter/Split modal `.modal-foot` clear buttons
- **Next (v0.3.x Packaging):**
  - Winget / Scoop / Homebrew Cask packaging

---

## Community, Security & License

- Contributing guide: [CONTRIBUTING.md](CONTRIBUTING.md)
- Security policy & vulnerability reporting: [SECURITY.md](SECURITY.md)
- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

Licensed under the [MIT License](LICENSE).

> **Warranty Disclaimer:** This software is provided **"AS IS"**, without warranty of any kind, express or implied. Users are solely responsible for independently verifying statistical results used in critical, commercial, regulatory, financial, or medical decisions.
>
> **Trademarks:** SigmaStudio is an independent open-source project and is not affiliated with, sponsored by, or endorsed by IBM (SPSS) or Minitab, LLC. All third-party product names and trademarks belong to their respective owners.

# Mathematical Validation Report

SigmaStudio's statistical core (`sigma-core`) is verified continuously by **158 automated Rust integration tests** (plus **6 WASM host integration tests** in `sigma-wasm` and **1 desktop test** = **165 workspace tests**) spanning five independent verification pillars:

1. **NIST StRD (15-Digit Certified Reference Benchmarks)** — `crates/sigma-core/tests/nist.rs`
2. **SciPy & Statsmodels Cross-Validation (36 Frozen Fixtures)** — `crates/sigma-core/tests/golden.rs`
3. **Edge-Case, Zero-Panic & ReadStat (`.sav`) Interoperability Suite** — `crates/sigma-core/tests/edge_cases.rs` & `tests/golden.rs`
4. **v0.2.0 Quality, ANCOVA, Repeated-Measures, Survival, Merge/Join, Rich Report & Exact Permutation Suite** — `crates/sigma-core/tests/v02_features.rs` (18 tests covering AIAG Process Capability, ASTM E2587 Xbar-R, p-Chart & u-Chart, AIAG Crossed Gage R&R ANOVA, One-Way ANCOVA Type III + EMM, SciPy Repeated Measures ANOVA + Greenhouse-Geisser $\varepsilon$, exact Mantel-Cox Kaplan-Meier Log-Rank, Likert Reverse Coding, Merge/Join + Append, DOCX/HTML embedded PNG charts, small-sample exact permutation $p$-values, and independent audit regressions)
5. **v0.3.x Wrangling, Assumption Guards, Plot Studio, Recipes, Advanced Models, DoE, Weibull, Syntax & Statistical Depth** — `crates/sigma-core/tests/v03_*.rs` (40 tests) + `crates/sigma-core/tests/v031_polish.rs` (3 tests) + `crates/sigma-core/tests/v033_stats.rs` (5 tests) + `crates/sigma-core/tests/v034_stats.rs` (11 tests) + `crates/sigma-core/tests/v035_stats.rs` (6 tests) + `crates/sigma-core/tests/v036_*.rs` (73 tests, R 4.6.1 references) + `crates/sigma-wasm` (6 tests) + `src-tauri` (2 tests)

All tests execute locally in **under a second** via `cargo test -p sigma-core` with zero network access and zero external runtimes.

---

## 1. NIST StRD Certification Benchmarks (`tests/nist.rs` — 10/10 Datasets Passing)

Verbatim public-domain `.dat` files from the **NIST/ITL Statistical Reference Datasets** archive (`crates/sigma-core/tests/nist_data/`) are parsed and verified against NIST's 500-digit-derived, 15-significant-digit certified values:

| Dataset | Category | Difficulty | Certified Parameters Checked | Relative Tolerance | Status |
|---|---|---|---|---|---|
| `NumAcc1` | Univariate | Lower | Sample Mean, Sample SD ($n=3$, offset $10^7$) | $\le 10^{-12}$ | PASS |
| `NumAcc2` | Univariate | Average | Sample Mean, Sample SD ($n=1001$) | $\le 10^{-12}$ | PASS |
| `NumAcc3` | Univariate | Average | Sample Mean, Sample SD ($n=1001$, offset $10^6$) | $\le 10^{-9}$ | PASS |
| `NumAcc4` | Univariate | Higher | Sample Mean, Sample SD ($n=1001$, offset $10^7$) | $\le 10^{-8}$ | PASS |
| `SiRstv` | One-Way ANOVA | Lower | $df, SS_B, SS_W, F, R^2$, Residual SD (5 groups) | $\le 10^{-10}$ | PASS |
| `AtmWtAg` | One-Way ANOVA | Average | $df, F, R^2$, Residual SD (7 constant leading digits) | $\le 10^{-7}$ | PASS |
| `Norris` | Linear Regression | Lower | $\beta_0, \beta_1, \text{SE}(\beta), \text{Res SD}, R^2, F$ | $\le 10^{-10}$ | PASS |
| `Pontius` | Quadratic OLS | Lower | $\beta_0, \beta_1, \beta_2$ ($x$ up to $3\times 10^6$), $\text{Res SD}, R^2, F$ | $\le 10^{-9}$ | PASS |
| `Longley` | Multiple OLS | Higher | All 7 $\beta_j$, all 7 $\text{SE}(\beta_j)$, $\text{Res SD}, R^2, F$ (6 collinear predictors) | $\le 10^{-8}$ | PASS |
| `Wampler1` | Degree-5 Poly OLS | Higher | All 6 $\beta_j = 1.0$, $R^2 = 1.0$, $\text{Res SD} \approx 0$ | $\le 10^{-6}$ | PASS |

### Live Side-by-Side Precision Snapshot (Reproducible via `cargo test --test nist -- --nocapture`)

| Benchmark Statistic | SigmaStudio (`sigma-core` Rust) | Official NIST Certified (500-digit ref) | Matching Digits |
|---|---:|---:|:---:|
| `NumAcc4` Mean ($10^7$ offset) | `10000000.2000000011` | `10000000.2000000000` | **16** |
| `NumAcc4` Sample SD ($10^7$ offset) | `0.1000000006` | `0.1000000000` | **9** |
| `AtmWtAg` ANOVA $F$ (7 leading digits) | `15.9467335417` | `15.9467335678` | **9** |
| `Norris` OLS Slope ($\beta_1$) | `1.0021168180` | `1.0021168180` | **11+** |
| `Longley` OLS Intercept ($\beta_0$, 6 collinear $X$) | `-3482258.634596` | `-3482258.634596` | **13** |
| `Longley` OLS $\beta_6$ (Year) | `1829.15146461` | `1829.15146461` | **12** |
| `Longley` $R^2$ | `0.9954790046` | `0.9954790046` | **10+** |
| `Longley` ANOVA $F$ | `330.28533923` | `330.28533923` | **11** |

---

## 2. SciPy & Statsmodels Cross-Validation (`tests/golden.rs` — 22 Test Functions / 36 Reference Fixtures)

Every statistical procedure in SigmaStudio is cross-checked against frozen reference outputs generated with **Python `scipy.stats` and `statsmodels`**:

- **Descriptive & Exploration:** Descriptives (including custom metric selection & grouped output), Frequencies (counts, valid %, cumulative %, optional stats), Normality (Shapiro–Wilk, Anderson–Darling, K–S), Graphical Summary, Ratio Statistics (PRD/COD), Means & Eta ($\eta^2$).
- **Parametric Hypothesis Tests:** One-Sample $t$, Independent Samples $t$ (Based-on-Mean Levene + Student + Welch), Paired-Samples $t$, One-Way ANOVA (Levene + Welch + Brown–Forsythe $F^*$ + 10 Post-Hoc tests), Two-Way ANOVA (Type III SS), 1/2-Proportions, 1/2-Variances, and 6 Summarized Hypothesis Tests.
- **Relationships & Multivariate:** Pearson / Spearman / Kendall Correlation Matrix, Partial Correlation, Multiple Linear Regression (OLS + VIF + Durbin–Watson + `PRE_`/`RES_`), Binary Logistic Regression (IRLS + Odds Ratios), Crosstabs Chi-Square & Cramér's $V$, Goodness-of-Fit, Cronbach's $\alpha$, Factor Analysis / PCA (KMO, Bartlett, Varimax), K-Means + Silhouette.
- **Nonparametric, Quality & Time Series:** Mann–Whitney $U$, Wilcoxon Signed-Rank, Kruskal–Wallis $H$ (+ Dunn), Friedman (+ Kendall's $W$), McNemar, Probability Calculator (6 distributions), Power & Sample Size, I-MR Control Chart ($d_2=1.128, D_4=3.267$), Time Series Trend/MA/ACF/Forecast.

---

## 3. Edge-Case, Zero-Panic & Interoperability Verification (`tests/edge_cases.rs` — 12 Tests)

- **Zero-Panic Static Audit:** `0` `.unwrap()` and `0` `.expect()` across all production files in `crates/sigma-core/src/` and `src-tauri/src/`.
- **Edge Cases Verified:**
  - Constant/zero-variance columns return clean errors in $t$-tests and ANOVA (never `NaN` or false $H_0$ rejection).
  - User-defined `missing_codes` honored across parametric, nonparametric, correlation, regression, recode, and stack operations.
  - Consistent `Group 1 − Group 2` sign convention across Tukey HSD, Bonferroni, and Games–Howell.
  - APA 7 regression text distinguishes significant vs. non-significant models.
  - Probability Calculator guards invalid probabilities ($p \le 0, p \ge 1, \text{NaN}$) across all 6 distributions.
  - Compute parser handles scientific notation (`1e-5`), standard unary-power precedence (`-2^2 = -4`, `(-2)^2 = 4`, `2^-3 = 0.125`), and errors on unknown functions.
  - Filter `!=` excludes missing and `missing_codes` cells.
  - CSV parser handles `"1,234.56"` thousands separators and preserves mixed text columns without data loss.
- **`.sav` Bidirectional Interoperability:** Verified bidirectionally with `pyreadstat` (ReadStat / R `haven` C engine) including ZLIB-compressed `.zsav` (`compression = 2`), UTF-8 labels, missing value codes, value labels, and 120-column unique short-name generation.

---

## 4. v0.3.x Suite (Wrangling, Guards, Plot Studio, Recipes, Advanced Models, DoE, Weibull, Syntax & Statistical Depth — 65 `sigma-core` + 6 `sigma-wasm` Tests)

- **Data Wrangling (`tests/v03_wrangling.rs` — 8 Tests):** Missing-value pattern matrices, IQR/Z-Score/MAD outlier flagging, winsorizing, missing-setting, filtering, text cleaning, delimiter splitting with collision safety, and key-based deduplication.
- **Deterministic Assumption Guard (`tests/v03_guards.rs` — 8 Tests):** Automated triggers for non-normal One-Sample/$t$/Paired-$t$/ANOVA/RM-ANOVA/Pearson Correlation, regression VIF & residual normality, chi-square expected counts, and ANCOVA slope homogeneity.
- **Plot Studio Export Security (`tests/v03_plot_studio.rs` — 2 Tests):** Base64 PNG validation and Vector SVG script/handler-injection sanitization.
- **Reproducible `.sigmarecipe` Pipelines (`tests/v03_recipe.rs` — 7 Tests):** End-to-end wrangling/filter/split/analysis pipelines, compatibility & derived-column inspection, formula column remapping, derived-column chaining across steps, transform-error abort vs. analysis continuation, chart style persistence, and malformed/oversized recipe rejection.
- **Advanced Multivariate & Survival Models (`tests/v03_advanced_models.rs` — 7 Tests):** Statsmodels cross-validated One-Way MANOVA (multi-group & exact 2-group $F$), REML/ML Linear Mixed Models (HLM + boundary zero), Breslow Cox PH regression, edge-case zero-panic checks, and recipe remapping.
- **DoE, Weibull & Syntax Runner (`tests/v03_stage8b.rs` — 8 Tests):** Statsmodels-matched $2^k$ replicated DoE, exact unreplicated Lenth PSE, SciPy-matched complete & right-censored 2-parameter Weibull MLE, multi-step Syntax Runner execution, UTF-8-safe option parsing & modal template coverage, parse errors with atomic rollback, and recipe remapping.
- **WASM Host Bindings (`crates/sigma-wasm` — 6 Tests):** In-memory CSV/SAV roundtrip, sample ANOVA with Assumption Guard, recipe serialization/apply/rollback, DOCX/HTML report byte generation, syntax execution/rollback, and Excel upload messaging.
- **v0.3.1 Academic & Guard Polish (`tests/v031_polish.rs` — 3 Tests):** APA 7 $p$-value formatting (`p < .001`, no leading zero), Welch's $t$-test default with Student opt-in & legacy JSON compatibility, and Nominal/Ordinal predictor coding checks in linear/logistic regression.
- **v0.3.3 Effect Size CIs, Levene Mean/Median, Dummy Coding & Grid Primitives (`tests/v033_stats.rs` — 5 Tests):** Cross-validated against R 4.6.1 for Cohen's $d$/Hedges' $g$ 95% CIs, Pearson $r$ Fisher-$z$ 95% CI, ANOVA $\eta^2$/$\omega^2$ 95% CIs + both Levene rows, categorical dummy coding with custom reference levels in Linear & Logistic regression, and range copy/clear/sparse-paste/edge-jump grid primitives.
- **v0.3.4 Exact Power, Hierarchical Regression & Diagnostics, McDonald's $\omega$, Holm/FDR & Sample Transparency (`tests/v034_stats.rs` — 11 Tests):** Cross-validated against R (`pwr`, `sandwich::vcovHC(type="HC3")`, `psych::omega`, `p.adjust`) for exact power & sensitivity, Cook's Distance / Leverage / stiff-$X$ HC3 SE / leverage-1 guards, constant-$Y$ & perfect-fit regression, orthogonal/constant-item $\omega$, Holm/BH adjustments, and singleton-group ANOVA sample transparency.
- **v0.3.5 Desktop Parity, Active/Passive Grid, 5 Post-Hocs & Fisher's Exact (`tests/v035_stats.rs` — 6 Tests):** Verified active/passive `0×0` grid auto-activation & OOM bounds, `update_or_create_variable` auto-naming collision safety, `Based on Mean` Levene + Brown–Forsythe $F^*$, LSD/Scheffé/Tamhane's T2/Dunnett/Duncan step-down subsets, Games-Howell constant-group guards, and R-matched 2×2 Fisher's Exact Test with Assumption Guard fallback.
- **v0.3.6 Accuracy, Import & Data Tools (`tests/v036_*.rs` — 73 Tests):** `v036_accuracy.rs` (15) and `v036_fixes.rs` (28) check corrected statistics against R 4.6.1 and undefined or extreme input; `v036_import.rs` (14) covers text encodings, delimiters, header detection and Excel; `v036_data.rs` (6) and `v036_interface.rs` (10) cover missing-value ranges, clearing, category order, wording and warnings.

---

## Reproducing Locally

```bash
cargo test --workspace --locked
```

Expected result: **208 passed; 0 failed** (`200` in `sigma-core`: 3 unit tests, `tests/nist.rs` 7, `tests/golden.rs` 22, `tests/edge_cases.rs` 12, `tests/v02_features.rs` 18, `tests/v03_wrangling.rs` 8, `tests/v03_guards.rs` 8, `tests/v03_plot_studio.rs` 2, `tests/v03_recipe.rs` 7, `tests/v03_advanced_models.rs` 7, `tests/v03_stage8b.rs` 8, `tests/v031_polish.rs` 3, `tests/v033_stats.rs` 5, `tests/v034_stats.rs` 11, `tests/v035_stats.rs` 6, `tests/v036_accuracy.rs` 15, `tests/v036_data.rs` 6, `tests/v036_fixes.rs` 28, `tests/v036_import.rs` 14, `tests/v036_interface.rs` 10; plus `6` host tests in `sigma-wasm` and `2` in `src-tauri`). Plus Playwright Web WASM E2E smoke tests (`npm run test:e2e`).

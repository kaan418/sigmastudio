# Mathematical Validation Report

SigmaStudio's statistical core (`sigma-core`) is verified continuously by **59 automated Rust integration tests** spanning four independent verification pillars:

1. **NIST StRD (15-Digit Certified Reference Benchmarks)** — `crates/sigma-core/tests/nist.rs`
2. **SciPy & Statsmodels Cross-Validation (36 Frozen Fixtures)** — `crates/sigma-core/tests/golden.rs`
3. **Edge-Case, Zero-Panic & ReadStat (`.sav`) Interoperability Suite** — `crates/sigma-core/tests/edge_cases.rs` & `tests/golden.rs`
4. **v0.2.0 Quality, ANCOVA, Repeated-Measures, Survival, Merge/Join, Rich Report & Exact Permutation Suite** — `crates/sigma-core/tests/v02_features.rs` (18 tests covering AIAG Process Capability, ASTM E2587 Xbar-R, p-Chart & u-Chart, AIAG Crossed Gage R&R ANOVA, One-Way ANCOVA Type III + EMM, SciPy Repeated Measures ANOVA + Greenhouse-Geisser $\varepsilon$, exact Mantel-Cox Kaplan-Meier Log-Rank, Likert Reverse Coding, Merge/Join + Append, DOCX/HTML embedded PNG charts, small-sample exact permutation $p$-values, and independent audit regressions)

All tests execute locally in **< 0.15 seconds** via `cargo test -p sigma-core` with zero network access and zero external runtimes.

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

- **Descriptive & Exploration:** Descriptives (including custom metric selection & grouped output), Frequencies (counts, valid %, cumulative %, optional stats), Normality (Shapiro–Wilk, Anderson–Darling, K–S), Minitab Graphical Summary, Ratio Statistics (PRD/COD), Means & Eta ($\eta^2$).
- **Parametric Hypothesis Tests:** One-Sample $t$, Independent Samples $t$ (Brown–Forsythe Levene + Student + Welch), Paired-Samples $t$, One-Way ANOVA (Levene + Welch + Tukey HSD + Bonferroni + Games–Howell), Two-Way ANOVA (Type II SS), 1/2-Proportions, 1/2-Variances, and 6 Minitab Summarized Hypothesis Tests.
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
- **SPSS `.sav` Bidirectional Interoperability:** Verified bidirectionally with `pyreadstat` (ReadStat / R `haven` C engine) including ZLIB-compressed `.zsav` (`compression = 2`), UTF-8 labels, missing value codes, value labels, and 120-column unique short-name generation.

---

## Reproducing Locally

```bash
cargo test -p sigma-core
```

Expected result: **59 passed; 0 failed** (`tests/nist.rs`: 7 tests covering 10 NIST StRD datasets; `tests/golden.rs`: 22 test functions covering 36 SciPy/Statsmodels fixtures; `tests/edge_cases.rs`: 12 edge-case & regression tests; `tests/v02_features.rs`: 18 tests covering Process Capability, Xbar-R, p/u-Charts, Gage R&R, ANCOVA, Repeated Measures ANOVA, Kaplan-Meier + Log-Rank, Likert Reverse Coding, Merge/Join, embedded PNG DOCX/HTML reports, exact permutation $p$-values, and audit regressions).

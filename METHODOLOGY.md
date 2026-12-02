# Statistical Methodology & Numerical Conventions

SigmaStudio's statistical engine (`sigma-core`) is implemented in 100% pure Rust (`f64` IEEE-754 double precision) with zero Python or C runtime dependencies. Because SPSS, Minitab, R, and SciPy occasionally differ in statistical definitions (e.g., quantile interpolation, ANOVA sums of squares, or SPC within-group sigma estimators), this document states the exact formulas and conventions implemented in SigmaStudio.

---

## 1. Numerical Stability & Floating-Point Safeguards

- **Mean (`mean_f64`):** Welford's online recurrence $\bar{x}_k = \bar{x}_{k-1} + (x_k - \bar{x}_{k-1}) / k$.
- **Sample Variance & Standard Deviation (`sample_var_f64`):** Welford mean followed by the **Chan–Golub–LeVeque compensated two-pass estimator** with Bessel's correction ($ddof = 1$):
  $$s^2 = \frac{1}{n - 1}\left[\sum_{i=1}^{n}(x_i - \bar{x})^2 - \frac{1}{n}\left(\sum_{i=1}^{n}(x_i - \bar{x})\right)^2\right]$$
  This prevents catastrophic cancellation on high-offset datasets (verified against NIST `NumAcc1`–`NumAcc4`).
- **Ordinary Least Squares (`ols_fit_core`):** Predictors are **centered and scaled** ($Z_{ij} = (X_{ij} - \bar{X}_j)/s_j$) and solved via **Singular Value Decomposition (SVD)** rather than forming or inverting $X^T X$. Regression coefficients and $\operatorname{diag}((X^T X)^{-1})$ are back-transformed analytically to original coordinates, avoiding squaring the condition number $\kappa(X)$ (verified against NIST `Norris`, `Pontius`, `Longley`, and `Wampler1`).
- **Zero-Panic Discipline:** Production code in `sigma-core` and `src-tauri` contains `0` `.unwrap()` and `0` `.expect()` calls. Constant/zero-variance columns, rank-deficient design matrices, insufficient sample sizes, and out-of-range probabilities return structured user-facing errors.

---

## 2. Descriptive Statistics & Normality

| Statistic | Convention / Formula | Reference Parity |
|---|---|---|
| **Sample SD / Variance** | $ddof = 1$ (denominator $n - 1$) | SPSS, R (`sd`), Minitab, SciPy (`ddof=1`) |
| **Quantiles ($Q_1$, Median, $Q_3$)** | **Hyndman–Fan Type 7** linear interpolation at $p(n - 1)$ | R default (`type = 7`), NumPy/SciPy default |
| **Skewness ($G_1$)** | Unbiased Fisher–Pearson: $\frac{\sqrt{n(n-1)}}{n-2}\cdot \frac{m_3}{m_2^{3/2}}$ ($n \ge 3$) | SPSS, Minitab, SciPy (`bias=False`) |
| **Excess Kurtosis ($G_2$)** | Unbiased Fisher excess: $\frac{n-1}{(n-2)(n-3)}\left[(n+1)\left(\frac{m_4}{m_2^2}-3\right)+6\right]$ ($n \ge 4$) | SPSS, Minitab, SciPy (`bias=False`) |
| **Shapiro–Wilk ($W$)** | Royston's Algorithm **AS R94** ($3 \le n \le 5000$) | R (`shapiro.test`), SciPy (`shapiro`) |
| **Anderson–Darling ($A^2$)** | Step-function $A^2$ with Stephens finite-sample adjustment $A^{*2} = A^2(1 + \frac{0.75}{n} + \frac{2.25}{n^2})$ | Minitab Graphical Summary, `nortest::ad.test` |
| **Kolmogorov–Smirnov** | Two-sided K–S distance $D$ against fitted $\mathcal{N}(\bar{x}, s)$ | Standard empirical CDF comparison |
| **Ratio Statistics** | Median ratio, Price-Related Differential ($\text{PRD} = \bar{r} / (\sum y / \sum x)$), Coefficient of Dispersion ($\text{COD}$) | SPSS `RATIO STATISTICS` |

---

## 3. Comparing Means, Proportions & Variances

- **One-Sample / Paired / Independent t-Tests:** Student's $t$ distribution via `statrs`. Effect sizes report Cohen's $d$ (pooled $s_p$ for independent samples; $d_z = \bar{d}/s_d$ for paired samples). Zero-variance samples return an explicit error rather than `NaN`.
- **Levene's Test of Homogeneity of Variances:** **Brown–Forsythe (median-centered)** formulation $z_{ij} = |x_{ij} - \tilde{x}_i|$, matching `scipy.stats.levene(center='median')` and Minitab's robust default.
- **Welch's t-Test & Welch ANOVA:** Welch–Satterthwaite effective degrees of freedom; Welch ANOVA uses inverse-variance weights $w_i = n_i / s_i^2$.
- **One-Way ANOVA Post-Hoc Comparisons:** All three post-hoc tables report differences consistently as **$\text{Group 1} - \text{Group 2}$**:
  - **Tukey HSD:** Studentized range survival function $P(Q_{k,\nu} > q)$ via numerical quadrature.
  - **Bonferroni:** Pairwise pooled-$t$ $p$-values multiplied by $\binom{k}{2}$, capped at $1.0$.
  - **Games–Howell:** Unequal-variance Welch $df_{ij}$ evaluated against the Studentized range distribution.
- **Two-Way ANOVA:** **Type II Sums of Squares** using treatment-coded design matrices, matching `statsmodels` `anova_lm(typ=2)` and R's `car::Anova(..., type="II")`.
- **1-Proportion / 2-Proportions:** Exact two-sided Binomial test for 1-Proportion; pooled $z$-test for 2-Proportions; $\chi^2$ variance test for 1-Variance; $F$-test + Brown–Forsythe Levene for 2-Variances.

---

## 4. Correlation, Regression & Multivariate Methods

- **Correlations:** Pairwise-complete observations honoring user-defined `missing_codes`. Pearson $r$ (exact $t$-distribution $p$-value), Spearman $\rho$ (Pearson on average-tied ranks matching `scipy.stats.rankdata(method='average')`), and Kendall's $\tau_b$ (tie-adjusted).
- **Partial Correlation:** OLS residualization of $X$ and $Y$ on control variables $Z_1, \dots, Z_m$ with $df = n - 2 - m$.
- **Linear Regression (OLS):** Centered/scaled SVD solver; reports $R, R^2$, Adjusted $R^2$, Residual SE, Durbin–Watson $d$, ANOVA $F$-test, standardized $\beta$, VIF ($1/(1 - R_j^2)$ for $k \ge 2$), and optional `PRE_` / `RES_` column saving.
- **Binary Logistic Regression:** Iteratively Reweighted Least Squares (**IRLS** / Newton–Raphson) with Wald $\chi^2$ tests, Likelihood Ratio $\chi^2$, McFadden pseudo-$R^2$, and $95\%$ CI Odds Ratios $\exp(B)$.
- **Reliability Analysis:** Standardized and unstandardized **Cronbach's $\alpha$**, item-total correlations, and $\alpha$-if-item-deleted.
- **Factor Analysis / PCA:** Correlation matrix eigendecomposition, Kaiser–Meyer–Olkin (**KMO**) sampling adequacy, Bartlett's test of sphericity, Kaiser criterion ($\lambda > 1$), and optional orthogonal **Varimax** rotation.
- **K-Means Clustering:** Deterministic `k-means++` initialization on standardized features with mean Silhouette score.

---

## 5. Nonparametric Tests, Quality Control (SPC) & Time Series

- **Mann–Whitney $U$ / Wilcoxon Signed-Rank / Kruskal–Wallis $H$ / Friedman:** Average ranks for ties with standard tie-correction factors; Kruskal–Wallis includes Dunn Bonferroni-adjusted post-hoc; Friedman reports Kendall's $W$; McNemar reports both exact Binomial and Yates continuity-corrected $\chi^2$.
- **I-MR Control Chart (Minitab SPC Convention):**
  - Moving range $MR_i = |x_i - x_{i-1}|$, average $\overline{MR}$.
  - Within-process standard deviation estimate: $\hat{\sigma}_{\text{within}} = \overline{MR} / d_2$ with **$d_2 = 1.128$** (subgroup size $n = 2$).
  - Individuals chart: $\text{CL} = \bar{x}$, $\text{UCL}/\text{LCL} = \bar{x} \pm 3\hat{\sigma}_{\text{within}}$.
  - Moving Range chart: $\text{CL} = \overline{MR}$, $\text{UCL} = D_4 \cdot \overline{MR}$ with **$D_4 = 3.267$**, $\text{LCL} = 0$.
- **Time Series:** Linear OLS trend, centered/trailing moving average, lag-$k$ autocorrelation function (ACF), and multi-step trend forecast.

---

## 6. Missing Values & File Format Interoperability

- **User-Defined Missing Codes:** Values configured in Variable View (`missing_codes`, e.g., `-99`, `999`) are excluded consistently across all descriptive, parametric, nonparametric, regression, and transform operations.
- **SPSS `.sav` Engine (`sav.rs`):** 100% pure-Rust reader and writer following the open PSPP/SPSS System File specification. Supports uncompressed (`mode 0`), bytecode-compressed (`mode 1`), and **ZLIB-compressed `.zsav` (`mode 2`)** files, UTF-8 safe truncation, long variable names (record 7 subtype 13), variable labels, value labels (records 3/4), measurement levels (subtype 11), and numeric missing value codes.

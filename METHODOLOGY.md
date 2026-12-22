# Statistical Methodology & Numerical Conventions

SigmaStudio's statistical engine (`sigma-core`) is implemented in 100% pure Rust (`f64` IEEE-754 double precision) with zero Python or C runtime dependencies. Because statistics packages (including R and SciPy) occasionally differ in statistical definitions (e.g., quantile interpolation, ANOVA sums of squares, or SPC within-group sigma estimators), this document states the exact formulas and conventions implemented in SigmaStudio.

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
| **Sample SD / Variance** | $ddof = 1$ (denominator $n - 1$) | R (`sd`), SciPy (`ddof=1`), common desktop statistics packages |
| **Quantiles ($Q_1$, Median, $Q_3$)** | **Hyndman–Fan Type 7** linear interpolation at $p(n - 1)$ | R default (`type = 7`), NumPy/SciPy default |
| **Skewness ($G_1$)** | Unbiased Fisher–Pearson: $\frac{\sqrt{n(n-1)}}{n-2}\cdot \frac{m_3}{m_2^{3/2}}$ ($n \ge 3$) | SciPy (`bias=False`), common desktop statistics packages |
| **Excess Kurtosis ($G_2$)** | Unbiased Fisher excess: $\frac{n-1}{(n-2)(n-3)}\left[(n+1)\left(\frac{m_4}{m_2^2}-3\right)+6\right]$ ($n \ge 4$) | SciPy (`bias=False`), common desktop statistics packages |
| **Shapiro–Wilk ($W$)** | Royston's Algorithm **AS R94** ($3 \le n \le 5000$) | R (`shapiro.test`), SciPy (`shapiro`) |
| **Anderson–Darling ($A^2$)** | Step-function $A^2$ with Stephens finite-sample adjustment $A^{*2} = A^2(1 + \frac{0.75}{n} + \frac{2.25}{n^2})$ | `nortest::ad.test`, quality-engineering graphical summaries |
| **Kolmogorov–Smirnov** | Two-sided K–S distance $D$ against fitted $\mathcal{N}(\bar{x}, s)$ with the **Lilliefors** correction (Dallal–Wilkinson / Stephens $p$) | `nortest::lillie.test` |
| **Ratio Statistics** | Median ratio, Price-Related Differential ($\text{PRD} = \bar{r} / (\sum y / \sum x)$), Coefficient of Dispersion ($\text{COD}$) | `RATIO STATISTICS` command convention |

---

## 3. Comparing Means, Proportions & Variances

- **One-Sample / Paired / Independent t-Tests:** Student's $t$ distribution via `statrs`. Effect sizes report Cohen's $d$ (pooled $s_p$ for independent samples; $d_z = \bar{d}/s_d$ for paired samples). Zero-variance samples return an explicit error rather than `NaN`.
- **Levene's Test of Homogeneity of Variances:** **Brown–Forsythe (median-centered)** formulation $z_{ij} = |x_{ij} - \tilde{x}_i|$, matching `scipy.stats.levene(center='median')` and the robust default common in quality-engineering software.
- **Welch's t-Test & Welch ANOVA:** Welch–Satterthwaite effective degrees of freedom; Welch ANOVA uses inverse-variance weights $w_i = n_i / s_i^2$.
- **One-Way ANOVA Post-Hoc Comparisons:** All three post-hoc tables report differences consistently as **$\text{Group 1} - \text{Group 2}$**:
  - **Tukey HSD:** Studentized range survival function $P(Q_{k,\nu} > q)$ via numerical quadrature.
  - **Bonferroni:** Pairwise pooled-$t$ $p$-values multiplied by $\binom{k}{2}$, capped at $1.0$.
  - **Games–Howell:** Unequal-variance Welch $df_{ij}$ evaluated against the Studentized range distribution.
- **Two-Way ANOVA:** **Type III Sums of Squares** using sum-to-zero (effect) coding, matching R's `drop1(aov(..., contrasts = contr.sum), ~ ., test = "F")`. Designs with an empty factor combination return an explicit error.
- **1-Proportion / 2-Proportions:** Exact two-sided Binomial test for 1-Proportion; pooled $z$-test for 2-Proportions; $\chi^2$ variance test for 1-Variance; $F$-test + Brown–Forsythe Levene for 2-Variances.

---

## 4. Correlation, Regression & Multivariate Methods

- **Correlations:** Pairwise-complete observations honoring user-defined `missing_codes`. Pearson $r$ (exact $t$-distribution $p$-value), Spearman $\rho$ (Pearson on average-tied ranks matching `scipy.stats.rankdata(method='average')`), and Kendall's $\tau_b$ (tie-adjusted, $p$ from the tie-corrected normal approximation as in R's `cor.test(..., exact = FALSE)`).
- **Partial Correlation:** OLS residualization of $X$ and $Y$ on control variables $Z_1, \dots, Z_m$ with $df = n - 2 - m$.
- **Linear Regression (OLS):** Centered/scaled SVD solver; reports $R, R^2$, Adjusted $R^2$, Residual SE, Durbin–Watson $d$, ANOVA $F$-test, standardized $\beta$, VIF ($1/(1 - R_j^2)$ for $k \ge 2$), and optional `PRE_` / `RES_` column saving.
- **Binary Logistic Regression:** Iteratively Reweighted Least Squares (**IRLS** / Newton–Raphson) with Wald $\chi^2$ tests, Likelihood Ratio $\chi^2$, McFadden pseudo-$R^2$, and $100(1-\alpha)\%$ Wald CI Odds Ratios $\exp(B)$.
- **Reliability Analysis:** Standardized and unstandardized **Cronbach's $\alpha$**, item-total correlations, and $\alpha$-if-item-deleted.
- **Factor Analysis / PCA:** Correlation matrix eigendecomposition, Kaiser–Meyer–Olkin (**KMO**) sampling adequacy, Bartlett's test of sphericity, Kaiser criterion ($\lambda > 1$), and optional orthogonal **Varimax** rotation with Kaiser normalization.
- **K-Means Clustering:** Lloyd's algorithm on standardized features from a farthest-first start plus up to 99 fixed-seed random starts; the solution with the smallest within-cluster sum of squares is kept (reproducible), with mean Silhouette score.

---

## 5. Nonparametric Tests, Quality Control (SPC) & Time Series

- **Mann–Whitney $U$ / Wilcoxon Signed-Rank / Kruskal–Wallis $H$ / Friedman:** Average ranks for ties with standard tie-correction factors; Kruskal–Wallis includes Dunn Bonferroni-adjusted post-hoc; Friedman reports Kendall's $W$; McNemar reports both exact Binomial and Yates continuity-corrected $\chi^2$.
- **I-MR Control Chart (Standard SPC Convention):**
  - Moving range $MR_i = |x_i - x_{i-1}|$, average $\overline{MR}$.
  - Within-process standard deviation estimate: $\hat{\sigma}_{\text{within}} = \overline{MR} / d_2$ with **$d_2 = 1.128$** (subgroup size $n = 2$).
  - Individuals chart: $\text{CL} = \bar{x}$, $\text{UCL}/\text{LCL} = \bar{x} \pm 3\hat{\sigma}_{\text{within}}$.
  - Moving Range chart: $\text{CL} = \overline{MR}$, $\text{UCL} = D_4 \cdot \overline{MR}$ with **$D_4 = 3.267$**, $\text{LCL} = 0$.
- **Xbar-R Subgroup Control Charts (ASTM E2587):**
  - Consecutive subgroups of size $n \in \{2,\dots,10\}$ using exact ASTM factors $(A_2, D_3, D_4, d_2)$: $\text{UCL}_{\bar{X}} = \overline{\bar{X}} + A_2 \bar{R}$, $\text{LCL}_{\bar{X}} = \overline{\bar{X}} - A_2 \bar{R}$, $\text{UCL}_R = D_4 \bar{R}$, $\text{LCL}_R = D_3 \bar{R}$, $\hat{\sigma}_{\text{within}} = \bar{R} / d_2$. Any trailing remainder $n_{\text{obs}} \bmod n$ is noted in the output caption.
- **Process Capability Analysis (Normal, AIAG Convention):**
  - Potential (within): $C_p = (\text{USL} - \text{LSL})/(6\hat{\sigma}_w)$, $C_{pk} = \min\!\big((\bar{x}-\text{LSL})/(3\hat{\sigma}_w),\ (\text{USL}-\bar{x})/(3\hat{\sigma}_w)\big)$ using $\overline{MR}/d_2$ ($n=1$) or $\bar{R}/d_2$ ($n=2\dots10$).
  - Performance (overall): $P_p, P_{pk}$ using sample SD $s$ ($ddof = 1$).
  - Target index $C_{pm}$ uses the plug-in denominator $6\sqrt{s^2 + (\bar{x} - T)^2}$.
  - Benchmark Z-score follows the AIAG $Z_{\text{bench}} = \Phi^{-1}(1 - P_{\text{total}})$ for both within and overall tail probabilities.
- **Repeated Measures ANOVA (One-Way Within-Subjects):**
  - Cancellation-free residual sum of squares $SS_{\text{err}} = \sum_{i,j}\big((x_{ij} - \bar{x}_{i\cdot}) - (\bar{x}_{\cdot j} - \bar{x}_{\cdot\cdot})\big)^2$, Partial $\eta^2 = SS_{\text{cond}}/(SS_{\text{cond}} + SS_{\text{err}})$, Greenhouse–Geisser $\hat{\varepsilon} = (\operatorname{tr}(C))^2 / \big((k-1)\sum_{a,b} C_{ab}^2\big)$ from the double-centered sample covariance matrix $C$, and Bonferroni-adjusted pairwise paired $t$-tests.
- **Kaplan–Meier Survival Analysis & Log-Rank Test:**
  - Single-pass $O(N \log N)$ product-limit estimator $\hat{S}(t) = \prod_{t_j \le t}(1 - d_j / n_j)$, Greenwood standard error $\text{SE}(\hat{S}(t)) = \hat{S}(t)\sqrt{\sum d_j / (n_j(n_j - d_j))}$, **Median Survival** defined as the earliest event time $t_j$ where $\hat{S}(t_j) \le 0.50$ (`KM` command convention; note that R's `survfit` averages $t_j$ with the next event time when $\hat{S}(t)$ lands identically on $0.50$), Restricted Mean Survival Time (RMST) integrated up to each group's maximum observed time $\tau_g$ (the common desktop-package convention), and multi-group Mantel–Cox Log-Rank $\chi^2 = (O - E)^T V^+ (O - E)$ via SVD pseudoinverse with effective rank degrees of freedom.
- **Time Series:** Linear OLS trend, centered/trailing moving average, lag-$k$ autocorrelation function (ACF), and multi-step trend forecast.

---

## 6. v0.3.0 Advanced Multivariate, Survival, Reliability & DoE Methods

- **One-Way MANOVA (`stats/advanced/manova.rs`):** Computes between-group hypothesis ($H$) and within-group error ($E$) SSCP matrices across $p$ dependent variables and $g$ groups, reporting **Pillai's Trace**, **Wilks' Lambda**, **Hotelling–Lawley Trace**, and **Roy's Largest Root** with exact/Rao $F$ approximations.
- **Linear Mixed Models / HLM (`stats/advanced/mixed.rs`):** Fits random-intercept hierarchical linear models ($y_{ij} = X_{ij}\beta + u_j + \varepsilon_{ij}$, $u_j \sim \mathcal{N}(0, \tau^2)$) via **REML** (default) or **ML**, reporting Intraclass Correlation Coefficient ($\text{ICC} = \hat{\tau}^2 / (\hat{\tau}^2 + \hat{\sigma}^2)$) and fixed/variance components. Because the null hypothesis $\tau^2 = 0$ lies on the parameter-space boundary, the likelihood ratio test uses the **conservative $\chi^2_1$ reference distribution** rather than an asymptotic 50:50 mixture.
- **Cox Proportional Hazards (`stats/advanced/cox.rs`):** Maximizes the partial likelihood using **Breslow tie handling** via damped Newton–Raphson, reporting log-hazard coefficients ($\hat{\beta}$), **Hazard Ratios ($\exp(\hat{\beta})$)** with $95\%$ CIs, Wald/LR tests, and an interactive Forest Plot.
- **$2^k$ Factorial Design of Experiments (`stats/advanced/doe.rs`):** Orthogonal $\pm 1$ coded OLS model with main effects and interactions up to `max_order`. For **unreplicated** designs ($df_{\text{err}} = 0$), significance is evaluated via **Lenth's Pseudo Standard Error** ($\text{PSE} = 1.5 \cdot \operatorname{median}_{|c_j| < 2.5 s_0} |c_j|$, $s_0 = 1.5 \cdot \operatorname{median}_j |c_j|$) and plotted on a standardized-effects Pareto chart.
- **2-Parameter Weibull Reliability (`stats/advanced/weibull.rs`):** Exact **Maximum Likelihood Estimation (MLE)** supporting complete and right-censored failure times ($t_i > 0$), solving the profile score equation for shape $\hat{\beta}$ and closed-form scale $\hat{\eta}$, with MTTF ($\hat{\eta}\,\Gamma(1 + 1/\hat{\beta})$), delta-method $B_1$–$B_{95}$ percentile CIs, and a linearized Weibull probability plot ($\ln(-\ln(1 - F))$ vs. $\ln(t)$).
- **Deterministic Assumption Guard (`stats/guards.rs`):** Non-AI rule-based checks on normality (Shapiro–Wilk), variance/sphericity, VIF multicollinearity, chi-square expected cell counts, and ANCOVA slope homogeneity, offering 1-click nonparametric or robust fallbacks.

---

## 7. Missing Values & File Format Interoperability

- **User-Defined Missing Codes:** Values configured in Variable View (`missing_codes`, e.g., `-99`, `999`) are excluded consistently across all descriptive, parametric, nonparametric, regression, and transform operations.
- **`.sav` Engine (`sav.rs`):** 100% pure-Rust reader and writer following the open PSPP System File specification. Supports uncompressed (`mode 0`), bytecode-compressed (`mode 1`), and **ZLIB-compressed `.zsav` (`mode 2`)** files, UTF-8 safe truncation, long variable names (record 7 subtype 13), variable labels, value labels (records 3/4), measurement levels (subtype 11), and numeric missing value codes.

---

## 8. v0.3.3 Effect Size Confidence Intervals, Levene Mean/Median & Categorical Dummy Coding

- **Exact Noncentral Effect Size CIs (`stats/mod.rs`, `compare_means.rs`):**
  - **Cohen's $d$, $d_z$ and Hedges' $g$, $g_z$:** Exact small-sample bias correction $J(\nu) = \exp(\ln\Gamma(\nu/2) - \frac{1}{2}\ln(\nu/2) - \ln\Gamma((\nu-1)/2))$ and two-sided $95\%$ confidence intervals via inversion of the **noncentral $t$-distribution** CDF (composite numerical integration over $\sqrt{\chi^2_\nu / \nu}$).
  - **ANOVA $\eta^2$ and $\omega^2$:** Exact $95\%$ confidence intervals via inversion of the **noncentral $F$-distribution** CDF (Poisson-weighted regularized incomplete beta series), mapped via $\text{CI} = \lambda / (\lambda + N)$.
  - **Pearson $r$:** Two-sided $95\%$ CI via Fisher's $z$-transformation ($z = \operatorname{atanh}(r)$, $\text{SE} = 1/\sqrt{N - 3}$).
- **One-Way ANOVA Levene Parity (`stats/compare_means.rs`):** Reports both **Based on Mean (classic)** and **Based on Median (Brown–Forsythe)** in the *Test of Homogeneity of Variances (Levene)* table; Assumption Guard continues to use median-centered Levene for robustness on skewed data.
- **Native Categorical Predictor Dummy Coding (`stats/relationships.rs`, `stats/advanced/regression.rs`):** Text, Nominal, and Ordinal predictors in OLS Linear Regression and Binary Logistic Regression are automatically expanded into $0/1$ dummy indicators with user-selectable reference categories (`reference_levels`).

---

## 9. v0.3.4 Exact Power Analysis, Hierarchical Regression & Diagnostics, McDonald's Omega & Multiple-Testing Adjustments

- **Exact Power & Sample Size (`stats/quality_ts.rs`, `stats/mod.rs`):** Solves for sample size $N$, statistical power $1-\beta$, or minimum detectable effect size across `two_sample_t`, `one_sample_t`, `paired_t`, `one_way_anova`, `correlation`, and `chi_square` using exact noncentral $t$, noncentral $F$, noncentral $\chi^2$ (Poisson-weighted series with Patnaik large-$\lambda$ bound), and Fisher $z$ transformations.
- **Hierarchical Regression & OLS Diagnostics (`stats/relationships.rs`):** Fits sequential blocks on the common listwise-complete sample and reports $\Delta R^2$, $\Delta F = \frac{(SS_{\text{res},k-1} - SS_{\text{res},k}) / \Delta p}{SS_{\text{res},k} / df_{\text{res},k}}$, and $p(\Delta F)$ (with `"∞"` / $p = 0$ on exact zero-residual fits). Computes leverage $h_{ii}$, Cook's Distance $D_i = \frac{e_i^2}{p\,\text{MSE}}\frac{h_{ii}}{(1-h_{ii})^2}$, and **HC3** heteroskedasticity-consistent standard errors via centered/scaled $Z$-coordinates with affine back-transformation and leverage-1 (`1 - h_i <= 1e-10`) `AssumptionGuard` protection.
- **McDonald's Omega (`stats/advanced/multivariate.rs`):** Estimates single-factor **McDonald's $\omega$** and **$\omega_{\text{std}}$** via minres/PAF 1-factor extraction from the item correlation/covariance matrix, handling orthogonal scales ($\omega = 0$), constant items (`N/A`), $<3$-item scales, Heywood bounds, and mixed-sign loadings.
- **Multiple-Testing Adjustments (`stats/mod.rs`):** Implements `NaN`-safe **Holm–Bonferroni** step-down and **Benjamini–Hochberg (FDR)** step-up $p$-value adjustments across ANOVA, Repeated Measures ANOVA, Kruskal–Wallis Dunn post-hoc, and Correlation Matrices.

import { Search } from "lucide-react";
import type { DialogKind } from "../types";

const MENU_ORDER = ["file", "data", "transform", "analyze", "graphs"] as const;

interface MenuBarProps {
  openMenu: string | null;
  setOpenMenu: (m: string | null) => void;
  showHints: boolean;
  isWebDemo: boolean;
  onNewBlank: () => void;
  onNewWindow: () => void;
  onOpenFile: () => void;
  onLoadSample: (preset: "insurance" | "qc" | "clinical", label: string) => void;
  onExportData: (ext: "sav" | "xlsx" | "csv") => void;
  onSaveProject: () => void;
  onOpenRecipe: () => void;
  onOpenSyntax: () => void;
  onOpenUpdater: () => void;
  onOpenAbout: () => void;
  onCleanEmptyRows: () => void;
  onAddRows: () => void;
  onOpenAddVar: (isText: boolean) => void;
  onOpenDialog: (kind: DialogKind) => void;
  onOpenPalette: () => void;
}

export function MenuBar({
  openMenu,
  setOpenMenu,
  showHints,
  isWebDemo,
  onNewBlank,
  onNewWindow,
  onOpenFile,
  onLoadSample,
  onExportData,
  onSaveProject,
  onOpenRecipe,
  onOpenSyntax,
  onOpenUpdater,
  onOpenAbout,
  onCleanEmptyRows,
  onAddRows,
  onOpenAddVar,
  onOpenDialog,
  onOpenPalette,
}: MenuBarProps) {
  const hint = (txt: string) => (showHints ? <span className="drop-hint">{txt}</span> : null);

  const handleMenuTriggerKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>, menuId: string) => {
    const idx = MENU_ORDER.indexOf(menuId as (typeof MENU_ORDER)[number]);
    if (e.key === "ArrowRight") {
      e.preventDefault();
      e.stopPropagation();
      const next = MENU_ORDER[(idx + 1) % MENU_ORDER.length];
      setOpenMenu(next);
      document.getElementById(`menu-trigger-${next}`)?.focus();
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      e.stopPropagation();
      const prev = MENU_ORDER[(idx - 1 + MENU_ORDER.length) % MENU_ORDER.length];
      setOpenMenu(prev);
      document.getElementById(`menu-trigger-${prev}`)?.focus();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      setOpenMenu(menuId);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setOpenMenu(null);
    }
  };

  return (
    <header className="menubar">
      <div className="menubar-left" role="menubar" aria-label="Main Menu">
        <span className="brand-title">SigmaStudio</span>

        <div className={`menu-item ${openMenu === "file" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
          <button
            id="menu-trigger-file"
            className="menu-trigger"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={openMenu === "file"}
            onKeyDown={(e) => handleMenuTriggerKeyDown(e, "file")}
            onClick={() => setOpenMenu(openMenu === "file" ? null : "file")}
          >
            File
          </button>
          {openMenu === "file" && (
            <div className="dropdown" role="menu" aria-label="File Menu">
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onNewBlank(); }}><span>New Blank Dataset</span>{hint("Empty grid")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onNewWindow(); }}><span>New Window</span>{hint("Another dataset")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenFile(); }}><span>Open File / Project...</span>{hint(".sigma .sav .xlsx .csv")}</button>
              <div className="drop-sep" />
              <div className="drop-sec">Sample Datasets</div>
              <button className="drop-btn" role="menuitem" onClick={() => onLoadSample("insurance", "Insurance Claims (80 rows)")}><span>Insurance Claims &amp; Risk</span>{hint("80 rows · OLS/ANOVA")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onLoadSample("qc", "Manufacturing QC (60 batches)")}><span>Manufacturing Quality (SPC)</span>{hint("60 rows · I-MR/Pareto")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onLoadSample("clinical", "Clinical Trial (60 patients)")}><span>Clinical Trial (Pre/Post)</span>{hint("60 rows · Paired/Friedman")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onExportData("sav"); }}><span>Export SPSS (.sav)...</span>{hint("With labels")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onExportData("xlsx"); }}><span>Export Excel (.xlsx)...</span>{hint("Workbook")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onExportData("csv"); }}><span>Export CSV (.csv)...</span>{hint("Plain text")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onSaveProject(); }}><span>Save Project (.sigma)...</span>{hint("Data + Analyses")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenRecipe(); }}><span>Analysis Recipes (Save / Apply)...</span>{hint(".sigmarecipe")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenSyntax(); }}><span>Syntax / Script Runner...</span>{hint("CLI / Batch")}</button>
              <div className="drop-sep" />
              {!isWebDemo && (
                <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenUpdater(); }}><span>Check for Updates...</span>{hint("Signed releases")}</button>
              )}
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenAbout(); }}><span>About SigmaStudio &amp; License...</span>{hint("MIT / Legal")}</button>
            </div>
          )}
        </div>

        <div className={`menu-item ${openMenu === "data" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
          <button
            id="menu-trigger-data"
            className="menu-trigger"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={openMenu === "data"}
            onKeyDown={(e) => handleMenuTriggerKeyDown(e, "data")}
            onClick={() => setOpenMenu(openMenu === "data" ? null : "data")}
          >
            Data
          </button>
          {openMenu === "data" && (
            <div className="dropdown" role="menu" aria-label="Data Menu">
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("d_split_file")}><span>Split File...</span>{hint("Group-by all")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("d_select_cases")}><span>Select Cases (Filter)...</span>{hint("Active subset")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("d_merge_external")}><span>Merge / Join External File...</span>{hint("Join / Append")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("missing_pattern")}><span>Missing Value Pattern...</span>{hint("NA map")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_outliers")}><span>Detect / Handle Outliers...</span>{hint("IQR / Z / MAD")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_split_col")}><span>Split Column by Delimiter...</span>{hint("Text → Parts")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_sort")}><span>Sort Cases...</span>{hint("Asc / Desc")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_find_replace")}><span>Find &amp; Replace...</span>{hint("Ctrl+H")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_remove_dups")}><span>Remove Duplicates...</span>{hint("Unique rows")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onCleanEmptyRows(); }}><span>Clean Empty Rows</span>{hint("Trim blanks")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_stack")}><span>Stack Columns...</span>{hint("Wide → Long")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_unstack")}><span>Unstack by Group...</span>{hint("Long → Wide")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_aggregate")}><span>Aggregate by Group...</span>{hint("Group summary")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onAddRows(); }}><span>+10 Empty Rows</span></button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenAddVar(false); }}><span>Add Numeric Variable...</span></button>
              <button className="drop-btn" role="menuitem" onClick={() => { setOpenMenu(null); onOpenAddVar(true); }}><span>Add Text Variable...</span></button>
            </div>
          )}
        </div>

        <div className={`menu-item ${openMenu === "transform" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
          <button
            id="menu-trigger-transform"
            className="menu-trigger"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={openMenu === "transform"}
            onKeyDown={(e) => handleMenuTriggerKeyDown(e, "transform")}
            onClick={() => setOpenMenu(openMenu === "transform" ? null : "transform")}
          >
            Transform
          </button>
          {openMenu === "transform" && (
            <div className="dropdown" role="menu" aria-label="Transform Menu">
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_compute")}><span>Compute Variable...</span>{hint("Formula")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_recode")}><span>Recode into Different...</span>{hint("Range → Group")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_reverse_code")}><span>Reverse Code (Likert)...</span>{hint("1–5 / 1–7 flip")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_rank")}><span>Rank Cases...</span>{hint("RANK_var")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_standardize")}><span>Standardize (Z-Score)...</span>{hint("Z_var")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_ln")}><span>Natural Log (ln)...</span>{hint("LN_var")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_sqrt")}><span>Square Root (√x)...</span>{hint("SQRT_var")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_impute")}><span>Impute Missing Values...</span>{hint("Mean / Median")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("t_clean_text")}><span>Clean Text (Trim / Case)...</span>{hint("Text wrangle")}</button>
            </div>
          )}
        </div>

        <div className={`menu-item ${openMenu === "analyze" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
          <button
            id="menu-trigger-analyze"
            className="menu-trigger"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={openMenu === "analyze"}
            onKeyDown={(e) => handleMenuTriggerKeyDown(e, "analyze")}
            onClick={() => setOpenMenu(openMenu === "analyze" ? null : "analyze")}
          >
            Analyze
          </button>
          {openMenu === "analyze" && (
            <div className="dropdown" style={{ minWidth: 320 }} role="menu" aria-label="Analyze Menu">
              <div className="drop-sec">Descriptive Statistics</div>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("frequencies")}><span>Frequencies...</span>{hint("Counts & %")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("descriptives")}><span>Descriptives...</span>{hint("Mean, SD + Group")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("normality")}><span>Explore &amp; Normality...</span>{hint("Shapiro / AD / Q-Q")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("graphical_summary")}><span>Graphical Summary...</span>{hint("AD + 95% CIs")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("ratio")}><span>Ratio Statistics...</span>{hint("PRD / COD")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("means")}><span>Means &amp; Eta Report...</span>{hint("Subgroups + η²")}</button>

              <div className="drop-sep" />
              <div className="drop-sec">Compare Means &amp; Proportions</div>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("one_sample_t")}><span>One-Sample t-Test...</span>{hint("vs μ₀")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("two_sample_t")}><span>Independent Samples t-Test...</span>{hint("Levene + Welch")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("paired_t")}><span>Paired-Samples t-Test...</span>{hint("Before / After")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("one_way_anova")}><span>One-Way ANOVA...</span>{hint("Welch + Post-Hoc")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("two_way_anova")}><span>Two-Way ANOVA...</span>{hint("Interaction")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("repeated_anova")}><span>Repeated Measures ANOVA...</span>{hint("Within-Subj + GG ε")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("ancova")}><span>One-Way ANCOVA...</span>{hint("Type III + EMM")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("manova")}><span>One-Way MANOVA...</span>{hint("Pillai / Wilks / Roy")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("mixed_model")}><span>Linear Mixed Model (HLM)...</span>{hint("Random Intercept + ICC")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("one_proportion")}><span>1-Proportion Test...</span>{hint("Exact Binomial")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("two_proportions")}><span>2-Proportions Test...</span>{hint("Pooled z")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("one_variance")}><span>1-Variance Test...</span>{hint("vs σ₀")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("two_variances")}><span>2-Variances Test...</span>{hint("F & Levene")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("summarized_test")}><span>Summarized Hypothesis Tests...</span>{hint("No raw data")}</button>

              <div className="drop-sep" />
              <div className="drop-sec">Correlate, Regression &amp; Categorical</div>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("correlation")}><span>Correlation Matrix...</span>{hint("Pearson / Spearman / τ")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("partial_corr")}><span>Partial Correlation...</span>{hint("Control vars")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("regression")}><span>Linear Regression (OLS)...</span>{hint("VIF + Q-Q + Cook + HC3")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("hierarchical_regression")}><span>Hierarchical Regression (Blocks)...</span>{hint("ΔR² + ΔF + HC3")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("logistic")}><span>Binary Logistic Regression...</span>{hint("Odds Ratios + Dummy")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("chisquare")}><span>Crosstabs &amp; Chi-Square...</span>{hint("Cramér's V")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("fisher_exact")}><span>Fisher&apos;s Exact Test (2×2)...</span>{hint("Exact p & OR")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("gof_chisquare")}><span>Chi-Square Goodness-of-Fit...</span>{hint("Observed vs Exp")}</button>

              <div className="drop-sep" />
              <div className="drop-sec">Nonparametric &amp; Probability</div>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("mann_whitney")}><span>Mann-Whitney U...</span>{hint("2 indep. non-norm")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("wilcoxon")}><span>Wilcoxon Signed-Rank...</span>{hint("2 paired non-norm")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("kruskal_wallis")}><span>Kruskal-Wallis H...</span>{hint("3+ groups + Dunn")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("friedman")}><span>Friedman Test...</span>{hint("k repeated")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("mcnemar")}><span>McNemar Test...</span>{hint("2×2 paired")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("probability")}><span>Probability Calculator...</span>{hint("6 distributions")}</button>

              <div className="drop-sep" />
              <div className="drop-sec">Multivariate, Quality &amp; Time Series</div>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("reliability")}><span>Reliability (Cronbach&apos;s α &amp; ω)...</span>{hint("Scale items")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("factor_pca")}><span>Factor Analysis / PCA...</span>{hint("KMO + Varimax")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("kmeans")}><span>K-Means Clustering...</span>{hint("Silhouette")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("power")}><span>Power &amp; Sample Size...</span>{hint("Required N")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("imr_chart")}><span>I-MR Control Chart...</span>{hint("SPC 3σ limits")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("xbar_r_chart")}><span>Xbar-R Control Chart...</span>{hint("Subgroup SPC")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("p_chart")}><span>p-Chart (Proportion Defective)...</span>{hint("Attribute SPC")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("u_chart")}><span>u-Chart (Defects per Unit)...</span>{hint("Poisson SPC")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("gage_rr")}><span>Gage R&amp;R (Crossed ANOVA)...</span>{hint("AIAG MSA / ndc")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("process_capability")}><span>Process Capability (Cp/Cpk)...</span>{hint("Six Sigma PPM")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("kaplan_meier")}><span>Kaplan-Meier Survival...</span>{hint("Log-Rank + S(t)")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("cox_ph")}><span>Cox Proportional Hazards...</span>{hint("Hazard Ratios + C")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("doe_factorial")}><span>Design of Experiments (2^k)...</span>{hint("Pareto + Lenth PSE")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("weibull")}><span>Reliability / Weibull Analysis...</span>{hint("β, η, MTTF, B10")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("time_series")}><span>Time Series &amp; Forecast...</span>{hint("Trend + MA + ACF")}</button>
            </div>
          )}
        </div>

        <div className={`menu-item ${openMenu === "graphs" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
          <button
            id="menu-trigger-graphs"
            className="menu-trigger"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={openMenu === "graphs"}
            onKeyDown={(e) => handleMenuTriggerKeyDown(e, "graphs")}
            onClick={() => setOpenMenu(openMenu === "graphs" ? null : "graphs")}
          >
            Graphs
          </button>
          {openMenu === "graphs" && (
            <div className="dropdown" role="menu" aria-label="Graphs Menu">
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_histogram")}><span>Histogram...</span>{hint("+ Normal curve")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_boxplot")}><span>Boxplot...</span>{hint("Single / Grouped")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_scatter")}><span>Scatter Plot...</span>{hint("+ OLS fit line")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_bar")}><span>Bar Chart...</span>{hint("Counts / Means")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_interval")}><span>Interval Plot...</span>{hint("Mean ± CI")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_dotplot")}><span>Dotplot...</span>{hint("Stacked dots")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_pareto")}><span>Pareto Chart...</span>{hint("80/20 rule")}</button>
              <div className="drop-sep" />
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_pp")}><span>Normal P-P Plot...</span>{hint("Cumulative")}</button>
              <button className="drop-btn" role="menuitem" onClick={() => onOpenDialog("g_qq")}><span>Normal Q-Q Plot...</span>{hint("Quantiles")}</button>
            </div>
          )}
        </div>
      </div>

      <div className="menubar-right">
        {isWebDemo && (
          <div className="wasm-demo-pill" title="Running 100% pure-Rust sigma-core in browser WebAssembly — zero server uploads">
            <span className="wasm-demo-dot" />
            <span>WASM Demo<span className="wasm-demo-sub"> · 100% Client-Side</span></span>
            <a
              href="https://github.com/kaan418/sigmastudio/releases"
              target="_blank"
              rel="noopener noreferrer"
            >
              Desktop App ↗
            </a>
          </div>
        )}
        <button className="search-pill" onClick={onOpenPalette} aria-label="Search analyses (Ctrl+K)">
          <Search size={13} />
          <span className="search-label">Search analyses...</span>
          <span className="kbd">Ctrl+K</span>
        </button>
      </div>
    </header>
  );
}

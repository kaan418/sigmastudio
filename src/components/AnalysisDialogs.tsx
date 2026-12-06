import { useEffect, useState } from "react";
import { api, type ExternalFileInfo } from "../api";
import { TransferBox } from "./TransferBox";
import type { AnalysisResult, DatasetMetaDto, DialogKind, VariableMeta } from "../types";

export interface CatalogItem {
  kind: Exclude<DialogKind, null | "value_labels">;
  category: string;
  label: string;
  keywords: string;
}

export const ANALYSIS_CATALOG: CatalogItem[] = [
  // Data
  { kind: "d_split_file", category: "Data", label: "Split File (Group-by All Analyses)...", keywords: "split file group erkek kadin separate subgroup" },
  { kind: "d_select_cases", category: "Data", label: "Select Cases (Active Non-Destructive Filter)...", keywords: "select cases filter subset where active" },
  { kind: "d_merge_external", category: "Data", label: "Merge / Join External File...", keywords: "merge join left inner append rows external csv xlsx sav combine id key" },
  { kind: "t_sort", category: "Data", label: "Sort Cases...", keywords: "sort order ascending descending rows" },
  { kind: "t_find_replace", category: "Data", label: "Find & Replace (Ctrl+H)...", keywords: "find replace ctrl h search text" },
  { kind: "t_remove_dups", category: "Data", label: "Remove Duplicate Rows...", keywords: "duplicate deduplicate unique rows clean" },
  { kind: "t_stack", category: "Data", label: "Stack Columns...", keywords: "stack combine reshape long" },
  { kind: "t_unstack", category: "Data", label: "Unstack by Group...", keywords: "unstack pivot wide split columns" },
  { kind: "t_aggregate", category: "Data", label: "Aggregate by Group...", keywords: "aggregate summarize group mean sd" },
  // Transform
  { kind: "t_compute", category: "Transform", label: "Compute Variable (Formula)...", keywords: "compute formula expression new column calculate" },
  { kind: "t_recode", category: "Transform", label: "Recode Values / Ranges...", keywords: "recode bin categorize replace map values" },
  { kind: "t_reverse_code", category: "Transform", label: "Reverse Code (Likert Scale)...", keywords: "reverse code likert survey scale flip invert 1-5 1-7" },
  { kind: "t_rank", category: "Transform", label: "Rank Cases (RANK_var)...", keywords: "rank cases order percentile" },
  { kind: "t_standardize", category: "Transform", label: "Standardize (Z-Score)...", keywords: "standardize z score normalize" },
  { kind: "t_ln", category: "Transform", label: "Natural Log Transform (ln)...", keywords: "log ln logarithm transform" },
  { kind: "t_sqrt", category: "Transform", label: "Square Root Transform (√x)...", keywords: "sqrt square root transform" },
  { kind: "t_impute", category: "Transform", label: "Impute Missing Values...", keywords: "missing impute fill mean median clean" },
  // Descriptive
  { kind: "frequencies", category: "Descriptive", label: "Frequencies...", keywords: "freq count percent bar pie categorical" },
  { kind: "descriptives", category: "Descriptive", label: "Descriptives (with optional Group By)...", keywords: "mean sd median iqr skewness kurtosis summary group" },
  { kind: "normality", category: "Descriptive", label: "Normality Tests (Explore)...", keywords: "shapiro wilk anderson darling ks qq plot normal" },
  { kind: "graphical_summary", category: "Descriptive", label: "Graphical Summary...", keywords: "summary histogram boxplot ad ci profile" },
  { kind: "ratio", category: "Descriptive", label: "Ratio Statistics (PRD / COD)...", keywords: "ratio prd cod cov loss ratio actuarial" },
  { kind: "means", category: "Descriptive", label: "Means & Eta Report...", keywords: "means group subgroup eta squared association" },
  // Compare Means & Proportions
  { kind: "one_sample_t", category: "Compare Means", label: "One-Sample t-Test...", keywords: "t test mu0 mean hypothesis cohen d" },
  { kind: "two_sample_t", category: "Compare Means", label: "Independent Samples t-Test...", keywords: "two sample t test levene welch student groups" },
  { kind: "paired_t", category: "Compare Means", label: "Paired-Samples t-Test...", keywords: "paired before after matched t test" },
  { kind: "one_way_anova", category: "Compare Means", label: "One-Way ANOVA + Post-Hoc...", keywords: "anova f test welch tukey bonferroni games howell" },
  { kind: "two_way_anova", category: "Compare Means", label: "Two-Way ANOVA + Interaction...", keywords: "two way anova factorial interaction profile plot" },
  { kind: "repeated_anova", category: "Compare Means", label: "Repeated Measures ANOVA (Within-Subjects)...", keywords: "repeated measures anova within subjects greenhouse geisser sphericity bonferroni" },
  { kind: "ancova", category: "Compare Means", label: "One-Way ANCOVA (Adjusted Means)...", keywords: "ancova covariate adjusted means emm type iii slopes homogeneity" },
  { kind: "one_proportion", category: "Compare Means", label: "1-Proportion Test (Raw Data)...", keywords: "one proportion exact binomial wilson" },
  { kind: "two_proportions", category: "Compare Means", label: "2-Proportions Test (Raw Data)...", keywords: "two proportions z test compare rates" },
  { kind: "one_variance", category: "Compare Means", label: "1-Variance Chi-Square Test (Raw Data)...", keywords: "one variance sigma0 chi square" },
  { kind: "two_variances", category: "Compare Means", label: "Test for Two Variances (F / Levene)...", keywords: "variance f test levene equal variances spread" },
  { kind: "summarized_test", category: "Compare Means", label: "Summarized Hypothesis Tests...", keywords: "summarized z test proportion variance calculator" },
  // Model & Advanced
  { kind: "correlation", category: "Model & Advanced", label: "Correlation Matrix...", keywords: "pearson spearman kendall heatmap r rho tau" },
  { kind: "partial_corr", category: "Model & Advanced", label: "Partial Correlation...", keywords: "partial control confound correlation" },
  { kind: "regression", category: "Model & Advanced", label: "Linear Regression (OLS)...", keywords: "ols regression vif durbin watson residuals fitted pre res" },
  { kind: "logistic", category: "Model & Advanced", label: "Binary Logistic Regression...", keywords: "logistic logit odds ratio exp b wald classification" },
  { kind: "chisquare", category: "Model & Advanced", label: "Crosstabs & Chi-Square...", keywords: "crosstab chi square cramer v independence contingency" },
  { kind: "gof_chisquare", category: "Model & Advanced", label: "Chi-Square Goodness-of-Fit...", keywords: "goodness of fit expected observed proportions" },
  { kind: "reliability", category: "Model & Advanced", label: "Reliability (Cronbach's Alpha)...", keywords: "cronbach alpha scale reliability internal consistency item" },
  { kind: "factor_pca", category: "Model & Advanced", label: "Factor Analysis / PCA (+ Varimax)...", keywords: "pca factor analysis kmo bartlett varimax scree eigenvalue" },
  { kind: "kmeans", category: "Model & Advanced", label: "K-Means Clustering...", keywords: "kmeans cluster segmentation silhouette" },
  { kind: "power", category: "Model & Advanced", label: "Power & Sample Size Analysis...", keywords: "power sample size cohen d beta" },
  { kind: "imr_chart", category: "Model & Advanced", label: "I-MR Control Chart (SPC)...", keywords: "imr control chart spc ucl lcl quality" },
  { kind: "xbar_r_chart", category: "Model & Advanced", label: "Xbar-R Control Chart (Subgroups)...", keywords: "xbar r control chart spc subgroup minitab quality ucl lcl" },
  { kind: "p_chart", category: "Model & Advanced", label: "p-Chart (Proportion Defective)...", keywords: "p chart attribute control proportion defective spc minitab quality" },
  { kind: "u_chart", category: "Model & Advanced", label: "u-Chart (Defects per Unit)...", keywords: "u chart attribute control defects per unit poisson spc minitab quality" },
  { kind: "gage_rr", category: "Model & Advanced", label: "Gage R&R Study (Crossed ANOVA)...", keywords: "gage rr msa repeatability reproducibility operator part ndc measurement system" },
  { kind: "process_capability", category: "Model & Advanced", label: "Process Capability (Cp, Cpk, Pp, Ppk)...", keywords: "process capability cp cpk pp ppk cpm lsl usl ppm six sigma minitab" },
  { kind: "kaplan_meier", category: "Model & Advanced", label: "Kaplan-Meier Survival + Log-Rank...", keywords: "kaplan meier survival log rank mantel cox censored rmst median" },
  { kind: "time_series", category: "Model & Advanced", label: "Time Series Trend & Forecast...", keywords: "time series trend moving average acf forecast mape" },
  // Nonparametric
  { kind: "mann_whitney", category: "Nonparametric", label: "Mann-Whitney U Test...", keywords: "mann whitney u wilcoxon rank sum 2 independent" },
  { kind: "wilcoxon", category: "Nonparametric", label: "Wilcoxon Signed-Rank Test...", keywords: "wilcoxon paired nonparametric median" },
  { kind: "kruskal_wallis", category: "Nonparametric", label: "Kruskal-Wallis H + Dunn...", keywords: "kruskal wallis dunn post hoc nonparametric anova" },
  { kind: "friedman", category: "Nonparametric", label: "Friedman Test...", keywords: "friedman repeated measures kendall w" },
  { kind: "mcnemar", category: "Nonparametric", label: "McNemar Test (2×2 Paired)...", keywords: "mcnemar paired binary 2x2 exact" },
  { kind: "probability", category: "Nonparametric", label: "Probability Calculator...", keywords: "normal t chi2 f binomial poisson cdf pdf inverse critical" },
  // Graphs
  { kind: "g_histogram", category: "Graphs", label: "Histogram (+ Normal Curve)...", keywords: "graph histogram normal bell curve" },
  { kind: "g_boxplot", category: "Graphs", label: "Boxplot (Single / Grouped)...", keywords: "graph boxplot quartiles outlier" },
  { kind: "g_scatter", category: "Graphs", label: "Scatter Plot (+ Fit Line)...", keywords: "graph scatter xy regression fit" },
  { kind: "g_bar", category: "Graphs", label: "Bar Chart (Counts / Means)...", keywords: "graph bar chart category" },
  { kind: "g_interval", category: "Graphs", label: "Interval Plot (Mean ± CI)...", keywords: "graph interval plot error bar ci" },
  { kind: "g_dotplot", category: "Graphs", label: "Dotplot...", keywords: "graph dotplot stacked observations" },
  { kind: "g_pareto", category: "Graphs", label: "Pareto Chart (80/20)...", keywords: "graph pareto 80 20 quality" },
  { kind: "g_pp", category: "Graphs", label: "Normal P-P Plot...", keywords: "graph pp plot probability" },
  { kind: "g_qq", category: "Graphs", label: "Normal Q-Q Plot...", keywords: "graph qq plot quantile" },
];

function AlphaPicker({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const num = parseFloat(value);
  const valid = !Number.isNaN(num) && num > 0 && num < 0.5;
  const pctVal = (1 - num) * 100;
  const ciPct = valid
    ? Math.abs(pctVal - Math.round(pctVal)) < 1e-6
      ? String(Math.round(pctVal))
      : pctVal.toFixed(1)
    : "—";
  return (
    <div className="alpha-picker">
      <div className="alpha-picker-head">
        <label>Significance Level (α) / Confidence Level</label>
        <span className="alpha-ci-tag">{valid ? `${ciPct}% CI` : "0 < α < 0.5"}</span>
      </div>
      <div className="alpha-picker-row">
        {[
          { a: "0.01", lbl: "0.01 (99%)" },
          { a: "0.05", lbl: "0.05 (95%)" },
          { a: "0.10", lbl: "0.10 (90%)" },
        ].map((p) => (
          <button
            key={p.a}
            type="button"
            className={`alpha-pill ${Math.abs(num - parseFloat(p.a)) < 1e-6 ? "active" : ""}`}
            onClick={() => onChange(p.a)}
          >
            {p.lbl}
          </button>
        ))}
        <div className="alpha-custom-wrap">
          <span>α =</span>
          <input
            type="number"
            step="0.005"
            min="0.0001"
            max="0.49"
            value={value}
            onChange={(e) => onChange(e.target.value)}
            title="Enter any custom α (e.g. 0.02, 0.025, 0.001)"
          />
        </div>
      </div>
    </div>
  );
}

interface PaletteProps {
  open: boolean;
  onClose: () => void;
  onSelect: (kind: Exclude<DialogKind, null | "value_labels">) => void;
}

export function CommandPalette({ open, onClose, onSelect }: PaletteProps) {
  const [query, setQuery] = useState("");
  useEffect(() => {
    if (open) setQuery("");
  }, [open]);

  if (!open) return null;
  const q = query.trim().toLowerCase();
  const filtered = q
    ? ANALYSIS_CATALOG.filter(
        (it) =>
          it.label.toLowerCase().includes(q) ||
          it.category.toLowerCase().includes(q) ||
          it.keywords.toLowerCase().includes(q)
      )
    : ANALYSIS_CATALOG;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="cmd-palette" onClick={(e) => e.stopPropagation()}>
        <input
          className="cmd-input"
          autoFocus
          placeholder={`Search all ${ANALYSIS_CATALOG.length} analyses, graphs, Merge/Join, Split File & transforms...`}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            if (e.key === "Enter" && filtered.length > 0) {
              onSelect(filtered[0].kind);
              onClose();
            }
          }}
        />
        <div className="cmd-list">
          {filtered.length === 0 && (
            <div style={{ padding: 14, color: "var(--text-muted)", textAlign: "center" }}>
              No matching command found.
            </div>
          )}
          {filtered.map((item) => (
            <button
              key={item.kind}
              className="cmd-row"
              onClick={() => {
                onSelect(item.kind);
                onClose();
              }}
            >
              <span>{item.label}</span>
              <span className="cmd-cat">{item.category}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

const DIALOGS_WITH_ALPHA = new Set<DialogKind>([
  "normality",
  "graphical_summary",
  "one_sample_t",
  "two_sample_t",
  "paired_t",
  "one_way_anova",
  "two_way_anova",
  "repeated_anova",
  "ancova",
  "kaplan_meier",
  "one_proportion",
  "two_proportions",
  "one_variance",
  "two_variances",
  "summarized_test",
  "partial_corr",
  "regression",
  "logistic",
  "chisquare",
  "gof_chisquare",
  "mann_whitney",
  "wilcoxon",
  "kruskal_wallis",
  "friedman",
  "mcnemar",
  "power",
  "g_interval",
]);

interface DialogProps {
  dialog: DialogKind;
  defaultAlpha: number;
  showHints: boolean;
  meta: DatasetMetaDto | null;
  allVars: VariableMeta[];
  vlIdx: number;
  onClose: () => void;
  onAlphaChange: (a: number) => void;
  onResult: (res: AnalysisResult, req: Record<string, unknown>) => void;
  onTransformed: (msg: string) => Promise<void>;
  onSavedLabels: (idx: number, updated: VariableMeta) => Promise<void>;
  notify: (msg: string, err?: boolean) => void;
}

export function AnalysisDialogModal({
  dialog,
  defaultAlpha,
  showHints,
  meta,
  allVars,
  vlIdx,
  onClose,
  onAlphaChange,
  onResult,
  onTransformed,
  onSavedLabels,
  notify,
}: DialogProps) {
  const numVars = allVars.filter((v) => v.var_type === "Numeric");
  const numNames = numVars.map((v) => v.name);
  const allNames = allVars.map((v) => v.name);
  const catVars = allVars.filter((v) => Object.keys(v.value_labels).length > 0 || v.var_type === "Text");
  const defaultNum = (pref: string, fallbackIdx = 0) =>
    numVars.find((v) => v.name === pref)?.name ?? numVars[fallbackIdx]?.name ?? numVars[0]?.name ?? "";
  const defaultCat = (pref: string, fallbackIdx = 0) =>
    allVars.find((v) => v.name === pref)?.name ?? catVars[fallbackIdx]?.name ?? allVars[0]?.name ?? "";

  const [alphaStr, setAlphaStr] = useState(String(defaultAlpha));
  const [selCols, setSelCols] = useState<string[]>([]);
  const [colA, setColA] = useState("");
  const [colB, setColB] = useState("");
  const [grpCol, setGrpCol] = useState("");
  const [groups, setGroups] = useState<[string, string][]>([]);
  const [colGroups, setColGroups] = useState<[string, string][]>([]);
  const [g1, setG1] = useState("");
  const [g2, setG2] = useState("");
  const [succVal, setSuccVal] = useState("");
  const [alt, setAlt] = useState<"two-sided" | "greater" | "less">("two-sided");
  const [mu0, setMu0] = useState("25000");
  const [p0Str, setP0Str] = useState("0.5");
  const [sigma0Str, setSigma0Str] = useState("4000");
  const [freqChart, setFreqChart] = useState<"bar" | "pie" | "histogram" | "none">("bar");
  const [freqDisplayTables, setFreqDisplayTables] = useState(true);
  const [descMetrics, setDescMetrics] = useState<string[]>(["min", "max", "mean", "std"]);
  const [freqStats, setFreqStats] = useState<string[]>([]);
  const [corrMethod, setCorrMethod] = useState<"pearson" | "spearman" | "kendall">("pearson");
  const [opt1, setOpt1] = useState(true);
  const [opt2, setOpt2] = useState(true);
  const [opt3, setOpt3] = useState(true);
  const [saveCols, setSaveCols] = useState(false);
  const [expectedStr, setExpectedStr] = useState("");

  // Phase 3 / 4 specific states
  const [nFactors, setNFactors] = useState("");
  const [kClusters, setKClusters] = useState("3");
  const [pwTest, setPwTest] = useState("two_sample_t");
  const [pwSolve, setPwSolve] = useState<"n" | "power">("n");
  const [pwEffect, setPwEffect] = useState("0.5");
  const [pwTarget, setPwTarget] = useState("0.80");
  const [pwN, setPwN] = useState("30");
  const [tsMa, setTsMa] = useState("5");
  const [tsFc, setTsFc] = useState("5");

  // v0.2 states: Likert Reverse Code, Process Capability, Xbar-R, Kaplan-Meier
  const [revMin, setRevMin] = useState("1");
  const [revMax, setRevMax] = useState("5");
  const [revInPlace, setRevInPlace] = useState(false);
  const [capLsl, setCapLsl] = useState("");
  const [capUsl, setCapUsl] = useState("");
  const [capTarget, setCapTarget] = useState("");
  const [spcSubgroup, setSpcSubgroup] = useState("5");
  const [kmEventVal, setKmEventVal] = useState("1");
  const [mergeFile, setMergeFile] = useState<ExternalFileInfo | null>(null);
  const [mergeMode, setMergeMode] = useState<"left_join" | "inner_join" | "append">("left_join");
  const [mergeLeftKey, setMergeLeftKey] = useState("");
  const [mergeRightKey, setMergeRightKey] = useState("");
  const [attrSizeCol, setAttrSizeCol] = useState("");
  const [attrConstSize, setAttrConstSize] = useState("100");
  const [gageTol, setGageTol] = useState("");

  // Transform / Data states
  const [trTarget, setTrTarget] = useState("Loss_Ratio");
  const [trFormula, setTrFormula] = useState("Claim_Amount / Premium");
  const [trRules, setTrRules] = useState("0..35 -> Young\n36..100 -> Senior");
  const [trAsc, setTrAsc] = useState(true);
  const [trOp, setTrOp] = useState(">");
  const [trVal, setTrVal] = useState("20000");
  const [trStrat, setTrStrat] = useState("mean");
  const [trConst, setTrConst] = useState("0");
  const [findTxt, setFindTxt] = useState("");
  const [replTxt, setReplTxt] = useState("");
  const [stackValName, setStackValName] = useState("Value");
  const [stackGrpName, setStackGrpName] = useState("Source");

  // Summarized test & Probability
  const [sumType, setSumType] = useState("one_sample_t");
  const [sumP, setSumP] = useState<Record<string, string>>({
    n: "25", mean: "54", sd: "8", sigma: "10", mu0: "50",
    n1: "30", mean1: "82", sd1: "10", n2: "32", mean2: "76", sd2: "11",
    x: "41", p0: "0.5", x1: "17", x2: "24", sigma0: "4000",
  });
  const [distName, setDistName] = useState("normal");
  const [probMode, setProbMode] = useState<"cdf" | "inv">("cdf");
  const [probVal, setProbVal] = useState("1.96");
  const [distP, setDistP] = useState<Record<string, string>>({
    mu: "0", sigma: "1", df: "10", df1: "3", df2: "20", n: "10", p: "0.5", lam: "4",
  });

  // Value labels
  const [vlMap, setVlMap] = useState<Record<string, string>>({});
  const [vlCode, setVlCode] = useState("");
  const [vlText, setVlText] = useState("");

  const loadGroups = async (gc: string) => {
    setGrpCol(gc);
    if (!gc) { setGroups([]); setG1(""); setG2(""); return; }
    try {
      const grps = await api.getUniqueGroups(gc);
      setGroups(grps);
      setG1(grps[0]?.[0] ?? "");
      setG2(grps[1]?.[0] ?? grps[0]?.[0] ?? "");
    } catch { setGroups([]); setG1(""); setG2(""); }
  };

  const loadColGroups = async (col: string) => {
    setColA(col);
    if (!col) { setColGroups([]); setSuccVal(""); return; }
    try {
      const grps = await api.getUniqueGroups(col);
      setColGroups(grps);
      setSuccVal(grps[0]?.[0] ?? "");
    } catch { setColGroups([]); setSuccVal(""); }
  };

  useEffect(() => {
    if (!dialog) return;
    setAlphaStr(String(defaultAlpha));
    setAlt("two-sided");
    if (dialog === "descriptives") {
      setSelCols(numNames.slice(0, 4));
      setGrpCol("");
      setDescMetrics(["min", "max", "mean", "std"]);
    } else if (dialog === "correlation" || dialog === "factor_pca") {
      setSelCols(numNames.slice(0, 4));
      setOpt1(true);
      setNFactors("");
    } else if (dialog === "frequencies") {
      setSelCols((catVars.length ? catVars : allVars).slice(0, 2).map((v) => v.name));
      setGrpCol("");
      setFreqDisplayTables(true);
      setFreqStats([]);
    } else if (["normality", "graphical_summary", "imr_chart", "time_series", "one_variance", "g_histogram", "g_dotplot", "g_pp", "g_qq"].includes(dialog)) {
      setColA(defaultNum("Claim_Amount"));
    } else if (dialog === "g_boxplot") {
      setColA(defaultNum("Claim_Amount"));
      setGrpCol(defaultCat("Gender"));
    } else if (dialog === "g_interval") {
      setColA(defaultNum("Claim_Amount"));
      setGrpCol(defaultCat("Region"));
    } else if (dialog === "g_scatter") {
      setColA(defaultNum("Premium", 0));
      setColB(defaultNum("Claim_Amount", 1));
    } else if (dialog === "g_bar" || dialog === "g_pareto") {
      setColA(defaultCat("Education"));
      setColB("");
    } else if (dialog === "ratio") {
      setColA(defaultNum("Claim_Amount", 0));
      setColB(defaultNum("Premium", 1));
      setGrpCol(defaultCat("Gender"));
    } else if (dialog === "means" || dialog === "one_way_anova" || dialog === "kruskal_wallis") {
      setColA(defaultNum("Claim_Amount"));
      setGrpCol(defaultCat("Region"));
      setOpt1(true); setOpt2(true); setOpt3(true);
    } else if (dialog === "two_way_anova") {
      setColA(defaultNum("Claim_Amount"));
      setColB(defaultCat("Gender", 0));
      setGrpCol(defaultCat("Policy_Type", 1));
    } else if (dialog === "one_sample_t") {
      setColA(defaultNum("Claim_Amount"));
      setMu0("25000");
    } else if (dialog === "two_sample_t" || dialog === "mann_whitney" || dialog === "two_variances") {
      setColA(defaultNum("Claim_Amount"));
      loadGroups(defaultCat("Gender"));
    } else if (dialog === "one_proportion") {
      loadColGroups(defaultCat("Policy_Type"));
      setP0Str("0.5");
    } else if (dialog === "two_proportions") {
      loadColGroups(defaultCat("Policy_Type"));
      loadGroups(defaultCat("Gender"));
    } else if (dialog === "paired_t" || dialog === "wilcoxon") {
      setColA(defaultNum("Prior_Claim", 0));
      setColB(defaultNum("Next_Claim", 1));
    } else if (dialog === "partial_corr") {
      setColA(defaultNum("Claim_Amount", 0));
      setColB(defaultNum("Premium", 1));
      setSelCols([defaultNum("Vehicle_Age", 2)].filter(Boolean));
    } else if (dialog === "regression") {
      setColA(defaultNum("Claim_Amount", 0));
      setSelCols([defaultNum("Vehicle_Age", 1), defaultNum("Age", 2)].filter((v, i, a) => v && v !== defaultNum("Claim_Amount", 0) && a.indexOf(v) === i));
      setSaveCols(false);
    } else if (dialog === "logistic") {
      setColA(defaultCat("Policy_Type"));
      setSelCols([defaultNum("Claim_Amount", 0), defaultNum("Premium", 1)].filter((v, i, a) => v && a.indexOf(v) === i));
    } else if (dialog === "reliability" || dialog === "friedman" || dialog === "repeated_anova") {
      const def = ["Baseline", "Week4", "Week8"].filter((c) => numNames.includes(c));
      const def2 = ["Claim_Amount", "Prior_Claim", "Next_Claim"].filter((c) => numNames.includes(c));
      setSelCols(def.length >= 2 ? def : def2.length >= 2 ? def2 : numNames.slice(0, 3));
    } else if (dialog === "process_capability") {
      setColA(defaultNum("Diameter_mm", 0));
      setCapLsl("");
      setCapUsl("");
      setCapTarget("");
      setSpcSubgroup("1");
    } else if (dialog === "xbar_r_chart") {
      setColA(defaultNum("Diameter_mm", 0));
      setSpcSubgroup("5");
    } else if (dialog === "p_chart" || dialog === "u_chart") {
      setColA(defaultNum("Defects", 0));
      setAttrSizeCol("");
      setAttrConstSize(dialog === "p_chart" ? "100" : "1");
    } else if (dialog === "gage_rr") {
      setColA(defaultCat("Part", 0));
      setColB(defaultCat("Operator", 1));
      setGrpCol(defaultNum("Measurement", 0));
      setGageTol("");
    } else if (dialog === "ancova") {
      const yDef = defaultNum("Claim_Amount", 0);
      setColA(yDef);
      setGrpCol(defaultCat("Region", 0));
      setSelCols([defaultNum("Age", 1)].filter((c) => c && c !== yDef));
    } else if (dialog === "d_merge_external") {
      setMergeFile(null);
      setMergeMode("left_join");
      setMergeLeftKey(allNames[0] ?? "");
      setMergeRightKey("");
    } else if (dialog === "kaplan_meier") {
      setColA(defaultNum("Age", 0));
      const evCol = defaultCat("Policy_Type", 0);
      setColB(evCol);
      setGrpCol(defaultCat("Gender", 1));
      api.getUniqueGroups(evCol).then((grps) => setKmEventVal(grps[0]?.[0] ?? "1")).catch(() => setKmEventVal("1"));
    } else if (dialog === "t_reverse_code") {
      setSelCols(numNames.slice(0, 2));
      setRevMin("1");
      setRevMax("5");
      setRevInPlace(false);
    } else if (dialog === "kmeans") {
      const def = ["Age", "Claim_Amount", "Premium"].filter((c) => numNames.includes(c));
      setSelCols(def.length >= 2 ? def : numNames.slice(0, 3));
      setKClusters("3");
      setSaveCols(false);
    } else if (dialog === "chisquare") {
      setColA(defaultCat("Gender", 0));
      setColB(defaultCat("Education", 1));
      setOpt1(true);
    } else if (dialog === "gof_chisquare") {
      setColA(defaultCat("Education", 0));
      setExpectedStr("");
    } else if (dialog === "mcnemar") {
      setColA(defaultCat("Gender", 0));
      setColB(defaultCat("Policy_Type", 1));
    } else if (dialog === "d_split_file") {
      setGrpCol(meta?.split_col ?? defaultCat("Gender"));
    } else if (dialog === "d_select_cases" || dialog === "t_filter" || dialog === "t_sort") {
      setColA(defaultNum("Claim_Amount"));
    } else if (dialog === "t_find_replace") {
      setColA(""); setFindTxt(""); setReplTxt("");
    } else if (dialog === "t_remove_dups") {
      setSelCols([]);
    } else if (dialog === "t_recode") {
      setColA(defaultNum("Age"));
      setTrTarget("Age_Band");
    } else if (["t_standardize", "t_impute", "t_rank", "t_ln", "t_sqrt"].includes(dialog)) {
      setSelCols([defaultNum("Claim_Amount")].filter(Boolean));
    } else if (dialog === "t_stack") {
      setSelCols(["Prior_Claim", "Next_Claim"].filter((c) => numNames.includes(c)));
    } else if (dialog === "t_unstack") {
      setColA(defaultNum("Claim_Amount"));
      setGrpCol(defaultCat("Gender"));
    } else if (dialog === "t_aggregate") {
      setGrpCol(defaultCat("Region"));
      setSelCols([defaultNum("Claim_Amount"), defaultNum("Premium")].filter((v, i, a) => v && a.indexOf(v) === i));
    } else if (dialog === "value_labels") {
      const cur = allVars[vlIdx];
      setVlMap({ ...(cur?.value_labels ?? {}) });
      setVlCode("");
      setVlText("");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dialog, vlIdx]);

  if (!dialog) return null;

  const parsedAlpha = (() => {
    const a = parseFloat(alphaStr);
    return !Number.isNaN(a) && a > 0 && a < 0.5 ? a : null;
  })();

  const setSP = (k: string, v: string) => setSumP((prev) => ({ ...prev, [k]: v }));
  const setDP = (k: string, v: string) => setDistP((prev) => ({ ...prev, [k]: v }));

  const handleOk = async () => {
    try {
      if (DIALOGS_WITH_ALPHA.has(dialog)) {
        if (parsedAlpha === null) {
          notify("Enter a valid significance level α between 0 and 0.5 (e.g. 0.05).", true);
          return;
        }
        onAlphaChange(parsedAlpha);
      }
      const alpha = parsedAlpha ?? defaultAlpha;

      if (dialog === "value_labels") {
        const cur = allVars[vlIdx];
        if (!cur) return;
        await onSavedLabels(vlIdx, { ...cur, value_labels: vlMap });
        onClose();
        return;
      }

      if (dialog === "d_split_file") {
        await api.setSplitFile(grpCol || null);
        await onTransformed(grpCol ? `Split File active: all analyses will run per group of '${grpCol}'` : "Split File turned off");
        onClose();
        return;
      }

      if (dialog === "d_select_cases") {
        await api.setSelectCases(colA, trOp, trVal);
        const condLbl = trOp === "not_missing" || trOp === "is_missing" ? `${colA} ${trOp}` : `${colA} ${trOp} ${trVal}`;
        await onTransformed(`Active Select Cases filter applied (${condLbl})`);
        onClose();
        return;
      }

      if (dialog === "d_merge_external") {
        if (!mergeFile) {
          notify("Choose an external file (.csv, .xlsx, .sav, .sigma) first.", true);
          return;
        }
        const resp = await api.mergeExternalFile(
          mergeFile.path,
          mergeMode,
          mergeMode === "append" ? null : mergeLeftKey || null,
          mergeMode === "append" ? null : mergeRightKey || null
        );
        await onTransformed(resp.message);
        onClose();
        return;
      }

      if (dialog.startsWith("t_")) {
        let treq: Record<string, unknown>;
        switch (dialog) {
          case "t_compute": treq = { kind: "Compute", target_name: trTarget, formula: trFormula }; break;
          case "t_recode": treq = { kind: "Recode", src_col: colA, target_col: trTarget, rules_text: trRules }; break;
          case "t_reverse_code": {
            const minV = parseFloat(revMin);
            const maxV = parseFloat(revMax);
            if (!Number.isFinite(minV) || !Number.isFinite(maxV) || minV >= maxV) {
              notify("Enter valid numeric Scale Min and Scale Max (Min < Max).", true);
              return;
            }
            treq = { kind: "ReverseCode", columns: selCols, scale_min: minV, scale_max: maxV, in_place: revInPlace };
            break;
          }
          case "t_sort": treq = { kind: "Sort", col_name: colA, ascending: trAsc }; break;
          case "t_filter": treq = { kind: "Filter", col_name: colA, operator: trOp, value: trVal }; break;
          case "t_standardize": treq = { kind: "Standardize", columns: selCols }; break;
          case "t_impute": treq = { kind: "Impute", columns: selCols, strategy: trStrat, constant: trStrat === "constant" ? parseFloat(trConst) : null }; break;
          case "t_find_replace": treq = { kind: "FindReplace", col_opt: colA || null, find: findTxt, replace: replTxt }; break;
          case "t_remove_dups": treq = { kind: "RemoveDuplicates", columns: selCols }; break;
          case "t_rank": treq = { kind: "RankCases", columns: selCols }; break;
          case "t_ln": treq = { kind: "MathTransform", columns: selCols, op: "ln" }; break;
          case "t_sqrt": treq = { kind: "MathTransform", columns: selCols, op: "sqrt" }; break;
          case "t_stack": treq = { kind: "Stack", columns: selCols, val_name: stackValName, grp_name: stackGrpName }; break;
          case "t_unstack": treq = { kind: "Unstack", val_col: colA, grp_col: grpCol }; break;
          case "t_aggregate": treq = { kind: "Aggregate", grp_col: grpCol, val_cols: selCols }; break;
          default: return;
        }
        const resp = await api.runTransform(treq);
        await onTransformed(resp.message);
        onClose();
        return;
      }

      let req: Record<string, unknown>;
      switch (dialog) {
        case "descriptives":
          if (descMetrics.length === 0) {
            notify("Select at least 1 statistic to display (e.g. Mean, SD).", true);
            return;
          }
          req = { kind: "Descriptives", columns: selCols, grp_col: grpCol || null, metrics: descMetrics };
          break;
        case "frequencies":
          req = {
            kind: "Frequencies",
            columns: selCols,
            chart_type: freqChart,
            display_tables: freqDisplayTables,
            stats: freqStats.length ? freqStats : null,
            grp_col: grpCol || null,
          };
          break;
        case "normality": req = { kind: "Normality", column: colA, alpha }; break;
        case "graphical_summary": req = { kind: "GraphicalSummary", column: colA, alpha }; break;
        case "ratio": req = { kind: "Ratio", num_col: colA, den_col: colB, grp_col: grpCol || null }; break;
        case "means": req = { kind: "Means", val_col: colA, grp_col: grpCol }; break;
        case "one_sample_t": req = { kind: "OneSampleT", column: colA, mu0: parseFloat(mu0), alternative: alt, alpha }; break;
        case "two_sample_t": req = { kind: "TwoSampleT", val_col: colA, grp_col: grpCol, g1, g2, alternative: alt, alpha }; break;
        case "paired_t": req = { kind: "PairedT", col1: colA, col2: colB, alternative: alt, alpha }; break;
        case "one_way_anova": req = { kind: "OneWayAnova", val_col: colA, grp_col: grpCol, alpha, show_tukey: opt1, show_bonferroni: opt2, show_games_howell: opt3 }; break;
        case "two_way_anova": req = { kind: "TwoWayAnova", val_col: colA, factor1: colB, factor2: grpCol, alpha }; break;
        case "one_proportion": req = { kind: "OneProportionCol", column: colA, success_val: succVal, p0: parseFloat(p0Str), alternative: alt, alpha }; break;
        case "two_proportions": req = { kind: "TwoProportionsCol", column: colA, success_val: succVal, grp_col: grpCol, g1, g2, alternative: alt, alpha }; break;
        case "one_variance": req = { kind: "OneVarianceCol", column: colA, sigma0: parseFloat(sigma0Str), alternative: alt, alpha }; break;
        case "two_variances": req = { kind: "TwoVariances", val_col: colA, grp_col: grpCol, g1, g2, alpha }; break;
        case "summarized_test": {
          const numObj: Record<string, unknown> = { alternative: alt };
          for (const [k, v] of Object.entries(sumP)) {
            numObj[k] = ["n", "n1", "n2", "x", "x1", "x2"].includes(k) ? parseInt(v, 10) : parseFloat(v);
          }
          req = { kind: "SummarizedTest", test_type: sumType, params: numObj, alpha };
          break;
        }
        case "correlation": req = { kind: "Correlation", columns: selCols, method: corrMethod }; break;
        case "partial_corr": {
          const cleanCtrl = selCols.filter((c) => c !== colA && c !== colB);
          req = { kind: "PartialCorr", x_col: colA, y_col: colB, control_cols: cleanCtrl, alpha };
          break;
        }
        case "regression": {
          const cleanX = selCols.filter((c) => c !== colA);
          req = { kind: "LinearRegression", y_col: colA, x_cols: cleanX, alpha, save_cols: saveCols };
          break;
        }
        case "logistic": {
          const cleanX = selCols.filter((c) => c !== colA);
          req = { kind: "LogisticRegression", y_col: colA, x_cols: cleanX, alpha };
          break;
        }
        case "reliability": req = { kind: "Reliability", columns: selCols }; break;
        case "factor_pca": req = { kind: "FactorPca", columns: selCols, n_factors: nFactors.trim() ? parseInt(nFactors, 10) : null, use_varimax: opt1 }; break;
        case "kmeans": req = { kind: "KMeans", columns: selCols, k: parseInt(kClusters, 10) || 3, save_cluster: saveCols }; break;
        case "chisquare": req = { kind: "ChiSquare", row_col: colA, col_col: colB, alpha, show_expected: opt1 }; break;
        case "gof_chisquare": req = { kind: "GofChiSquare", column: colA, expected_probs: expectedStr.trim() || null, alpha }; break;
        case "mann_whitney": req = { kind: "MannWhitney", val_col: colA, grp_col: grpCol, g1, g2, alpha }; break;
        case "wilcoxon": req = { kind: "Wilcoxon", col1: colA, col2: colB, alpha }; break;
        case "kruskal_wallis": req = { kind: "KruskalWallis", val_col: colA, grp_col: grpCol, alpha, show_dunn: opt1 }; break;
        case "friedman": req = { kind: "Friedman", columns: selCols, alpha }; break;
        case "mcnemar": req = { kind: "McNemar", col1: colA, col2: colB, alpha }; break;
        case "probability": {
          const dp: Record<string, number> = {};
          for (const [k, v] of Object.entries(distP)) dp[k] = parseFloat(v);
          req = { kind: "Probability", dist_name: distName, mode: probMode, value: parseFloat(probVal), params: dp };
          break;
        }
        case "power": req = { kind: "PowerAnalysis", test_type: pwTest, solve_for: pwSolve, effect_size: parseFloat(pwEffect), alpha, power_target: parseFloat(pwTarget), sample_n: parseInt(pwN, 10) || 30 }; break;
        case "imr_chart": req = { kind: "ImrChart", column: colA }; break;
        case "xbar_r_chart": {
          const sg = Number(spcSubgroup);
          if (!Number.isInteger(sg) || sg < 2 || sg > 10) {
            notify("Xbar-R Subgroup Size must be an integer between 2 and 10.", true);
            return;
          }
          req = { kind: "XbarRChart", column: colA, subgroup_size: sg };
          break;
        }
        case "process_capability": {
          const sg = Number(spcSubgroup);
          if (!Number.isInteger(sg) || sg < 1 || sg > 10) {
            notify("Subgroup Size must be an integer between 1 (Individuals) and 10.", true);
            return;
          }
          const lslNum = capLsl.trim() === "" ? null : parseFloat(capLsl);
          const uslNum = capUsl.trim() === "" ? null : parseFloat(capUsl);
          const tgtNum = capTarget.trim() === "" ? null : parseFloat(capTarget);
          if (lslNum !== null && !Number.isFinite(lslNum)) {
            notify("Enter a valid numeric LSL or leave it blank.", true);
            return;
          }
          if (uslNum !== null && !Number.isFinite(uslNum)) {
            notify("Enter a valid numeric USL or leave it blank.", true);
            return;
          }
          if (tgtNum !== null && !Number.isFinite(tgtNum)) {
            notify("Enter a valid numeric Target or leave it blank.", true);
            return;
          }
          req = {
            kind: "ProcessCapability",
            column: colA,
            lsl: lslNum,
            usl: uslNum,
            target: tgtNum,
            subgroup_size: sg,
          };
          break;
        }
        case "repeated_anova": req = { kind: "RepeatedAnova", columns: selCols, alpha }; break;
        case "ancova": {
          const cleanCovs = selCols.filter((c) => c !== colA && c !== grpCol);
          if (cleanCovs.length === 0) {
            notify("Select at least 1 continuous covariate for ANCOVA.", true);
            return;
          }
          req = { kind: "Ancova", val_col: colA, factor_col: grpCol, cov_cols: cleanCovs, alpha };
          break;
        }
        case "p_chart": {
          const cleanSizeCol = attrSizeCol && attrSizeCol !== colA ? attrSizeCol : "";
          const cs = cleanSizeCol ? null : parseFloat(attrConstSize);
          if (!cleanSizeCol && (cs === null || !Number.isFinite(cs) || cs <= 0)) {
            notify("Select a Subgroup Size column or enter a positive constant size (> 0).", true);
            return;
          }
          req = { kind: "PChart", defectives_col: colA, size_col: cleanSizeCol || null, const_size: cs };
          break;
        }
        case "u_chart": {
          const cleanSizeCol = attrSizeCol && attrSizeCol !== colA ? attrSizeCol : "";
          const cs = cleanSizeCol ? null : parseFloat(attrConstSize);
          if (!cleanSizeCol && (cs === null || !Number.isFinite(cs) || cs <= 0)) {
            notify("Select a Sample Units column or enter a positive constant size (> 0).", true);
            return;
          }
          req = { kind: "UChart", defects_col: colA, size_col: cleanSizeCol || null, const_size: cs };
          break;
        }
        case "gage_rr": {
          const tolVal = gageTol.trim() === "" ? null : parseFloat(gageTol);
          if (tolVal !== null && (!Number.isFinite(tolVal) || tolVal <= 0)) {
            notify("Tolerance (USL − LSL) must be a positive number or left blank.", true);
            return;
          }
          req = { kind: "GageRr", part_col: colA, operator_col: colB, meas_col: grpCol, tolerance: tolVal };
          break;
        }
        case "kaplan_meier": req = { kind: "KaplanMeier", time_col: colA, event_col: colB, event_val: kmEventVal, grp_col: grpCol || null, alpha }; break;
        case "time_series": req = { kind: "TimeSeries", column: colA, ma_window: parseInt(tsMa, 10) || 5, forecast_steps: parseInt(tsFc, 10) || 5 }; break;
        case "g_histogram": req = { kind: "Graph", graph_type: "histogram", x_col: colA, y_col: null, grp_col: null, alpha }; break;
        case "g_boxplot": req = { kind: "Graph", graph_type: "boxplot", x_col: colA, y_col: null, grp_col: grpCol || null, alpha }; break;
        case "g_scatter": req = { kind: "Graph", graph_type: "scatter", x_col: colA, y_col: colB, grp_col: null, alpha }; break;
        case "g_bar": req = { kind: "Graph", graph_type: "bar", x_col: colA, y_col: colB || null, grp_col: null, alpha }; break;
        case "g_interval": req = { kind: "Graph", graph_type: "interval_plot", x_col: colA, y_col: null, grp_col: grpCol, alpha }; break;
        case "g_dotplot": req = { kind: "Graph", graph_type: "dotplot", x_col: colA, y_col: null, grp_col: null, alpha }; break;
        case "g_pareto": req = { kind: "Graph", graph_type: "pareto", x_col: colA, y_col: null, grp_col: null, alpha }; break;
        case "g_pp": req = { kind: "Graph", graph_type: "pp_plot", x_col: colA, y_col: null, grp_col: null, alpha }; break;
        case "g_qq": req = { kind: "Graph", graph_type: "qq_plot", x_col: colA, y_col: null, grp_col: null, alpha }; break;
        default: return;
      }

      const res = await api.runAnalysis(req);
      onResult(res, req);
      onClose();
    } catch (e) {
      notify(String(e), true);
    }
  };

  const titleMap: Record<Exclude<DialogKind, null>, string> = {
    descriptives: "Descriptive Statistics",
    frequencies: "Frequencies",
    normality: "Normality Tests (Explore)",
    graphical_summary: "Graphical Summary",
    ratio: "Ratio Statistics (PRD / COD)",
    means: "Means & Eta Association Report",
    one_sample_t: "One-Sample t-Test",
    two_sample_t: "Independent Samples t-Test",
    paired_t: "Paired-Samples t-Test",
    one_way_anova: "One-Way ANOVA & Post-Hoc",
    two_way_anova: "Two-Way ANOVA & Interaction Plot",
    repeated_anova: "Repeated Measures ANOVA (Within-Subjects)",
    ancova: "One-Way ANCOVA (Type III SS & Adjusted Means)",
    one_proportion: "1-Proportion Exact Test (Raw Data)",
    two_proportions: "2-Proportions Pooled z-Test (Raw Data)",
    one_variance: "1-Variance Chi-Square Test (Raw Data)",
    two_variances: "Test for Two Variances (F & Levene)",
    summarized_test: "Summarized Hypothesis Tests",
    correlation: "Correlation Matrix",
    partial_corr: "Partial Correlation",
    regression: "Linear Regression (OLS)",
    logistic: "Binary Logistic Regression",
    reliability: "Reliability Analysis (Cronbach's Alpha)",
    factor_pca: "Factor Analysis / PCA (+ Varimax)",
    kmeans: "K-Means Clustering",
    chisquare: "Crosstabs & Chi-Square Test",
    gof_chisquare: "Chi-Square Goodness-of-Fit",
    mann_whitney: "Mann-Whitney U Test",
    wilcoxon: "Wilcoxon Signed-Rank Test",
    kruskal_wallis: "Kruskal-Wallis H Test + Dunn",
    friedman: "Friedman Repeated-Measures Test",
    mcnemar: "McNemar Paired 2×2 Test",
    probability: "Probability Distribution Calculator",
    power: "Power & Sample Size Analysis",
    imr_chart: "I-MR Control Chart (SPC)",
    xbar_r_chart: "Xbar-R Subgroup Control Chart (SPC)",
    p_chart: "p-Chart (Proportion Defective — SPC)",
    u_chart: "u-Chart (Defects per Unit — SPC)",
    gage_rr: "Gage R&R Study (Crossed ANOVA — AIAG MSA)",
    process_capability: "Process Capability Analysis (Cp, Cpk, Pp, Ppk)",
    kaplan_meier: "Kaplan-Meier Survival Analysis & Log-Rank Test",
    time_series: "Time Series Trend, Moving Average & Forecast",
    g_histogram: "Graph: Histogram (+ Normal Curve)",
    g_boxplot: "Graph: Boxplot",
    g_scatter: "Graph: Scatter Plot (+ Fit Line)",
    g_bar: "Graph: Bar Chart",
    g_interval: "Graph: Interval Plot (Mean ± CI)",
    g_dotplot: "Graph: Dotplot",
    g_pareto: "Graph: Pareto Chart (80/20)",
    g_pp: "Graph: Normal P-P Plot",
    g_qq: "Graph: Normal Q-Q Plot",
    d_split_file: "Data: Split File (Group-by All Analyses)",
    d_select_cases: "Data: Select Cases (Active Filter)",
    d_merge_external: "Data: Merge / Join External File",
    t_compute: "Transform: Compute Variable",
    t_recode: "Transform: Recode Values / Ranges",
    t_reverse_code: "Transform: Reverse Code (Likert Scale)",
    t_sort: "Data: Sort Cases",
    t_filter: "Data: Permanent Filter Subset",
    t_standardize: "Transform: Standardize (Z-Score)",
    t_impute: "Transform: Impute Missing Values",
    t_find_replace: "Data: Find & Replace (Ctrl+H)",
    t_remove_dups: "Data: Remove Duplicate Rows",
    t_rank: "Transform: Rank Cases (RANK_var)",
    t_ln: "Transform: Natural Log (LN_var)",
    t_sqrt: "Transform: Square Root (SQRT_var)",
    t_stack: "Data: Stack Columns",
    t_unstack: "Data: Unstack by Group",
    t_aggregate: "Data: Aggregate by Group",
    value_labels: `Value Labels (1 ⇄ A) — ${allVars[vlIdx]?.name ?? ""}`,
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span>{titleMap[dialog]}</span>
          <button className="tb-btn" onClick={onClose}>×</button>
        </div>

        <div className={`modal-body ${showHints ? "" : "hide-hints"}`}>
          {/* SPLIT FILE & SELECT CASES */}
          {dialog === "d_split_file" && (
            <>
              <div className="modal-hint">Split File: when enabled, EVERY analysis (Descriptives, Frequencies, t-Tests, Regression, Graphs…) runs separately for each subgroup (e.g. Male / Female).</div>
              <div className="field">
                <label>Split Grouping Variable</label>
                <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                  <option value="">(Off — Analyze all cases together)</option>
                  {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
            </>
          )}

          {dialog === "d_select_cases" && (
            <>
              <div className="modal-hint">Non-destructive active filter: analyses run ONLY on matching rows while your full dataset stays untouched. Clear anytime from the toolbar pill.</div>
              <div className="field-row">
                <div className="field"><label>Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field">
                  <label>Condition</label>
                  <select value={trOp} onChange={(e) => setTrOp(e.target.value)}>
                    <option value="==">Equals (==)</option>
                    <option value="!=">Not Equals (!=)</option>
                    <option value=">">Greater Than (&gt;)</option>
                    <option value=">=">Greater or Equal (&gt;=)</option>
                    <option value="<">Less Than (&lt;)</option>
                    <option value="<=">Less or Equal (&lt;=)</option>
                    <option value="contains">Contains Text</option>
                    <option value="not_missing">Is Not Missing</option>
                    <option value="is_missing">Is Missing</option>
                  </select>
                </div>
              </div>
              {trOp !== "not_missing" && trOp !== "is_missing" && (
                <div className="field"><label>Value (Code, Number, or Value Label)</label><input value={trVal} onChange={(e) => setTrVal(e.target.value)} /></div>
              )}
              {meta?.active_filter_label && (
                <button
                  type="button"
                  className="tb-btn"
                  onClick={async () => {
                    await api.setSelectCases(null, null, null);
                    await onTransformed("Cleared active Select Cases filter");
                    onClose();
                  }}
                >
                  Clear Active Filter ({meta.active_filter_label})
                </button>
              )}
            </>
          )}

          {dialog === "d_merge_external" && (
            <>
              <div className="modal-hint">
                Merge columns from an external <code>.csv</code>, <code>.xlsx</code>, <code>.sav</code>, or <code>.sigma</code> file by matching key IDs (Left/Inner Join), or append rows vertically. Undo supported.
              </div>
              <div className="field">
                <label>External Data File</label>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <button
                    type="button"
                    className="tb-btn primary"
                    onClick={async () => {
                      try {
                        const info = await api.pickExternalFileForMerge();
                        if (info) {
                          setMergeFile(info);
                          const common = info.variables.find((v) => allNames.includes(v));
                          setMergeLeftKey(common ?? allNames[0] ?? "");
                          setMergeRightKey(common ?? info.variables[0] ?? "");
                        }
                      } catch (err) {
                        notify(String(err), true);
                      }
                    }}
                  >
                    Choose External File...
                  </button>
                  <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    {mergeFile
                      ? `${mergeFile.file_name} (${mergeFile.n_rows} rows × ${mergeFile.variables.length} vars)`
                      : "No file selected yet"}
                  </span>
                </div>
              </div>
              <div className="field">
                <label>Merge Operation</label>
                <select value={mergeMode} onChange={(e) => setMergeMode(e.target.value as "left_join" | "inner_join" | "append")}>
                  <option value="left_join">Left Join — Keep all current rows, add matching columns</option>
                  <option value="inner_join">Inner Join — Keep only rows whose key exists in both files</option>
                  <option value="append">Append Rows — Stack external rows below current dataset</option>
                </select>
              </div>
              {mergeMode !== "append" && (
                <div className="field-row">
                  <div className="field">
                    <label>Current Dataset Key Column</label>
                    <select value={mergeLeftKey} onChange={(e) => setMergeLeftKey(e.target.value)}>
                      {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                    </select>
                  </div>
                  <div className="field">
                    <label>External File Key Column</label>
                    <select value={mergeRightKey} onChange={(e) => setMergeRightKey(e.target.value)} disabled={!mergeFile}>
                      {(mergeFile?.variables ?? []).map((n) => <option key={n} value={n}>{n}</option>)}
                    </select>
                  </div>
                </div>
              )}
            </>
          )}

          {dialog === "ancova" && (
            <>
              <div className="modal-hint">
                One-Way ANCOVA (Type III SS) comparing factor group means after adjusting for continuous covariate(s), with Estimated Marginal Means (EMM) and Homogeneity of Regression Slopes check.
              </div>
              <div className="field-row">
                <div className="field">
                  <label>Dependent Variable (Numeric Y)</label>
                  <select
                    value={colA}
                    onChange={(e) => {
                      const next = e.target.value;
                      setColA(next);
                      setSelCols((prev) => prev.filter((c) => c !== next));
                    }}
                  >
                    {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
                <div className="field">
                  <label>Fixed Factor (Grouping Variable)</label>
                  <select
                    value={grpCol}
                    onChange={(e) => {
                      const next = e.target.value;
                      setGrpCol(next);
                      setSelCols((prev) => prev.filter((c) => c !== next));
                    }}
                  >
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
              <TransferBox
                available={numNames.filter((n) => n !== colA && n !== grpCol)}
                selected={selCols.filter((n) => n !== colA && n !== grpCol)}
                onChange={setSelCols}
                rightTitle="Covariate(s) (Numeric)"
              />
            </>
          )}

          {(dialog === "p_chart" || dialog === "u_chart") && (
            <>
              <div className="modal-hint">
                {dialog === "p_chart"
                  ? "Monitors proportion defective (p = D / n) across subgroups with automatic variable 3σ limits (UCL/LCL) and Nelson Rule 2 run detection."
                  : "Monitors defects per unit (u = C / n) across inspection lots with automatic variable 3σ limits (UCL/LCL) and Nelson Rule 2 run detection."}
              </div>
              <div className="field">
                <label>{dialog === "p_chart" ? "Defective Count Column (D)" : "Defect Count Column (C)"}</label>
                <select
                  value={colA}
                  onChange={(e) => {
                    const next = e.target.value;
                    setColA(next);
                    if (attrSizeCol === next) setAttrSizeCol("");
                  }}
                >
                  {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
              <div className="field-row">
                <div className="field">
                  <label>{dialog === "p_chart" ? "Subgroup Size Column (Optional)" : "Inspection Units Column (Optional)"}</label>
                  <select value={attrSizeCol} onChange={(e) => setAttrSizeCol(e.target.value)}>
                    <option value="">(Use Constant Size →)</option>
                    {numNames.filter((n) => n !== colA).map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
                {!attrSizeCol && (
                  <div className="field">
                    <label>{dialog === "p_chart" ? "Constant Subgroup Size (n)" : "Constant Units per Subgroup (n)"}</label>
                    <input type="number" step="any" min="0.0001" value={attrConstSize} onChange={(e) => setAttrConstSize(e.target.value)} />
                  </div>
                )}
              </div>
            </>
          )}

          {dialog === "gage_rr" && (
            <>
              <div className="modal-hint">
                AIAG MSA 4th Ed. Crossed Gage R&amp;R (Two-Way Random-Effects ANOVA) with automatic interaction pooling (p &gt; 0.25), %Contribution, %Study Var (6×SD), optional %Tolerance, and ndc.
              </div>
              <div className="field-row">
                <div className="field">
                  <label>Part Column</label>
                  <select value={colA} onChange={(e) => setColA(e.target.value)}>
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
                <div className="field">
                  <label>Operator / Appraiser Column</label>
                  <select value={colB} onChange={(e) => setColB(e.target.value)}>
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
              <div className="field-row">
                <div className="field">
                  <label>Measurement Column (Numeric)</label>
                  <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                    {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
                <div className="field">
                  <label>Process Tolerance (USL − LSL, Optional)</label>
                  <input type="number" step="any" min="0" placeholder="Leave blank if N/A" value={gageTol} onChange={(e) => setGageTol(e.target.value)} />
                </div>
              </div>
            </>
          )}

          {/* DESCRIPTIVES WITH SELECTABLE STATISTICS & OPTIONAL GROUP BY */}
          {dialog === "descriptives" && (
            <>
              <div className="modal-hint">Pick exactly which statistics to include (Mean, SD, Median, Mode, Quartiles, Skewness, Kurtosis…) and optionally break down by group.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} />
              <div className="field">
                <label>Group By (Optional — e.g. Gender for Male / Female breakdown)</label>
                <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                  <option value="">(None — Overall Statistics)</option>
                  {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
              <details className="opt-panel" open>
                <summary>Statistics to Display ({descMetrics.length} selected)</summary>
                <div className="opt-panel-body">
                  <div className="opt-actions">
                    <button type="button" className="tb-btn" onClick={() => setDescMetrics(["min", "max", "mean", "std"])}>Defaults</button>
                    <button type="button" className="tb-btn" onClick={() => setDescMetrics(["min", "max", "range", "sum", "mean", "se_mean", "std", "var", "median", "mode", "quartiles", "iqr", "skew", "kurt", "missing"])}>Select All</button>
                    <button type="button" className="tb-btn" onClick={() => setDescMetrics([])}>Clear</button>
                  </div>
                  <div className="opt-grid">
                    {[
                      ["mean", "Mean"],
                      ["std", "Std. Deviation"],
                      ["min", "Minimum"],
                      ["max", "Maximum"],
                      ["median", "Median"],
                      ["mode", "Mode"],
                      ["var", "Variance"],
                      ["se_mean", "SE Mean"],
                      ["range", "Range"],
                      ["sum", "Sum"],
                      ["quartiles", "Q1 & Q3"],
                      ["iqr", "IQR"],
                      ["skew", "Skewness"],
                      ["kurt", "Kurtosis"],
                      ["missing", "Missing Count"],
                    ].map(([key, label]) => (
                      <label key={key}>
                        <input
                          type="checkbox"
                          checked={descMetrics.includes(key)}
                          onChange={(e) =>
                            setDescMetrics((prev) => (e.target.checked ? [...prev, key] : prev.filter((x) => x !== key)))
                          }
                        />
                        <span>{label}</span>
                      </label>
                    ))}
                  </div>
                </div>
              </details>
            </>
          )}

          {dialog === "frequencies" && (
            <>
              <div className="modal-hint">Counts frequencies, percentages, and cumulative totals using 1 ⇄ A Value Labels — with optional summary statistics and charts.</div>
              <TransferBox available={allNames} selected={selCols} onChange={setSelCols} />
              <div className="field-row">
                <div className="field">
                  <label>Chart Type</label>
                  <select value={freqChart} onChange={(e) => setFreqChart(e.target.value as "bar" | "pie" | "histogram" | "none")}>
                    <option value="bar">Bar Chart</option>
                    <option value="pie">Pie Chart</option>
                    <option value="histogram">Histogram</option>
                    <option value="none">None (Tables Only)</option>
                  </select>
                </div>
                <div className="field">
                  <label>Group By (Optional)</label>
                  <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                    <option value="">(None — Overall)</option>
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
              <div className="check-row">
                <label><input type="checkbox" checked={freqDisplayTables} onChange={(e) => setFreqDisplayTables(e.target.checked)} /> Display frequency tables</label>
              </div>
              <details className="opt-panel">
                <summary>Statistics... (Optional{freqStats.length ? ` — ${freqStats.length} selected` : ""})</summary>
                <div className="opt-panel-body">
                  <div className="opt-actions">
                    <button type="button" className="tb-btn" onClick={() => setFreqStats(["mean", "median", "mode", "std", "min", "max"])}>Common</button>
                    <button type="button" className="tb-btn" onClick={() => setFreqStats(["mean", "median", "mode", "sum", "std", "var", "range", "min", "max", "se_mean", "quartiles", "skew", "kurt"])}>Select All</button>
                    <button type="button" className="tb-btn" onClick={() => setFreqStats([])}>Clear</button>
                  </div>
                  <div className="opt-grid">
                    {[
                      ["mean", "Mean"],
                      ["median", "Median"],
                      ["mode", "Mode"],
                      ["sum", "Sum"],
                      ["std", "Std. Deviation"],
                      ["var", "Variance"],
                      ["range", "Range"],
                      ["min", "Minimum"],
                      ["max", "Maximum"],
                      ["se_mean", "SE Mean"],
                      ["quartiles", "Q1 & Q3"],
                      ["skew", "Skewness"],
                      ["kurt", "Kurtosis"],
                    ].map(([key, label]) => (
                      <label key={key}>
                        <input
                          type="checkbox"
                          checked={freqStats.includes(key)}
                          onChange={(e) =>
                            setFreqStats((prev) => (e.target.checked ? [...prev, key] : prev.filter((x) => x !== key)))
                          }
                        />
                        <span>{label}</span>
                      </label>
                    ))}
                  </div>
                </div>
              </details>
            </>
          )}

          {(dialog === "normality" || dialog === "graphical_summary" || dialog === "imr_chart" || dialog === "g_histogram" || dialog === "g_dotplot" || dialog === "g_pp" || dialog === "g_qq") && (
            <>
              <div className="modal-hint">
                {dialog === "normality" && "Runs Shapiro-Wilk, Anderson-Darling, and Kolmogorov-Smirnov tests with Histogram & Normal Q-Q Plot."}
                {dialog === "graphical_summary" && "Produces a comprehensive Graphical Summary with Anderson-Darling normality test, CIs, Histogram, and Boxplot."}
                {dialog === "imr_chart" && "Builds Individuals (I) and Moving Range (MR) SPC Control Charts flagging out-of-control points."}
                {dialog === "g_histogram" && "Draws a Histogram overlaid with the fitted Normal bell curve."}
                {dialog === "g_dotplot" && "Draws a stacked dotplot showing individual observations."}
                {dialog === "g_pp" && "Normal P-P Plot comparing observed cumulative probabilities against the Normal CDF."}
                {dialog === "g_qq" && "Normal Q-Q Plot comparing sample quantiles against theoretical Normal quantiles."}
              </div>
              <div className="field">
                <label>Numeric Variable</label>
                <select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select>
              </div>
            </>
          )}

          {dialog === "g_boxplot" && (
            <>
              <div className="modal-hint">Displays quartiles, median, and spread overall or side-by-side across subgroups.</div>
              <div className="field-row">
                <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field">
                  <label>Group By (Optional)</label>
                  <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                    <option value="">(None — Single Boxplot)</option>
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
            </>
          )}

          {dialog === "g_scatter" && (
            <>
              <div className="modal-hint">Plots X vs Y observations with an OLS linear fit line.</div>
              <div className="field-row">
                <div className="field"><label>X Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Y Variable</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "g_bar" && (
            <>
              <div className="modal-hint">Plots category frequency counts, or group means if a numeric Y variable is chosen.</div>
              <div className="field-row">
                <div className="field"><label>Category Variable (X)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field">
                  <label>Numeric Y (Optional — Mean per Group)</label>
                  <select value={colB} onChange={(e) => setColB(e.target.value)}>
                    <option value="">(Counts Only)</option>
                    {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
            </>
          )}

          {dialog === "g_interval" && (
            <>
              <div className="modal-hint">Plots subgroup Means with Confidence Interval error bars using the selected α / CI level.</div>
              <div className="field-row">
                <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "g_pareto" && (
            <>
              <div className="modal-hint">Pareto 80/20 chart sorting categories by descending count with a cumulative percentage curve.</div>
              <div className="field"><label>Categorical Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            </>
          )}

          {dialog === "time_series" && (
            <>
              <div className="modal-hint">Fits Linear Trend + Simple Moving Average, computes MAPE/MAD/MSD accuracy, Lag-k ACF, and multi-period forecasts.</div>
              <div className="field"><label>Time-Ordered Numeric Series</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <div className="field-row">
                <div className="field"><label>Moving Average Window (MA)</label><input type="number" min={2} max={30} value={tsMa} onChange={(e) => setTsMa(e.target.value)} /></div>
                <div className="field"><label>Forecast Horizon (Periods)</label><input type="number" min={1} max={30} value={tsFc} onChange={(e) => setTsFc(e.target.value)} /></div>
              </div>
            </>
          )}

          {dialog === "ratio" && (
            <>
              <div className="modal-hint">Computes Ratio Statistics (Mean, Weighted Mean, Median, PRD, COD %, Median COV %).</div>
              <div className="field-row">
                <div className="field"><label>Numerator</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Denominator</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              <div className="field">
                <label>Group Variable (Optional)</label>
                <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                  <option value="">(None — Overall Only)</option>
                  {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
            </>
          )}

          {(dialog === "means" || dialog === "one_way_anova" || dialog === "kruskal_wallis") && (
            <>
              <div className="modal-hint">
                {dialog === "means" && "Summarizes Mean, SD, and Median across subgroups with ANOVA F and Eta-Squared (η²)."}
                {dialog === "one_way_anova" && "Tests equality of 3+ group means with Levene's test, Welch ANOVA, and Tukey HSD / Bonferroni / Games-Howell Post-Hoc."}
                {dialog === "kruskal_wallis" && "Nonparametric comparison of 3+ groups with Dunn Bonferroni Post-Hoc."}
              </div>
              <div className="field-row">
                <div className="field"><label>Dependent (Numeric) Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Grouping Factor</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              {dialog === "one_way_anova" && (
                <div className="check-row">
                  <label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Tukey HSD</label>
                  <label><input type="checkbox" checked={opt2} onChange={(e) => setOpt2(e.target.checked)} /> Bonferroni</label>
                  <label><input type="checkbox" checked={opt3} onChange={(e) => setOpt3(e.target.checked)} /> Games-Howell</label>
                </div>
              )}
              {dialog === "kruskal_wallis" && (
                <div className="check-row"><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Include Dunn Post-Hoc (Bonferroni)</label></div>
              )}
            </>
          )}

          {dialog === "two_way_anova" && (
            <>
              <div className="modal-hint">Evaluates two categorical factors and their interaction (Factor A × Factor B) with Type II SS and an Interaction Plot.</div>
              <div className="field"><label>Dependent (Numeric) Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <div className="field-row">
                <div className="field"><label>Factor A (X-Axis)</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Factor B (Lines)</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "one_sample_t" && (
            <>
              <div className="modal-hint">Tests whether a sample mean differs from a hypothesized value (μ₀), reporting t, df, p-value, CI, and Cohen's d.</div>
              <div className="field-row">
                <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={mu0} onChange={(e) => setMu0(e.target.value)} /></div>
              </div>
              <div className="field">
                <label>Alternative Hypothesis (H₁)</label>
                <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                  <option value="two-sided">Two-sided (μ ≠ μ₀)</option>
                  <option value="greater">Right-tailed (μ &gt; μ₀)</option>
                  <option value="less">Left-tailed (μ &lt; μ₀)</option>
                </select>
              </div>
            </>
          )}

          {(dialog === "two_sample_t" || dialog === "mann_whitney" || dialog === "two_variances") && (
            <>
              <div className="modal-hint">
                {dialog === "two_sample_t" && "Compares two independent group means using Levene's test plus Student and Welch t-tests."}
                {dialog === "mann_whitney" && "Nonparametric comparison of two independent groups using Mann-Whitney U."}
                {dialog === "two_variances" && "Tests equality of two group variances using both F-test and robust Levene's test."}
              </div>
              <div className="field-row">
                <div className="field"><label>Test Variable (Numeric)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => loadGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Group 1</label><select value={g1} onChange={(e) => setG1(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
                <div className="field"><label>Group 2</label><select value={g2} onChange={(e) => setG2(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
              </div>
              {dialog === "two_sample_t" && (
                <div className="field">
                  <label>Alternative Hypothesis (H₁)</label>
                  <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                    <option value="two-sided">Two-sided (μ₁ ≠ μ₂)</option>
                    <option value="greater">Right-tailed (μ₁ &gt; μ₂)</option>
                    <option value="less">Left-tailed (μ₁ &lt; μ₂)</option>
                  </select>
                </div>
              )}
            </>
          )}

          {dialog === "one_proportion" && (
            <>
              <div className="modal-hint">Tests whether the observed proportion of a category in a column equals p₀ (Exact Binomial + Wilson CI).</div>
              <div className="field-row">
                <div className="field"><label>Categorical Column</label><select value={colA} onChange={(e) => loadColGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Success Event Value</label><select value={succVal} onChange={(e) => setSuccVal(e.target.value)}>{colGroups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Hypothesized Proportion (p₀)</label><input type="number" step="any" value={p0Str} onChange={(e) => setP0Str(e.target.value)} /></div>
                <div className="field">
                  <label>Alternative (H₁)</label>
                  <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                    <option value="two-sided">Two-sided (p ≠ p₀)</option>
                    <option value="greater">Greater (p &gt; p₀)</option>
                    <option value="less">Less (p &lt; p₀)</option>
                  </select>
                </div>
              </div>
            </>
          )}

          {dialog === "two_proportions" && (
            <>
              <div className="modal-hint">Compares the success proportion of an event across two independent groups directly from your dataset.</div>
              <div className="field-row">
                <div className="field"><label>Outcome Column</label><select value={colA} onChange={(e) => loadColGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Success Event Value</label><select value={succVal} onChange={(e) => setSuccVal(e.target.value)}>{colGroups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => loadGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field">
                  <label>Alternative (H₁)</label>
                  <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                    <option value="two-sided">Two-sided (p₁ ≠ p₂)</option>
                    <option value="greater">Greater (p₁ &gt; p₂)</option>
                    <option value="less">Less (p₁ &lt; p₂)</option>
                  </select>
                </div>
              </div>
              <div className="field-row">
                <div className="field"><label>Group 1</label><select value={g1} onChange={(e) => setG1(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
                <div className="field"><label>Group 2</label><select value={g2} onChange={(e) => setG2(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "one_variance" && (
            <>
              <div className="modal-hint">Tests whether a column's standard deviation differs from a hypothesized σ₀ using the Chi-Square variance test.</div>
              <div className="field-row">
                <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Hypothesized SD (σ₀)</label><input type="number" step="any" value={sigma0Str} onChange={(e) => setSigma0Str(e.target.value)} /></div>
              </div>
              <div className="field">
                <label>Alternative (H₁)</label>
                <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                  <option value="two-sided">Two-sided (σ ≠ σ₀)</option>
                  <option value="greater">Greater (σ &gt; σ₀)</option>
                  <option value="less">Less (σ &lt; σ₀)</option>
                </select>
              </div>
            </>
          )}

          {(dialog === "paired_t" || dialog === "wilcoxon") && (
            <>
              <div className="modal-hint">
                {dialog === "paired_t" ? "Tests whether the mean difference between two paired measurements differs from zero." : "Nonparametric Wilcoxon Signed-Rank test comparing two paired measurements."}
              </div>
              <div className="field-row">
                <div className="field"><label>Variable 1 (Before)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Variable 2 (After)</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              {dialog === "paired_t" && (
                <div className="field">
                  <label>Alternative Hypothesis (H₁)</label>
                  <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                    <option value="two-sided">Two-sided (μ_d ≠ 0)</option>
                    <option value="greater">Right-tailed (μ_d &gt; 0)</option>
                    <option value="less">Left-tailed (μ_d &lt; 0)</option>
                  </select>
                </div>
              )}
            </>
          )}

          {dialog === "summarized_test" && (
            <>
              <div className="modal-hint">Summarized hypothesis calculator: run Z, 1-t, 2-t, 1-Proportion, 2-Proportions, or 1-Variance tests directly from summary numbers.</div>
              <div className="field-row">
                <div className="field">
                  <label>Test Type</label>
                  <select value={sumType} onChange={(e) => setSumType(e.target.value)}>
                    <option value="one_sample_z">1-Sample Z-Test (Known σ)</option>
                    <option value="one_sample_t">1-Sample t-Test</option>
                    <option value="two_sample_t">2-Sample t-Test (Student &amp; Welch)</option>
                    <option value="one_proportion">1-Proportion Exact Test</option>
                    <option value="two_proportions">2-Proportions Pooled z-Test</option>
                    <option value="one_variance">1-Variance Chi-Square Test</option>
                  </select>
                </div>
                <div className="field">
                  <label>Alternative (H₁)</label>
                  <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                    <option value="two-sided">Two-sided (≠)</option>
                    <option value="greater">Greater (&gt;)</option>
                    <option value="less">Less (&lt;)</option>
                  </select>
                </div>
              </div>
              {sumType === "one_sample_z" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample Mean</label><input type="number" step="any" value={sumP.mean} onChange={(e) => setSP("mean", e.target.value)} /></div><div className="field"><label>Known σ</label><input type="number" step="any" value={sumP.sigma} onChange={(e) => setSP("sigma", e.target.value)} /></div><div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={sumP.mu0} onChange={(e) => setSP("mu0", e.target.value)} /></div></div>)}
              {sumType === "one_sample_t" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample Mean</label><input type="number" step="any" value={sumP.mean} onChange={(e) => setSP("mean", e.target.value)} /></div><div className="field"><label>Sample SD</label><input type="number" step="any" value={sumP.sd} onChange={(e) => setSP("sd", e.target.value)} /></div><div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={sumP.mu0} onChange={(e) => setSP("mu0", e.target.value)} /></div></div>)}
              {sumType === "two_sample_t" && (<div className="field-row"><div className="field"><label>N₁</label><input type="number" value={sumP.n1} onChange={(e) => setSP("n1", e.target.value)} /></div><div className="field"><label>N₂</label><input type="number" value={sumP.n2} onChange={(e) => setSP("n2", e.target.value)} /></div><div className="field"><label>Mean₁</label><input type="number" step="any" value={sumP.mean1} onChange={(e) => setSP("mean1", e.target.value)} /></div><div className="field"><label>Mean₂</label><input type="number" step="any" value={sumP.mean2} onChange={(e) => setSP("mean2", e.target.value)} /></div><div className="field"><label>SD₁</label><input type="number" step="any" value={sumP.sd1} onChange={(e) => setSP("sd1", e.target.value)} /></div><div className="field"><label>SD₂</label><input type="number" step="any" value={sumP.sd2} onChange={(e) => setSP("sd2", e.target.value)} /></div></div>)}
              {sumType === "one_proportion" && (<div className="field-row"><div className="field"><label>Successes (X)</label><input type="number" value={sumP.x} onChange={(e) => setSP("x", e.target.value)} /></div><div className="field"><label>Trials (N)</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Hypothesized p₀</label><input type="number" step="any" value={sumP.p0} onChange={(e) => setSP("p0", e.target.value)} /></div></div>)}
              {sumType === "two_proportions" && (<div className="field-row"><div className="field"><label>X₁</label><input type="number" value={sumP.x1} onChange={(e) => setSP("x1", e.target.value)} /></div><div className="field"><label>N₁</label><input type="number" value={sumP.n1} onChange={(e) => setSP("n1", e.target.value)} /></div><div className="field"><label>X₂</label><input type="number" value={sumP.x2} onChange={(e) => setSP("x2", e.target.value)} /></div><div className="field"><label>N₂</label><input type="number" value={sumP.n2} onChange={(e) => setSP("n2", e.target.value)} /></div></div>)}
              {sumType === "one_variance" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample SD (s)</label><input type="number" step="any" value={sumP.sd} onChange={(e) => setSP("sd", e.target.value)} /></div><div className="field"><label>Hypothesized σ₀</label><input type="number" step="any" value={sumP.sigma0} onChange={(e) => setSP("sigma0", e.target.value)} /></div></div>)}
            </>
          )}

          {dialog === "correlation" && (
            <>
              <div className="modal-hint">Computes pairwise Pearson r, Spearman ρ, or Kendall's τ-b correlations with p-values and an interactive Heatmap.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} />
              <div className="field">
                <label>Correlation Method</label>
                <select value={corrMethod} onChange={(e) => setCorrMethod(e.target.value as "pearson" | "spearman" | "kendall")}>
                  <option value="pearson">Pearson r (Linear)</option>
                  <option value="spearman">Spearman ρ (Rank)</option>
                  <option value="kendall">Kendall's τ-b (Ordinal / Ties)</option>
                </select>
              </div>
            </>
          )}

          {dialog === "partial_corr" && (
            <>
              <div className="modal-hint">Measures the linear correlation between X and Y while controlling for one or more confounding variables.</div>
              <div className="field-row">
                <div className="field"><label>Variable X</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Variable Y</label><select value={colB} onChange={(e) => { const next = e.target.value; setColB(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              <TransferBox available={numNames.filter((n) => n !== colA && n !== colB)} selected={selCols.filter((n) => n !== colA && n !== colB)} onChange={setSelCols} rightTitle="Controlling For" />
            </>
          )}

          {dialog === "regression" && (
            <>
              <div className="modal-hint">Fits Ordinary Least Squares (OLS) linear regression with R², ANOVA F, Standardized Beta, VIF, and Durbin-Watson.</div>
              <div className="field"><label>Dependent Variable (Y)</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <TransferBox available={numNames.filter((n) => n !== colA)} selected={selCols.filter((n) => n !== colA)} onChange={setSelCols} rightTitle="Independent Predictors (X)" />
              <div className="check-row"><label><input type="checkbox" checked={saveCols} onChange={(e) => setSaveCols(e.target.checked)} /> Save Predicted (<code>PRE_{colA}</code>) &amp; Residuals (<code>RES_{colA}</code>)</label></div>
            </>
          )}

          {dialog === "logistic" && (
            <>
              <div className="modal-hint">Fits Binary Logistic Regression via Newton-Raphson IRLS, reporting Wald χ², Odds Ratios Exp(B), McFadden R², and Classification Table.</div>
              <div className="field"><label>Binary Dependent Variable (2 Classes)</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <TransferBox available={numNames.filter((n) => n !== colA)} selected={selCols.filter((n) => n !== colA)} onChange={setSelCols} rightTitle="Numeric Predictors (X)" />
            </>
          )}

          {dialog === "reliability" && (
            <>
              <div className="modal-hint">Computes Cronbach's Alpha (α), Corrected Item-Total Correlations, and "Alpha if Item Deleted".</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Scale Items (≥2)" />
            </>
          )}

          {dialog === "factor_pca" && (
            <>
              <div className="modal-hint">Principal Component / Factor Analysis with KMO, Bartlett's Test, Scree Plot, Communalities (h²), and Varimax Rotation.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Variables (≥3)" />
              <div className="field-row">
                <div className="field"><label>Fixed Factors (Blank = Kaiser &gt; 1)</label><input type="number" min={1} max={10} value={nFactors} onChange={(e) => setNFactors(e.target.value)} placeholder="Auto (Eigenvalue ≥ 1)" /></div>
                <div className="check-row" style={{ alignItems: "center" }}><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Varimax Orthogonal Rotation</label></div>
              </div>
            </>
          )}

          {dialog === "kmeans" && (
            <>
              <div className="modal-hint">Partitions observations into K standardized clusters with Silhouette quality score, Cluster Centers, and 2D Cluster Scatter.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Clustering Features (≥2)" />
              <div className="field-row">
                <div className="field"><label>Number of Clusters (K)</label><input type="number" min={2} max={12} value={kClusters} onChange={(e) => setKClusters(e.target.value)} /></div>
                <div className="check-row" style={{ alignItems: "center" }}><label><input type="checkbox" checked={saveCols} onChange={(e) => setSaveCols(e.target.checked)} /> Save <code>Cluster_K{kClusters}</code> to Data View</label></div>
              </div>
            </>
          )}

          {dialog === "chisquare" && (
            <>
              <div className="modal-hint">Builds a contingency crosstabulation and runs Pearson's Chi-Square test of independence with Cramér's V.</div>
              <div className="field-row">
                <div className="field"><label>Row Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Column Variable</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              <div className="check-row"><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Show Expected Counts table</label></div>
            </>
          )}

          {dialog === "gof_chisquare" && (
            <>
              <div className="modal-hint">Tests whether observed category frequencies match equal or custom expected proportions.</div>
              <div className="field"><label>Categorical Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <div className="field"><label>Expected Proportions (Optional, e.g. 0.25, 0.25, 0.25, 0.25)</label><input value={expectedStr} onChange={(e) => setExpectedStr(e.target.value)} placeholder="Leave blank for equal proportions" /></div>
            </>
          )}

          {dialog === "friedman" && (
            <>
              <div className="modal-hint">Nonparametric test for 3+ repeated/related numeric measurements, reporting Friedman χ² and Kendall's W.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Repeated Measurements (≥3)" />
            </>
          )}

          {dialog === "mcnemar" && (
            <>
              <div className="modal-hint">Tests marginal homogeneity on paired 2×2 binary variables (Yates χ² + Exact Binomial p-value).</div>
              <div className="field-row">
                <div className="field"><label>Binary Variable 1</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Binary Variable 2</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "probability" && (
            <>
              <div className="modal-hint">Compute CDF, Right-Tail, PDF/PMF, or Inverse Critical Values with an interactive distribution curve.</div>
              <div className="field-row">
                <div className="field">
                  <label>Distribution</label>
                  <select value={distName} onChange={(e) => setDistName(e.target.value)}>
                    <option value="normal">Normal (μ, σ)</option>
                    <option value="t">Student's t (df)</option>
                    <option value="chi2">Chi-Square (df)</option>
                    <option value="f">F Distribution (df₁, df₂)</option>
                    <option value="binom">Binomial (n, p)</option>
                    <option value="poisson">Poisson (λ)</option>
                  </select>
                </div>
                <div className="field">
                  <label>Calculation Mode</label>
                  <select value={probMode} onChange={(e) => setProbMode(e.target.value as "cdf" | "inv")}>
                    <option value="cdf">Cumulative Probability P(X ≤ x)</option>
                    <option value="inv">Inverse Critical Value (Quantile)</option>
                  </select>
                </div>
              </div>
              <div className="field-row">
                <div className="field"><label>{probMode === "cdf" ? "Value (x)" : "Probability (0 < p < 1)"}</label><input type="number" step="any" value={probVal} onChange={(e) => setProbVal(e.target.value)} /></div>
                {distName === "normal" && (<><div className="field"><label>Mean (μ)</label><input type="number" step="any" value={distP.mu} onChange={(e) => setDP("mu", e.target.value)} /></div><div className="field"><label>SD (σ)</label><input type="number" step="any" value={distP.sigma} onChange={(e) => setDP("sigma", e.target.value)} /></div></>)}
                {(distName === "t" || distName === "chi2") && <div className="field"><label>df</label><input type="number" step="any" value={distP.df} onChange={(e) => setDP("df", e.target.value)} /></div>}
                {distName === "f" && (<><div className="field"><label>df₁</label><input type="number" step="any" value={distP.df1} onChange={(e) => setDP("df1", e.target.value)} /></div><div className="field"><label>df₂</label><input type="number" step="any" value={distP.df2} onChange={(e) => setDP("df2", e.target.value)} /></div></>)}
                {distName === "binom" && (<><div className="field"><label>Trials (n)</label><input type="number" value={distP.n} onChange={(e) => setDP("n", e.target.value)} /></div><div className="field"><label>Prob (p)</label><input type="number" step="any" value={distP.p} onChange={(e) => setDP("p", e.target.value)} /></div></>)}
                {distName === "poisson" && <div className="field"><label>Rate (λ)</label><input type="number" step="any" value={distP.lam} onChange={(e) => setDP("lam", e.target.value)} /></div>}
              </div>
            </>
          )}

          {dialog === "power" && (
            <>
              <div className="modal-hint">Computes required sample size (N) or achieved statistical power (1 − β) with an interactive Power Curve.</div>
              <div className="field-row">
                <div className="field"><label>Test Type</label><select value={pwTest} onChange={(e) => setPwTest(e.target.value)}><option value="two_sample_t">2-Sample Independent t-Test</option><option value="one_sample_t">1-Sample t-Test</option></select></div>
                <div className="field"><label>Solve For</label><select value={pwSolve} onChange={(e) => setPwSolve(e.target.value as "n" | "power")}><option value="n">Required Sample Size (N)</option><option value="power">Achieved Power (1 − β)</option></select></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Effect Size (Cohen's d)</label><input type="number" step="any" value={pwEffect} onChange={(e) => setPwEffect(e.target.value)} /></div>
                {pwSolve === "n" ? (
                  <div className="field"><label>Target Power (e.g. 0.80)</label><input type="number" step="any" value={pwTarget} onChange={(e) => setPwTarget(e.target.value)} /></div>
                ) : (
                  <div className="field"><label>Sample Size per Group (n)</label><input type="number" value={pwN} onChange={(e) => setPwN(e.target.value)} /></div>
                )}
              </div>
            </>
          )}

          {dialog === "process_capability" && (
            <>
              <div className="modal-hint">Evaluates process capability (Cp, Cpk, Pp, Ppk, Cpm) and expected PPM against engineering specification limits (LSL / USL).</div>
              <div className="field-row">
                <div className="field"><label>Measurement Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field">
                  <label>Subgroup Size (1 = Individuals MR̄/d₂)</label>
                  <input type="number" min={1} max={10} value={spcSubgroup} onChange={(e) => setSpcSubgroup(e.target.value)} />
                </div>
              </div>
              <div className="field-row">
                <div className="field"><label>Lower Spec Limit (LSL)</label><input type="number" step="any" placeholder="e.g. 9.8" value={capLsl} onChange={(e) => setCapLsl(e.target.value)} /></div>
                <div className="field"><label>Target (Optional)</label><input type="number" step="any" placeholder="e.g. 10.0" value={capTarget} onChange={(e) => setCapTarget(e.target.value)} /></div>
                <div className="field"><label>Upper Spec Limit (USL)</label><input type="number" step="any" placeholder="e.g. 10.2" value={capUsl} onChange={(e) => setCapUsl(e.target.value)} /></div>
              </div>
            </>
          )}

          {dialog === "xbar_r_chart" && (
            <>
              <div className="modal-hint">Builds Minitab-style X-bar (Subgroup Means) and R (Subgroup Ranges) SPC Control Charts using ASTM E2587 constants (A₂, D₃, D₄, d₂).</div>
              <div className="field-row">
                <div className="field"><label>Measurement Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Subgroup Size (2–10)</label><input type="number" min={2} max={10} value={spcSubgroup} onChange={(e) => setSpcSubgroup(e.target.value)} /></div>
              </div>
            </>
          )}

          {dialog === "repeated_anova" && (
            <>
              <div className="modal-hint">One-Way Within-Subjects Repeated Measures ANOVA with Greenhouse-Geisser ε correction, Partial η², Bonferroni pairwise tests, and 95% CI Profile Plot.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Repeated Measures (≥2)" />
            </>
          )}

          {dialog === "kaplan_meier" && (
            <>
              <div className="modal-hint">Estimates Kaplan-Meier survival curves S(t) with Greenwood SE, Median Survival, RMST, and Mantel-Cox Log-Rank test across groups.</div>
              <div className="field-row">
                <div className="field"><label>Time Variable (t ≥ 0)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Event / Status Column</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Event Occurred Code (Others = Censored)</label><input value={kmEventVal} onChange={(e) => setKmEventVal(e.target.value)} placeholder="1" /></div>
                <div className="field">
                  <label>Group / Factor (Optional — Enables Log-Rank)</label>
                  <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                    <option value="">(None — Single Overall Curve)</option>
                    {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </div>
              </div>
            </>
          )}

          {/* DATA & TRANSFORM DIALOGS */}
          {dialog === "t_compute" && (
            <>
              <div className="modal-hint">Create a new numeric column from a formula (+ - * / ^ ( ), abs, sqrt, ln, log10, exp, round).</div>
              <div className="field"><label>Target Variable Name</label><input value={trTarget} onChange={(e) => setTrTarget(e.target.value)} /></div>
              <div className="field"><label>Formula Expression</label><input value={trFormula} onChange={(e) => setTrFormula(e.target.value)} /></div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>Available numeric columns: {numNames.join(", ")}</div>
            </>
          )}

          {dialog === "t_recode" && (
            <>
              <div className="modal-hint">Map discrete values or numeric ranges (one rule per line: <code>old -&gt; new</code> or <code>min..max -&gt; label</code>).</div>
              <div className="field-row">
                <div className="field"><label>Source Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Target Column Name</label><input value={trTarget} onChange={(e) => setTrTarget(e.target.value)} /></div>
              </div>
              <div className="field"><label>Recode Rules</label><textarea rows={4} style={{ padding: 8, borderRadius: 6, border: "1px solid var(--border-strong)", background: "var(--surface)", color: "var(--text)", fontFamily: "Consolas, monospace" }} value={trRules} onChange={(e) => setTrRules(e.target.value)} /></div>
            </>
          )}

          {dialog === "t_reverse_code" && (
            <>
              <div className="modal-hint">Reverse-codes Likert / survey items via <code>(Min + Max) − x</code> (e.g. 1–5 becomes 5–1) while preserving missing codes. Undo supported.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Items to Reverse Code" />
              <div className="field-row">
                <div className="field"><label>Scale Minimum</label><input type="number" step="any" value={revMin} onChange={(e) => setRevMin(e.target.value)} /></div>
                <div className="field"><label>Scale Maximum</label><input type="number" step="any" value={revMax} onChange={(e) => setRevMax(e.target.value)} /></div>
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("5"); }}>1–5 Likert</button>
                <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("7"); }}>1–7 Likert</button>
                <button type="button" className="tb-btn" onClick={() => { setRevMin("0"); setRevMax("4"); }}>0–4 Scale</button>
                <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("10"); }}>1–10 Scale</button>
              </div>
              <div className="check-row">
                <label><input type="checkbox" checked={revInPlace} onChange={(e) => setRevInPlace(e.target.checked)} /> Overwrite columns in-place (unchecked creates <code>REV_&lt;var&gt;</code>)</label>
              </div>
            </>
          )}

          {dialog === "t_sort" && (
            <>
              <div className="modal-hint">Sort all rows in the dataset by a column (Undo supported).</div>
              <div className="field-row">
                <div className="field"><label>Sort By Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Direction</label><select value={trAsc ? "asc" : "desc"} onChange={(e) => setTrAsc(e.target.value === "asc")}><option value="asc">Ascending</option><option value="desc">Descending</option></select></div>
              </div>
            </>
          )}

          {dialog === "t_find_replace" && (
            <>
              <div className="modal-hint">Search and replace values across one column or the entire dataset (Undo supported).</div>
              <div className="field">
                <label>Scope Column</label>
                <select value={colA} onChange={(e) => setColA(e.target.value)}>
                  <option value="">(All Columns)</option>
                  {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
              <div className="field-row">
                <div className="field"><label>Find</label><input value={findTxt} onChange={(e) => setFindTxt(e.target.value)} placeholder="Text or number" /></div>
                <div className="field"><label>Replace With</label><input value={replTxt} onChange={(e) => setReplTxt(e.target.value)} placeholder="Replacement" /></div>
              </div>
            </>
          )}

          {dialog === "t_remove_dups" && (
            <>
              <div className="modal-hint">Removes duplicate rows based on selected columns (leave empty to match across all columns).</div>
              <TransferBox available={allNames} selected={selCols} onChange={setSelCols} rightTitle="Key Columns (Empty = All)" />
            </>
          )}

          {(dialog === "t_standardize" || dialog === "t_rank" || dialog === "t_ln" || dialog === "t_sqrt") && (
            <>
              <div className="modal-hint">
                {dialog === "t_standardize" && "Creates standardized Z-Score columns (Z_<var>) with mean = 0 and SD = 1."}
                {dialog === "t_rank" && "Assigns average ranks (RANK_<var>) to each selected numeric variable."}
                {dialog === "t_ln" && "Applies Natural Logarithm ln(x) creating LN_<var> columns."}
                {dialog === "t_sqrt" && "Applies Square Root √x creating SQRT_<var> columns."}
              </div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Transform" />
            </>
          )}

          {dialog === "t_impute" && (
            <>
              <div className="modal-hint">Fills missing cells with column Mean, Median, or a constant value.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Impute" />
              <div className="field-row">
                <div className="field"><label>Strategy</label><select value={trStrat} onChange={(e) => setTrStrat(e.target.value)}><option value="mean">Column Mean</option><option value="median">Column Median</option><option value="constant">Constant Value</option></select></div>
                {trStrat === "constant" && <div className="field"><label>Constant Value</label><input type="number" step="any" value={trConst} onChange={(e) => setTrConst(e.target.value)} /></div>}
              </div>
            </>
          )}

          {dialog === "t_stack" && (
            <>
              <div className="modal-hint">Stacks multiple numeric columns into two long-format columns (Group + Value). Undo restores original table.</div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Stack (≥2)" />
              <div className="field-row">
                <div className="field"><label>Group Column Name</label><input value={stackGrpName} onChange={(e) => setStackGrpName(e.target.value)} /></div>
                <div className="field"><label>Value Column Name</label><input value={stackValName} onChange={(e) => setStackValName(e.target.value)} /></div>
              </div>
            </>
          )}

          {dialog === "t_unstack" && (
            <>
              <div className="modal-hint">Splits one numeric column into separate wide columns by a grouping variable (Undo supported).</div>
              <div className="field-row">
                <div className="field"><label>Numeric Value Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
                <div className="field"><label>Grouping Column</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              </div>
            </>
          )}

          {dialog === "t_aggregate" && (
            <>
              <div className="modal-hint">Summarizes the dataset into one row per group with N, Mean, and SD for each chosen numeric variable (Undo supported).</div>
              <div className="field"><label>Break (Grouping) Variable</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
              <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Variables to Summarize" />
            </>
          )}

          {dialog === "value_labels" && (
            <>
              <div className="modal-hint">Map numeric/text codes (e.g. 1, 2) to readable labels (e.g. Male, Female).</div>
              <div className="field-row">
                <div className="field"><label>Code</label><input value={vlCode} onChange={(e) => setVlCode(e.target.value)} placeholder="1" /></div>
                <div className="field"><label>Label</label><input value={vlText} onChange={(e) => setVlText(e.target.value)} placeholder="Male" /></div>
              </div>
              <button type="button" className="tb-btn" onClick={() => { if (!vlCode.trim() || !vlText.trim()) return; setVlMap((p) => ({ ...p, [vlCode.trim()]: vlText.trim() })); setVlCode(""); setVlText(""); }}>+ Add Mapping</button>
              <div style={{ maxHeight: 160, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
                {Object.entries(vlMap).map(([k, l]) => (
                  <div key={k} style={{ display: "flex", justifyContent: "space-between", padding: "4px 8px", border: "1px solid var(--border)", borderRadius: 6 }}>
                    <span><strong>{k}</strong> → {l}</span>
                    <button type="button" className="tb-btn" onClick={() => setVlMap((p) => { const c = { ...p }; delete c[k]; return c; })}>Remove</button>
                  </div>
                ))}
              </div>
            </>
          )}

          {/* IN-DIALOG ALPHA PICKER FOR EVERY RELEVANT TEST/CI POP-UP */}
          {DIALOGS_WITH_ALPHA.has(dialog) && (
            <AlphaPicker value={alphaStr} onChange={setAlphaStr} />
          )}
        </div>

        <div className="modal-foot">
          <button className="tb-btn" onClick={onClose}>Cancel</button>
          <button className="tb-btn primary" onClick={handleOk}>{dialog.startsWith("t_") || dialog.startsWith("d_") ? "Apply" : "Run"}</button>
        </div>
      </div>
    </div>
  );
}

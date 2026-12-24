import { useEffect, useLayoutEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { api, type ExternalFileInfo } from "../../api";
import type { AnalysisResult, DatasetMetaDto, DialogKind, VariableMeta } from "../../types";
import { DIALOGS_WITH_ALPHA } from "./catalog";
import { beforeAfter, dependent, itemSeries, startingChoices } from "./defaults";

export interface DialogProps {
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

export interface DialogFormState {
  numVars: VariableMeta[];
  numNames: string[];
  allNames: string[];
  catVars: VariableMeta[];
  allVars: VariableMeta[];
  meta: DatasetMetaDto | null;
  vlIdx: number;

  alphaStr: string;
  setAlphaStr: Dispatch<SetStateAction<string>>;
  selCols: string[];
  setSelCols: Dispatch<SetStateAction<string[]>>;
  colA: string;
  setColA: Dispatch<SetStateAction<string>>;
  colB: string;
  setColB: Dispatch<SetStateAction<string>>;
  grpCol: string;
  setGrpCol: Dispatch<SetStateAction<string>>;
  groups: [string, string][];
  colGroups: [string, string][];
  g1: string;
  setG1: Dispatch<SetStateAction<string>>;
  g2: string;
  setG2: Dispatch<SetStateAction<string>>;
  succVal: string;
  setSuccVal: Dispatch<SetStateAction<string>>;
  alt: "two-sided" | "greater" | "less";
  setAlt: Dispatch<SetStateAction<"two-sided" | "greater" | "less">>;
  mu0: string;
  setMu0: Dispatch<SetStateAction<string>>;
  p0Str: string;
  setP0Str: Dispatch<SetStateAction<string>>;
  sigma0Str: string;
  setSigma0Str: Dispatch<SetStateAction<string>>;
  freqChart: "bar" | "pie" | "histogram" | "none";
  setFreqChart: Dispatch<SetStateAction<"bar" | "pie" | "histogram" | "none">>;
  freqDisplayTables: boolean;
  setFreqDisplayTables: Dispatch<SetStateAction<boolean>>;
  descMetrics: string[];
  setDescMetrics: Dispatch<SetStateAction<string[]>>;
  freqStats: string[];
  setFreqStats: Dispatch<SetStateAction<string[]>>;
  corrMethod: "pearson" | "spearman" | "kendall";
  setCorrMethod: Dispatch<SetStateAction<"pearson" | "spearman" | "kendall">>;
  opt1: boolean;
  setOpt1: Dispatch<SetStateAction<boolean>>;
  opt2: boolean;
  setOpt2: Dispatch<SetStateAction<boolean>>;
  opt3: boolean;
  setOpt3: Dispatch<SetStateAction<boolean>>;
  opt4: boolean;
  setOpt4: Dispatch<SetStateAction<boolean>>;
  opt5: boolean;
  setOpt5: Dispatch<SetStateAction<boolean>>;
  anovaLsd: boolean;
  setAnovaLsd: Dispatch<SetStateAction<boolean>>;
  anovaScheffe: boolean;
  setAnovaScheffe: Dispatch<SetStateAction<boolean>>;
  anovaTamhane: boolean;
  setAnovaTamhane: Dispatch<SetStateAction<boolean>>;
  anovaDunnett: boolean;
  setAnovaDunnett: Dispatch<SetStateAction<boolean>>;
  anovaDunnettCtrl: string;
  setAnovaDunnettCtrl: Dispatch<SetStateAction<string>>;
  anovaDunnettSide: "two-sided" | "less" | "greater";
  setAnovaDunnettSide: Dispatch<SetStateAction<"two-sided" | "less" | "greater">>;
  anovaDuncan: boolean;
  setAnovaDuncan: Dispatch<SetStateAction<boolean>>;
  anovaLeveneMethod: "mean" | "median" | "both";
  setAnovaLeveneMethod: Dispatch<SetStateAction<"mean" | "median" | "both">>;
  anovaDescriptives: boolean;
  setAnovaDescriptives: Dispatch<SetStateAction<boolean>>;
  anovaHomogeneity: boolean;
  setAnovaHomogeneity: Dispatch<SetStateAction<boolean>>;
  anovaWelch: boolean;
  setAnovaWelch: Dispatch<SetStateAction<boolean>>;
  anovaBrownForsythe: boolean;
  setAnovaBrownForsythe: Dispatch<SetStateAction<boolean>>;
  anovaMeansPlot: boolean;
  setAnovaMeansPlot: Dispatch<SetStateAction<boolean>>;
  anovaMissingMode: "analysis" | "listwise";
  setAnovaMissingMode: Dispatch<SetStateAction<"analysis" | "listwise">>;
  pAdjust: "none" | "bonferroni" | "holm" | "fdr";
  setPAdjust: Dispatch<SetStateAction<"none" | "bonferroni" | "holm" | "fdr">>;
  saveCols: boolean;
  setSaveCols: Dispatch<SetStateAction<boolean>>;
  regRobustSe: boolean;
  setRegRobustSe: Dispatch<SetStateAction<boolean>>;
  hierBlocks: string[][];
  setHierBlocks: Dispatch<SetStateAction<string[][]>>;
  hierActiveBlock: number;
  setHierActiveBlock: Dispatch<SetStateAction<number>>;
  expectedStr: string;
  setExpectedStr: Dispatch<SetStateAction<string>>;
  catRefLevels: Record<string, string>;
  setCatRefLevels: Dispatch<SetStateAction<Record<string, string>>>;
  catLevelOptions: Record<string, [string, string][]>;

  nFactors: string;
  setNFactors: Dispatch<SetStateAction<string>>;
  kClusters: string;
  setKClusters: Dispatch<SetStateAction<string>>;
  pwTest: string;
  setPwTest: Dispatch<SetStateAction<string>>;
  pwSolve: "n" | "power" | "effect";
  setPwSolve: Dispatch<SetStateAction<"n" | "power" | "effect">>;
  pwEffect: string;
  setPwEffect: Dispatch<SetStateAction<string>>;
  pwTarget: string;
  setPwTarget: Dispatch<SetStateAction<string>>;
  pwN: string;
  setPwN: Dispatch<SetStateAction<string>>;
  pwTail: "two-sided" | "one-sided";
  setPwTail: Dispatch<SetStateAction<"two-sided" | "one-sided">>;
  pwGroups: string;
  setPwGroups: Dispatch<SetStateAction<string>>;
  pwDf: string;
  setPwDf: Dispatch<SetStateAction<string>>;
  tsMa: string;
  setTsMa: Dispatch<SetStateAction<string>>;
  tsFc: string;
  setTsFc: Dispatch<SetStateAction<string>>;

  revMin: string;
  setRevMin: Dispatch<SetStateAction<string>>;
  revMax: string;
  setRevMax: Dispatch<SetStateAction<string>>;
  revInPlace: boolean;
  setRevInPlace: Dispatch<SetStateAction<boolean>>;
  capLsl: string;
  setCapLsl: Dispatch<SetStateAction<string>>;
  capUsl: string;
  setCapUsl: Dispatch<SetStateAction<string>>;
  capTarget: string;
  setCapTarget: Dispatch<SetStateAction<string>>;
  spcSubgroup: string;
  setSpcSubgroup: Dispatch<SetStateAction<string>>;
  kmEventVal: string;
  setKmEventVal: Dispatch<SetStateAction<string>>;
  mergeFile: ExternalFileInfo | null;
  setMergeFile: Dispatch<SetStateAction<ExternalFileInfo | null>>;
  mergeMode: "left_join" | "inner_join" | "append";
  setMergeMode: Dispatch<SetStateAction<"left_join" | "inner_join" | "append">>;
  mergeLeftKey: string;
  setMergeLeftKey: Dispatch<SetStateAction<string>>;
  mergeRightKey: string;
  setMergeRightKey: Dispatch<SetStateAction<string>>;
  attrSizeCol: string;
  setAttrSizeCol: Dispatch<SetStateAction<string>>;
  attrConstSize: string;
  setAttrConstSize: Dispatch<SetStateAction<string>>;
  gageTol: string;
  setGageTol: Dispatch<SetStateAction<string>>;
  doeOrder: "1" | "2";
  setDoeOrder: Dispatch<SetStateAction<"1" | "2">>;

  trTarget: string;
  setTrTarget: Dispatch<SetStateAction<string>>;
  trFormula: string;
  setTrFormula: Dispatch<SetStateAction<string>>;
  trRules: string;
  setTrRules: Dispatch<SetStateAction<string>>;
  trAsc: boolean;
  setTrAsc: Dispatch<SetStateAction<boolean>>;
  trOp: string;
  setTrOp: Dispatch<SetStateAction<string>>;
  trVal: string;
  setTrVal: Dispatch<SetStateAction<string>>;
  trStrat: string;
  setTrStrat: Dispatch<SetStateAction<string>>;
  trConst: string;
  setTrConst: Dispatch<SetStateAction<string>>;
  findTxt: string;
  setFindTxt: Dispatch<SetStateAction<string>>;
  replTxt: string;
  setReplTxt: Dispatch<SetStateAction<string>>;
  stackValName: string;
  setStackValName: Dispatch<SetStateAction<string>>;
  stackGrpName: string;
  setStackGrpName: Dispatch<SetStateAction<string>>;

  outMethod: "iqr" | "zscore" | "mad";
  setOutMethod: Dispatch<SetStateAction<"iqr" | "zscore" | "mad">>;
  outThresh: string;
  setOutThresh: Dispatch<SetStateAction<string>>;
  outAction: "flag" | "filter_remove" | "set_missing" | "winsorize";
  setOutAction: Dispatch<SetStateAction<"flag" | "filter_remove" | "set_missing" | "winsorize">>;
  txtTrim: boolean;
  setTxtTrim: Dispatch<SetStateAction<boolean>>;
  txtCollapse: boolean;
  setTxtCollapse: Dispatch<SetStateAction<boolean>>;
  txtCase: "none" | "lower" | "upper" | "title";
  setTxtCase: Dispatch<SetStateAction<"none" | "lower" | "upper" | "title">>;
  splitDelim: string;
  setSplitDelim: Dispatch<SetStateAction<string>>;
  splitMaxParts: string;
  setSplitMaxParts: Dispatch<SetStateAction<string>>;
  splitTrim: boolean;
  setSplitTrim: Dispatch<SetStateAction<boolean>>;
  textNames: string[];

  sumType: string;
  setSumType: Dispatch<SetStateAction<string>>;
  sumP: Record<string, string>;
  setSP: (k: string, v: string) => void;
  distName: string;
  setDistName: Dispatch<SetStateAction<string>>;
  probMode: "cdf" | "inv";
  setProbMode: Dispatch<SetStateAction<"cdf" | "inv">>;
  probVal: string;
  setProbVal: (v: string) => void;
  distP: Record<string, string>;
  setDP: (k: string, v: string) => void;

  vlMap: Record<string, string>;
  setVlMap: Dispatch<SetStateAction<Record<string, string>>>;
  vlCode: string;
  setVlCode: Dispatch<SetStateAction<string>>;
  vlText: string;
  setVlText: Dispatch<SetStateAction<string>>;

  /** Column and tested value of the last one-sample t / one-variance run. */
  lastTest: { current: Record<string, { column: string; value: string }> };
  parsedAlpha: number | null;
  loadGroups: (gc: string) => Promise<void>;
  loadColGroups: (col: string) => Promise<void>;
  pickMergeFile: () => Promise<void>;
  clearActiveSelectCases: () => Promise<void>;
  clearActiveSplitFile: () => Promise<void>;
}

// Ready examples for the built-in sample; with the user's own data these boxes start empty.
const SAMPLE_VALUE = "20000";
const SAMPLE_FORMULA = "Claim_Amount / Premium";
const SAMPLE_RULES = "0..35 -> Young\n36..100 -> Senior";

type NumberField = [key: string, name: string, whole?: "whole"];

const SUMMARY_FIELDS: Record<string, NumberField[]> = {
  one_sample_z: [["n", "N", "whole"], ["mean", "the sample mean"], ["sigma", "the known σ"], ["mu0", "the test value (μ₀)"]],
  one_sample_t: [["n", "N", "whole"], ["mean", "the sample mean"], ["sd", "the sample SD"], ["mu0", "the test value (μ₀)"]],
  two_sample_t: [["n1", "N₁", "whole"], ["n2", "N₂", "whole"], ["mean1", "Mean₁"], ["mean2", "Mean₂"], ["sd1", "SD₁"], ["sd2", "SD₂"]],
  one_proportion: [["x", "the number of successes (X)", "whole"], ["n", "the number of trials (N)", "whole"], ["p0", "the hypothesized proportion (p₀)"]],
  two_proportions: [["x1", "X₁", "whole"], ["n1", "N₁", "whole"], ["x2", "X₂", "whole"], ["n2", "N₂", "whole"]],
  one_variance: [["n", "N", "whole"], ["sd", "the sample SD (s)"], ["sigma0", "the hypothesized σ₀"]],
};

const DISTRIBUTION_FIELDS: Record<string, NumberField[]> = {
  normal: [["mu", "the mean (μ)"], ["sigma", "the SD (σ)"]],
  t: [["df", "the degrees of freedom (df)"]],
  chi2: [["df", "the degrees of freedom (df)"]],
  f: [["df1", "df₁"], ["df2", "df₂"]],
  binom: [["n", "the number of trials (n)", "whole"], ["p", "the probability (p)"]],
  poisson: [["lam", "the rate (λ)"]],
};

/** What the boxes in use hold, or a message naming the first one that is blank or not usable. */
function readNumbers(values: Record<string, string>, fields: NumberField[]): Record<string, number> | string {
  const out: Record<string, number> = {};
  for (const [key, name, whole] of fields) {
    const raw = (values[key] ?? "").trim();
    const v = raw === "" ? NaN : Number(raw);
    if (!Number.isFinite(v)) return `Enter ${name} first.`;
    if (whole && !Number.isInteger(v)) return `Enter a whole number for ${name.replace(/^the /, "")}.`;
    out[key] = v;
  }
  return out;
}

export function useDialogFormState(props: DialogProps): DialogFormState {
  const { dialog, defaultAlpha, meta, allVars, vlIdx, onClose, onTransformed, notify } = props;

  const numVars = allVars.filter((v) => v.var_type === "Numeric");
  const numNames = numVars.map((v) => v.name);
  const textNames = allVars.filter((v) => v.var_type === "Text").map((v) => v.name);
  const allNames = allVars.map((v) => v.name);
  const catVars = allVars.filter((v) => Object.keys(v.value_labels).length > 0 || v.var_type === "Text");
  const start = startingChoices(allVars);
  const defaultNum = (pref: string, fallbackIdx = 0) =>
    numNames.find((n) => n === pref) ?? start.measured[fallbackIdx] ?? start.measured[0] ?? "";
  const defaultCat = (pref: string, fallbackIdx = 0) =>
    allNames.find((n) => n === pref) ?? start.group[fallbackIdx] ?? start.group[0] ?? "";
  /** The built-in insurance sample is open: only then do sample formulas and values make sense. */
  const isSample = ["Claim_Amount", "Premium", "Age"].every((c) => numNames.includes(c));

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
  const [mu0, setMu0] = useState("");
  const [p0Str, setP0Str] = useState("0.5");
  const [sigma0Str, setSigma0Str] = useState("");
  const lastTest = useRef<Record<string, { column: string; value: string }>>({});
  const [freqChart, setFreqChart] = useState<"bar" | "pie" | "histogram" | "none">("bar");
  const [freqDisplayTables, setFreqDisplayTables] = useState(true);
  const [descMetrics, setDescMetrics] = useState<string[]>(["min", "max", "mean", "std"]);
  const [freqStats, setFreqStats] = useState<string[]>([]);
  const [corrMethod, setCorrMethod] = useState<"pearson" | "spearman" | "kendall">("pearson");
  const [opt1, setOpt1] = useState(true);
  const [opt2, setOpt2] = useState(true);
  const [opt3, setOpt3] = useState(true);
  const [opt4, setOpt4] = useState(false);
  const [opt5, setOpt5] = useState(false);
  const [anovaLsd, setAnovaLsd] = useState(false);
  const [anovaScheffe, setAnovaScheffe] = useState(false);
  const [anovaTamhane, setAnovaTamhane] = useState(false);
  const [anovaDunnett, setAnovaDunnett] = useState(false);
  const [anovaDunnettCtrl, setAnovaDunnettCtrl] = useState("");
  const [anovaDunnettSide, setAnovaDunnettSide] = useState<"two-sided" | "less" | "greater">("two-sided");
  const [anovaDuncan, setAnovaDuncan] = useState(false);
  const [anovaLeveneMethod, setAnovaLeveneMethod] = useState<"mean" | "median" | "both">("mean");
  const [anovaDescriptives, setAnovaDescriptives] = useState(true);
  const [anovaHomogeneity, setAnovaHomogeneity] = useState(true);
  const [anovaWelch, setAnovaWelch] = useState(true);
  const [anovaBrownForsythe, setAnovaBrownForsythe] = useState(false);
  const [anovaMeansPlot, setAnovaMeansPlot] = useState(false);
  const [anovaMissingMode, setAnovaMissingMode] = useState<"analysis" | "listwise">("analysis");
  const [pAdjust, setPAdjust] = useState<"none" | "bonferroni" | "holm" | "fdr">("none");
  const [saveCols, setSaveCols] = useState(false);
  const [regRobustSe, setRegRobustSe] = useState(false);
  const [hierBlocks, setHierBlocks] = useState<string[][]>([[], []]);
  const [hierActiveBlock, setHierActiveBlock] = useState(0);
  const [expectedStr, setExpectedStr] = useState("");
  const [catRefLevels, setCatRefLevels] = useState<Record<string, string>>({});
  const [catLevelOptions, setCatLevelOptions] = useState<Record<string, [string, string][]>>({});

  // Phase 3 / 4 specific states
  const [nFactors, setNFactors] = useState("");
  const [kClusters, setKClusters] = useState("3");
  const [pwTest, setPwTest] = useState("two_sample_t");
  const [pwSolve, setPwSolve] = useState<"n" | "power" | "effect">("n");
  const [pwEffect, setPwEffect] = useState("0.5");
  const [pwTarget, setPwTarget] = useState("0.80");
  const [pwN, setPwN] = useState("30");
  const [pwTail, setPwTail] = useState<"two-sided" | "one-sided">("two-sided");
  const [pwGroups, setPwGroups] = useState("3");
  const [pwDf, setPwDf] = useState("1");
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
  const [doeOrder, setDoeOrder] = useState<"1" | "2">("2");

  // Transform / Data states
  const [trTarget, setTrTarget] = useState("");
  const [trFormula, setTrFormula] = useState("");
  const [trRules, setTrRules] = useState("");
  const [trAsc, setTrAsc] = useState(true);
  const [trOp, setTrOp] = useState(">");
  const [trVal, setTrVal] = useState("");
  const [trStrat, setTrStrat] = useState("mean");
  const [trConst, setTrConst] = useState("0");
  const [findTxt, setFindTxt] = useState("");
  const [replTxt, setReplTxt] = useState("");
  const [stackValName, setStackValName] = useState("Value");
  const [stackGrpName, setStackGrpName] = useState("Source");

  // v0.3 Data Wrangling states
  const [outMethod, setOutMethod] = useState<"iqr" | "zscore" | "mad">("iqr");
  const [outThresh, setOutThresh] = useState("1.5");
  const [outAction, setOutAction] = useState<"flag" | "filter_remove" | "set_missing" | "winsorize">("flag");
  const [txtTrim, setTxtTrim] = useState(true);
  const [txtCollapse, setTxtCollapse] = useState(true);
  const [txtCase, setTxtCase] = useState<"none" | "lower" | "upper" | "title">("none");
  const [splitDelim, setSplitDelim] = useState(",");
  const [splitMaxParts, setSplitMaxParts] = useState("2");
  const [splitTrim, setSplitTrim] = useState(true);

  // Summarized test & Probability
  const [sumType, setSumType] = useState("one_sample_t");
  const [sumP, setSumP] = useState<Record<string, string>>({
    n: "25", mean: "54", sd: "8", sigma: "10", mu0: "50",
    n1: "30", mean1: "82", sd1: "10", n2: "32", mean2: "76", sd2: "11",
    x: "41", p0: "0.5", x1: "17", x2: "24", sigma0: "4000",
  });
  const [distName, setDistName] = useState("normal");
  const [probMode, setProbMode] = useState<"cdf" | "inv">("cdf");
  // Each mode keeps its own number: 1.96 is a value of x, not a probability
  const [probVals, setProbVals] = useState({ cdf: "1.96", inv: "0.95" });
  const probVal = probVals[probMode];
  const setProbVal = (v: string) => setProbVals((prev) => ({ ...prev, [probMode]: v }));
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

  const pickMergeFile = async () => {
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
  };

  /**
   * Starts a one-sample test from the column and value of its last run. Without one, only the
   * built-in sample has a sensible value to suggest; with other data the user must enter it.
   */
  const recallTest = (kind: string, sampleValue: string, setValue: (v: string) => void) => {
    const last = lastTest.current[kind];
    if (last && numNames.includes(last.column)) {
      setColA(last.column);
      setValue(last.value);
    } else {
      setValue(numNames.includes("Claim_Amount") ? sampleValue : "");
    }
  };

  const clearActiveSelectCases = async () => {
    await api.setSelectCases(null, null, null);
    await onTransformed("Cleared active Select Cases filter");
    onClose();
  };

  const clearActiveSplitFile = async () => {
    await api.setSplitFile(null);
    await onTransformed("Split File turned off");
    onClose();
  };

  // Before the window is drawn, so the previous window's variables never show in it
  useLayoutEffect(() => {
    if (!dialog) return;
    setAlphaStr(String(defaultAlpha));
    setAlt("two-sided");
    if (dialog === "descriptives") {
      setSelCols(start.inOrder.slice(0, 4));
      setGrpCol("");
      setDescMetrics(["min", "max", "mean", "std"]);
    } else if (dialog === "correlation" || dialog === "factor_pca") {
      const series = dialog === "factor_pca" ? itemSeries(start.inOrder) : [];
      setSelCols(series.length ? series : start.measured.slice(0, 4));
      setOpt1(true);
      setNFactors("");
      if (dialog === "correlation") setPAdjust("none");
    } else if (dialog === "frequencies") {
      setSelCols((catVars.length ? catVars : allVars).slice(0, 2).map((v) => v.name));
      setGrpCol("");
      setFreqDisplayTables(true);
      setFreqStats([]);
    } else if (["normality", "graphical_summary", "imr_chart", "time_series", "one_variance", "g_histogram", "g_dotplot", "g_pp", "g_qq"].includes(dialog)) {
      setColA(defaultNum("Claim_Amount"));
      if (dialog === "one_variance") recallTest("one_variance", "4000", setSigma0Str);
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
      const defGrp = defaultCat("Region");
      if (dialog === "one_way_anova") {
        loadGroups(defGrp);
        setAnovaLsd(false); setAnovaScheffe(false); setAnovaTamhane(false);
        setAnovaDunnett(false); setAnovaDunnettCtrl(""); setAnovaDunnettSide("two-sided"); setAnovaDuncan(false);
        setAnovaLeveneMethod("mean"); setAnovaDescriptives(true); setAnovaHomogeneity(true);
        setAnovaWelch(true); setAnovaBrownForsythe(false); setAnovaMeansPlot(false);
        setAnovaMissingMode("analysis");
      } else {
        setGrpCol(defGrp);
      }
      setOpt1(true); setOpt2(true); setOpt3(true); setOpt4(false); setOpt5(false);
      if (dialog === "kruskal_wallis") setPAdjust("bonferroni");
    } else if (dialog === "two_way_anova") {
      setColA(defaultNum("Claim_Amount"));
      setColB(defaultCat("Gender", 0));
      setGrpCol(defaultCat("Policy_Type", 1));
    } else if (dialog === "one_sample_t") {
      setColA(defaultNum("Claim_Amount"));
      recallTest("one_sample_t", "25000", setMu0);
    } else if (dialog === "two_sample_t" || dialog === "mann_whitney" || dialog === "two_variances") {
      setColA(defaultNum("Claim_Amount"));
      loadGroups(defaultCat("Gender"));
      if (dialog === "two_sample_t") setOpt1(false);
    } else if (dialog === "one_proportion") {
      loadColGroups(defaultCat("Policy_Type"));
      setP0Str("0.5");
    } else if (dialog === "two_proportions") {
      loadColGroups(defaultCat("Policy_Type"));
      loadGroups(defaultCat("Gender"));
    } else if (dialog === "paired_t" || dialog === "wilcoxon") {
      const [before, after] = beforeAfter(start.measured);
      setColA(numNames.includes("Prior_Claim") ? "Prior_Claim" : before);
      setColB(numNames.includes("Next_Claim") ? "Next_Claim" : after);
    } else if (dialog === "partial_corr") {
      setColA(defaultNum("Claim_Amount", 0));
      setColB(defaultNum("Premium", 1));
      setSelCols([defaultNum("Vehicle_Age", 2)].filter(Boolean));
    } else if (dialog === "regression") {
      const yDef = isSample ? "Claim_Amount" : dependent(start.measured);
      setColA(yDef);
      // In a small sheet the other measurements are the predictors; in a large one the user picks them.
      const others = start.measured.filter((c) => c !== yDef);
      setSelCols(isSample ? ["Vehicle_Age", "Age"].filter((c) => numNames.includes(c)) : others.length <= 4 ? others : []);
      setSaveCols(false);
      setRegRobustSe(false);
      setCatRefLevels({});
      setCatLevelOptions({});
    } else if (dialog === "hierarchical_regression") {
      const yDef = isSample ? "Claim_Amount" : dependent(start.measured);
      setColA(yDef);
      const b1 = [defaultNum("Age", yDef === start.measured[1] ? 0 : 1)].filter((v) => v && v !== yDef);
      const b2 = [defaultNum("Vehicle_Age", 2), defaultNum("Premium", 3)].filter((v, i, a) => v && v !== yDef && !b1.includes(v) && a.indexOf(v) === i);
      setHierBlocks([b1, b2]);
      setHierActiveBlock(0);
      setRegRobustSe(false);
      setCatRefLevels({});
      setCatLevelOptions({});
    } else if (dialog === "logistic") {
      setColA(defaultCat("Policy_Type"));
      setSelCols([defaultNum("Claim_Amount", 0), defaultNum("Premium", 1)].filter((v, i, a) => v && a.indexOf(v) === i));
      setCatRefLevels({});
      setCatLevelOptions({});
    } else if (dialog === "reliability" || dialog === "friedman" || dialog === "repeated_anova") {
      const def = ["Baseline", "Week4", "Week8"].filter((c) => numNames.includes(c));
      const def2 = ["Claim_Amount", "Prior_Claim", "Next_Claim"].filter((c) => numNames.includes(c));
      setSelCols(def.length >= 2 ? def : def2.length >= 2 ? def2 : itemSeries(start.inOrder).length ? itemSeries(start.inOrder) : start.inOrder.slice(0, 3));
      if (dialog === "repeated_anova") setPAdjust("bonferroni");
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
    } else if (dialog === "manova") {
      const dvDefs = ["Claim_Amount", "Premium", "Age"].filter((c) => numNames.includes(c));
      setSelCols(dvDefs.length >= 2 ? dvDefs : start.measured.slice(0, 3));
      setGrpCol(defaultCat("Region", 0));
    } else if (dialog === "mixed_model") {
      const yDef = defaultNum("Claim_Amount", 0);
      setColA(yDef);
      const clDef = defaultCat("Region", 0);
      setGrpCol(clDef);
      setSelCols(["Age", "Premium"].filter((c) => numNames.includes(c) && c !== yDef && c !== clDef));
      setOpt1(true);
    } else if (dialog === "kaplan_meier" || dialog === "cox_ph") {
      const tDef = defaultNum("Age", 0);
      setColA(tDef);
      const evCol = defaultCat("Policy_Type", 0);
      setColB(evCol);
      setGrpCol(defaultCat("Gender", 1));
      if (dialog === "cox_ph") {
        setSelCols(["Premium", "Vehicle_Age"].filter((c) => numNames.includes(c) && c !== tDef && c !== evCol));
      }
      api.getUniqueGroups(evCol).then((grps) => setKmEventVal(grps[0]?.[0] ?? "1")).catch(() => setKmEventVal("1"));
    } else if (dialog === "doe_factorial") {
      const yDef = defaultNum("Claim_Amount", 0);
      setColA(yDef);
      const facs = allNames.filter((n) => n !== yDef).slice(0, 3);
      setSelCols(facs);
      setDoeOrder("2");
    } else if (dialog === "weibull") {
      const tDef = defaultNum("Age", 0);
      setColA(tDef);
      setColB("");
      setKmEventVal("1");
    } else if (dialog === "d_merge_external") {
      setMergeFile(null);
      setMergeMode("left_join");
      setMergeLeftKey(allNames[0] ?? "");
      setMergeRightKey("");
    } else if (dialog === "t_reverse_code") {
      setSelCols(start.inOrder.slice(0, 2));
      setRevMin("1");
      setRevMax("5");
      setRevInPlace(false);
    } else if (dialog === "kmeans") {
      const def = ["Age", "Claim_Amount", "Premium"].filter((c) => numNames.includes(c));
      setSelCols(def.length >= 2 ? def : start.measured.slice(0, 3));
      setKClusters("3");
      setSaveCols(false);
    } else if (dialog === "chisquare") {
      setColA(defaultCat("Gender", 0));
      setColB(defaultCat("Education", 1));
      setOpt1(true);
    } else if (dialog === "fisher_exact") {
      setColA(defaultCat("Gender", 0));
      setColB(defaultCat("Policy_Type", 1));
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
      if (dialog !== "t_sort") setTrVal((prev) => (isSample ? prev || SAMPLE_VALUE : prev === SAMPLE_VALUE ? "" : prev));
    } else if (dialog === "t_compute") {
      setTrTarget(isSample ? "Loss_Ratio" : "");
      setTrFormula((prev) => (isSample ? prev || SAMPLE_FORMULA : prev === SAMPLE_FORMULA ? "" : prev));
    } else if (dialog === "t_find_replace") {
      setColA(""); setFindTxt(""); setReplTxt("");
    } else if (dialog === "t_remove_dups") {
      setSelCols([]);
    } else if (dialog === "missing_pattern") {
      setSelCols(allNames);
    } else if (dialog === "t_outliers") {
      setSelCols([defaultNum("Claim_Amount")].filter(Boolean));
      setOutMethod("iqr");
      setOutThresh("1.5");
      setOutAction("flag");
    } else if (dialog === "t_clean_text") {
      setSelCols(textNames.slice(0, 3));
      setTxtTrim(true);
      setTxtCollapse(true);
      setTxtCase("none");
    } else if (dialog === "t_split_col") {
      setColA(textNames[0] ?? allNames[0] ?? "");
      setSplitDelim(",");
      setSplitMaxParts("2");
      setSplitTrim(true);
    } else if (dialog === "t_recode") {
      setColA(defaultNum("Age"));
      setTrTarget(isSample ? "Age_Band" : "");
      setTrRules((prev) => (isSample ? prev || SAMPLE_RULES : prev === SAMPLE_RULES ? "" : prev));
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

  useEffect(() => {
    if (dialog !== "regression" && dialog !== "logistic" && dialog !== "hierarchical_regression") return;
    const poolCols = dialog === "hierarchical_regression" ? hierBlocks.flat() : selCols;
    const catCols = poolCols.filter((c) => {
      const m = allVars.find((v) => v.name === c);
      return m && (m.var_type === "Text" || m.measure === "Nominal" || m.measure === "Ordinal");
    });
    if (catCols.length === 0) return;
    let cancelled = false;
    (async () => {
      const updates: Record<string, [string, string][]> = {};
      for (const col of catCols) {
        if (!catLevelOptions[col]) {
          try {
            updates[col] = await api.getUniqueGroups(col);
          } catch {
            updates[col] = [];
          }
        }
      }
      if (!cancelled && Object.keys(updates).length > 0) {
        setCatLevelOptions((prev) => ({ ...prev, ...updates }));
        setCatRefLevels((prev) => {
          const next = { ...prev };
          for (const [col, opts] of Object.entries(updates)) {
            if (!next[col] && opts.length > 0) {
              const sorted = [...opts].sort((a, b) => (a[1] || a[0]).localeCompare(b[1] || b[0]));
              next[col] = sorted[0][1] || sorted[0][0];
            }
          }
          return next;
        });
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [dialog, selCols, hierBlocks, allVars, catLevelOptions]);

  const parsedAlpha = (() => {
    const a = parseFloat(alphaStr);
    return !Number.isNaN(a) && a > 0 && a < 0.5 ? a : null;
  })();

  const setSP = (k: string, v: string) => setSumP((prev) => ({ ...prev, [k]: v }));
  const setDP = (k: string, v: string) => setDistP((prev) => ({ ...prev, [k]: v }));

  return {
    numVars, numNames, allNames, catVars, allVars, meta, vlIdx,
    alphaStr, setAlphaStr, selCols, setSelCols, colA, setColA, colB, setColB,
    grpCol, setGrpCol, groups, colGroups, g1, setG1, g2, setG2, succVal, setSuccVal,
    alt, setAlt, mu0, setMu0, p0Str, setP0Str, sigma0Str, setSigma0Str,
    freqChart, setFreqChart, freqDisplayTables, setFreqDisplayTables,
    descMetrics, setDescMetrics, freqStats, setFreqStats,
    corrMethod, setCorrMethod, opt1, setOpt1, opt2, setOpt2, opt3, setOpt3, opt4, setOpt4, opt5, setOpt5,
    anovaLsd, setAnovaLsd, anovaScheffe, setAnovaScheffe, anovaTamhane, setAnovaTamhane,
    anovaDunnett, setAnovaDunnett, anovaDunnettCtrl, setAnovaDunnettCtrl, anovaDunnettSide, setAnovaDunnettSide,
    anovaDuncan, setAnovaDuncan, anovaLeveneMethod, setAnovaLeveneMethod, anovaDescriptives, setAnovaDescriptives,
    anovaHomogeneity, setAnovaHomogeneity, anovaWelch, setAnovaWelch, anovaBrownForsythe, setAnovaBrownForsythe,
    anovaMeansPlot, setAnovaMeansPlot, anovaMissingMode, setAnovaMissingMode,
    pAdjust, setPAdjust,
    saveCols, setSaveCols, regRobustSe, setRegRobustSe, hierBlocks, setHierBlocks,
    hierActiveBlock, setHierActiveBlock, expectedStr, setExpectedStr, catRefLevels, setCatRefLevels, catLevelOptions,
    nFactors, setNFactors, kClusters, setKClusters, pwTest, setPwTest,
    pwSolve, setPwSolve, pwEffect, setPwEffect, pwTarget, setPwTarget, pwN, setPwN,
    pwTail, setPwTail, pwGroups, setPwGroups, pwDf, setPwDf,
    tsMa, setTsMa, tsFc, setTsFc,
    revMin, setRevMin, revMax, setRevMax, revInPlace, setRevInPlace,
    capLsl, setCapLsl, capUsl, setCapUsl, capTarget, setCapTarget,
    spcSubgroup, setSpcSubgroup, kmEventVal, setKmEventVal,
    mergeFile, setMergeFile, mergeMode, setMergeMode,
    mergeLeftKey, setMergeLeftKey, mergeRightKey, setMergeRightKey,
    attrSizeCol, setAttrSizeCol, attrConstSize, setAttrConstSize,
    gageTol, setGageTol, doeOrder, setDoeOrder,
    trTarget, setTrTarget, trFormula, setTrFormula, trRules, setTrRules,
    trAsc, setTrAsc, trOp, setTrOp, trVal, setTrVal, trStrat, setTrStrat, trConst, setTrConst,
    findTxt, setFindTxt, replTxt, setReplTxt, stackValName, setStackValName, stackGrpName, setStackGrpName,
    outMethod, setOutMethod, outThresh, setOutThresh, outAction, setOutAction,
    txtTrim, setTxtTrim, txtCollapse, setTxtCollapse, txtCase, setTxtCase,
    splitDelim, setSplitDelim, splitMaxParts, setSplitMaxParts, splitTrim, setSplitTrim, textNames,
    sumType, setSumType, sumP, setSP, distName, setDistName, probMode, setProbMode,
    probVal, setProbVal, distP, setDP,
    vlMap, setVlMap, vlCode, setVlCode, vlText, setVlText,
    lastTest, parsedAlpha, loadGroups, loadColGroups, pickMergeFile, clearActiveSelectCases, clearActiveSplitFile,
  };
}

export async function submitDialogAction(
  dialog: Exclude<DialogKind, null>,
  s: DialogFormState,
  props: DialogProps
) {
  const { defaultAlpha, allVars, vlIdx, onClose, onAlphaChange, onResult, onTransformed, onSavedLabels, notify } = props;
  const {
    parsedAlpha, vlMap, grpCol, colA, colB, trOp, trVal, mergeFile, mergeMode, mergeLeftKey, mergeRightKey,
    trTarget, trFormula, trRules, revMin, revMax, selCols, revInPlace, trAsc, trStrat, trConst,
    findTxt, replTxt, stackValName, stackGrpName, descMetrics, freqChart, freqDisplayTables, freqStats,
    mu0, alt, g1, g2, opt1, opt2, opt3, opt4, opt5,
    anovaLsd, anovaScheffe, anovaTamhane, anovaDunnett, anovaDunnettCtrl, anovaDunnettSide, anovaDuncan,
    anovaLeveneMethod, anovaDescriptives, anovaHomogeneity, anovaWelch, anovaBrownForsythe, anovaMeansPlot, anovaMissingMode,
    pAdjust, succVal, p0Str, sigma0Str, sumType, sumP, corrMethod,
    saveCols, regRobustSe, hierBlocks, nFactors, kClusters, expectedStr, catRefLevels, distName, probMode, probVal, distP,
    pwTest, pwSolve, pwEffect, pwTarget, pwN, pwTail, pwGroups, pwDf, spcSubgroup, capLsl, capUsl, capTarget,
    attrSizeCol, attrConstSize, gageTol, doeOrder, kmEventVal, tsMa, tsFc,
    outMethod, outThresh, outAction, txtTrim, txtCollapse, txtCase, splitDelim, splitMaxParts, splitTrim,
  } = s;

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
        case "t_outliers": {
          const thr = parseFloat(outThresh);
          if (!Number.isFinite(thr) || thr <= 0) {
            notify("Enter a valid positive threshold (> 0) for outlier detection.", true);
            return;
          }
          treq = { kind: "Outliers", columns: selCols, method: outMethod, threshold: thr, action: outAction };
          break;
        }
        case "t_clean_text":
          treq = { kind: "CleanText", columns: selCols, trim: txtTrim, collapse_spaces: txtCollapse, case_mode: txtCase };
          break;
        case "t_split_col": {
          const mp = parseInt(splitMaxParts, 10);
          if (!splitDelim) {
            notify("Delimiter cannot be empty.", true);
            return;
          }
          if (!Number.isInteger(mp) || mp < 2 || mp > 20) {
            notify("Max Split Parts must be an integer between 2 and 20.", true);
            return;
          }
          treq = { kind: "SplitColumn", col_name: colA, delimiter: splitDelim, max_parts: mp, trim_parts: splitTrim };
          break;
        }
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
      case "two_sample_t": req = { kind: "TwoSampleT", val_col: colA, grp_col: grpCol, g1, g2, alternative: alt, alpha, assume_equal_var: opt1 }; break;
      case "paired_t": req = { kind: "PairedT", col1: colA, col2: colB, alternative: alt, alpha }; break;
      case "one_way_anova":
        req = {
          kind: "OneWayAnova",
          val_col: colA,
          grp_col: grpCol,
          alpha,
          show_tukey: opt1,
          show_bonferroni: opt2,
          show_games_howell: opt3,
          show_holm: opt4,
          show_fdr: opt5,
          show_lsd: anovaLsd,
          show_scheffe: anovaScheffe,
          show_tamhane_t2: anovaTamhane,
          show_dunnett: anovaDunnett,
          dunnett_control: anovaDunnettCtrl || null,
          dunnett_side: anovaDunnettSide,
          show_duncan: anovaDuncan,
          levene_method: anovaLeveneMethod,
          show_descriptives: anovaDescriptives,
          show_homogeneity: anovaHomogeneity,
          show_welch: anovaWelch,
          show_brown_forsythe: anovaBrownForsythe,
          show_means_plot: anovaMeansPlot,
          missing_mode: anovaMissingMode,
        };
        break;
      case "two_way_anova": req = { kind: "TwoWayAnova", val_col: colA, factor1: colB, factor2: grpCol, alpha }; break;
      case "one_proportion": req = { kind: "OneProportionCol", column: colA, success_val: succVal, p0: parseFloat(p0Str), alternative: alt, alpha }; break;
      case "two_proportions": req = { kind: "TwoProportionsCol", column: colA, success_val: succVal, grp_col: grpCol, g1, g2, alternative: alt, alpha }; break;
      case "one_variance": req = { kind: "OneVarianceCol", column: colA, sigma0: parseFloat(sigma0Str), alternative: alt, alpha }; break;
      case "two_variances": req = { kind: "TwoVariances", val_col: colA, grp_col: grpCol, g1, g2, alpha }; break;
      case "summarized_test": {
        const nums = readNumbers(sumP, SUMMARY_FIELDS[sumType] ?? []);
        if (typeof nums === "string") {
          notify(nums, true);
          return;
        }
        req = { kind: "SummarizedTest", test_type: sumType, params: { alternative: alt, ...nums }, alpha };
        break;
      }
      case "correlation": req = { kind: "Correlation", columns: selCols, method: corrMethod, p_adjust: pAdjust }; break;
      case "partial_corr": {
        const cleanCtrl = selCols.filter((c) => c !== colA && c !== colB);
        req = { kind: "PartialCorr", x_col: colA, y_col: colB, control_cols: cleanCtrl, alpha };
        break;
      }
      case "regression": {
        const cleanX = selCols.filter((c) => c !== colA);
        const refs: Record<string, string> = {};
        for (const c of cleanX) {
          const m = allVars.find((v) => v.name === c);
          if (m && (m.var_type === "Text" || m.measure === "Nominal" || m.measure === "Ordinal") && catRefLevels[c]) {
            refs[c] = catRefLevels[c];
          }
        }
        req = { kind: "LinearRegression", y_col: colA, x_cols: cleanX, alpha, save_cols: saveCols, reference_levels: refs, robust_se: regRobustSe };
        break;
      }
      case "hierarchical_regression": {
        const cleanBlocks = hierBlocks.map((b) => b.filter((c) => c !== colA)).filter((b) => b.length > 0);
        if (cleanBlocks.length < 2) {
          notify("Hierarchical Regression requires at least 2 non-empty predictor blocks.", true);
          return;
        }
        const refs: Record<string, string> = {};
        for (const c of cleanBlocks.flat()) {
          const m = allVars.find((v) => v.name === c);
          if (m && (m.var_type === "Text" || m.measure === "Nominal" || m.measure === "Ordinal") && catRefLevels[c]) {
            refs[c] = catRefLevels[c];
          }
        }
        req = { kind: "HierarchicalRegression", y_col: colA, blocks: cleanBlocks, alpha, robust_se: regRobustSe, reference_levels: refs };
        break;
      }
      case "logistic": {
        const cleanX = selCols.filter((c) => c !== colA);
        const refs: Record<string, string> = {};
        for (const c of cleanX) {
          const m = allVars.find((v) => v.name === c);
          if (m && (m.var_type === "Text" || m.measure === "Nominal" || m.measure === "Ordinal") && catRefLevels[c]) {
            refs[c] = catRefLevels[c];
          }
        }
        req = { kind: "LogisticRegression", y_col: colA, x_cols: cleanX, alpha, reference_levels: refs };
        break;
      }
      case "reliability": req = { kind: "Reliability", columns: selCols }; break;
      case "factor_pca": req = { kind: "FactorPca", columns: selCols, n_factors: nFactors.trim() ? parseInt(nFactors, 10) : null, use_varimax: opt1 }; break;
      case "kmeans": req = { kind: "KMeans", columns: selCols, k: parseInt(kClusters, 10), save_cluster: saveCols }; break;
      case "chisquare": req = { kind: "ChiSquare", row_col: colA, col_col: colB, alpha, show_expected: opt1 }; break;
      case "fisher_exact": req = { kind: "FisherExact", row_col: colA, col_col: colB, alpha }; break;
      case "gof_chisquare": req = { kind: "GofChiSquare", column: colA, expected_probs: expectedStr.trim() || null, alpha }; break;
      case "mann_whitney": req = { kind: "MannWhitney", val_col: colA, grp_col: grpCol, g1, g2, alpha }; break;
      case "wilcoxon": req = { kind: "Wilcoxon", col1: colA, col2: colB, alpha }; break;
      case "kruskal_wallis": req = { kind: "KruskalWallis", val_col: colA, grp_col: grpCol, alpha, show_dunn: opt1, dunn_adjust: pAdjust === "none" ? "bonferroni" : pAdjust }; break;
      case "friedman": req = { kind: "Friedman", columns: selCols, alpha }; break;
      case "mcnemar": req = { kind: "McNemar", col1: colA, col2: colB, alpha }; break;
      case "probability": {
        const dp = readNumbers({ ...distP, value: probVal }, [
          ["value", probMode === "cdf" ? "the value (x)" : "the probability"],
          ...(DISTRIBUTION_FIELDS[distName] ?? []),
        ]);
        if (typeof dp === "string") {
          notify(dp, true);
          return;
        }
        const { value, ...params } = dp;
        req = { kind: "Probability", dist_name: distName, mode: probMode, value, params };
        break;
      }
      case "power": {
        const effVal = pwSolve === "effect" ? 0.5 : Number(pwEffect);
        if (pwSolve !== "effect" && (!Number.isFinite(effVal) || effVal <= 0)) {
          notify("Enter a valid positive effect size (> 0).", true);
          return;
        }
        if (pwSolve !== "effect" && pwTest === "correlation" && effVal >= 1) {
          notify("Correlation effect size |r| must be strictly less than 1.", true);
          return;
        }
        if (pwSolve !== "effect" && pwTest === "two_proportions" && effVal >= Math.PI) {
          notify("Cohen's h for two proportions must be less than π (~3.14).", true);
          return;
        }
        const tgtVal = pwSolve === "power" ? 0.8 : Number(pwTarget);
        if (pwSolve !== "power" && (!Number.isFinite(tgtVal) || tgtVal <= alpha || tgtVal >= 0.9999)) {
          notify(`Target power must be between α (${alpha}) and 0.9999.`, true);
          return;
        }
        const minN = pwTest === "correlation" ? 4 : 2;
        const nVal = pwSolve === "n" ? 30 : Number(pwN);
        if (pwSolve !== "n" && (!Number.isInteger(nVal) || nVal < minN || nVal > 1_000_000)) {
          notify(`Sample size must be an integer between ${minN} and 1,000,000.`, true);
          return;
        }
        const grpVal = pwTest === "one_way_anova" ? Number(pwGroups) : 3;
        if (pwTest === "one_way_anova" && (!Number.isInteger(grpVal) || grpVal < 2 || grpVal > 1_000)) {
          notify("Number of groups k must be an integer between 2 and 1,000.", true);
          return;
        }
        const dfVal = pwTest === "chi_square" ? Number(pwDf) : 1;
        if (pwTest === "chi_square" && (!Number.isInteger(dfVal) || dfVal < 1 || dfVal > 100_000)) {
          notify("Degrees of freedom (df) must be an integer between 1 and 100,000.", true);
          return;
        }
        req = {
          kind: "PowerAnalysis",
          test_type: pwTest,
          solve_for: pwSolve,
          effect_size: effVal,
          alpha,
          power_target: tgtVal,
          sample_n: nVal,
          tail: pwTail,
          groups: grpVal,
          df: dfVal,
        };
        break;
      }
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
      case "repeated_anova": req = { kind: "RepeatedAnova", columns: selCols, alpha, p_adjust: pAdjust === "none" ? "bonferroni" : pAdjust }; break;
      case "ancova": {
        const cleanCovs = selCols.filter((c) => c !== colA && c !== grpCol);
        if (cleanCovs.length === 0) {
          notify("Select at least 1 continuous covariate for ANCOVA.", true);
          return;
        }
        req = { kind: "Ancova", val_col: colA, factor_col: grpCol, cov_cols: cleanCovs, alpha };
        break;
      }
      case "manova": {
        const cleanDvs = selCols.filter((c) => c !== grpCol);
        if (cleanDvs.length < 2) {
          notify("Select at least 2 numeric dependent variables for MANOVA.", true);
          return;
        }
        req = { kind: "Manova", dv_cols: cleanDvs, grp_col: grpCol, alpha };
        break;
      }
      case "mixed_model": {
        const cleanX = selCols.filter((c) => c !== colA && c !== grpCol);
        req = { kind: "MixedModel", y_col: colA, x_cols: cleanX, grp_col: grpCol, reml: opt1, alpha };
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
      case "cox_ph": {
        const cleanX = selCols.filter((c) => c !== colA && c !== colB);
        if (cleanX.length === 0) {
          notify("Select at least 1 numeric covariate for Cox regression.", true);
          return;
        }
        req = { kind: "CoxPh", time_col: colA, event_col: colB, event_val: kmEventVal, x_cols: cleanX, alpha };
        break;
      }
      case "doe_factorial": {
        const cleanF = selCols.filter((c) => c !== colA);
        if (cleanF.length < 2 || cleanF.length > 5) {
          notify("Select between 2 and 5 two-level factors for DoE.", true);
          return;
        }
        req = { kind: "DoeFactorial", y_col: colA, factor_cols: cleanF, max_order: doeOrder === "1" ? 1 : 2, alpha };
        break;
      }
      case "weibull": {
        const evCol = colB && colB !== colA ? colB : null;
        req = {
          kind: "Weibull",
          time_col: colA,
          event_col: evCol,
          event_val: evCol ? kmEventVal : null,
          alpha,
        };
        break;
      }
      case "time_series": req = { kind: "TimeSeries", column: colA, ma_window: parseInt(tsMa, 10), forecast_steps: parseInt(tsFc, 10) }; break;
      case "missing_pattern": req = { kind: "MissingPattern", columns: selCols }; break;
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

    if (Object.values(req).some((v) => typeof v === "number" && Number.isNaN(v))) {
      const field = { one_sample_t: "the test value (μ₀)", one_variance: "the hypothesized SD (σ₀)", one_proportion: "the hypothesized proportion (p₀)" }[dialog as string];
      notify(field ? `Enter ${field} first.` : "A number field is empty. Fill it in first.", true);
      return;
    }

    const res = await api.runAnalysis(req);
    if (dialog === "one_sample_t") s.lastTest.current[dialog] = { column: colA, value: mu0 };
    if (dialog === "one_variance") s.lastTest.current[dialog] = { column: colA, value: sigma0Str };
    onResult(res, req);
    onClose();
  } catch (e) {
    notify(String(e), true);
  }
}

export type VarType = "Numeric" | "Text";
/** What was selected before Clear: loose cells, whole cases, whole variables or the sheet. */
export type ClearScope = "cells" | "rows" | "cols" | "all";

export type Measure = "Scale" | "Ordinal" | "Nominal";

export interface VariableMeta {
  name: string;
  var_type: VarType;
  decimals: number;
  label: string;
  value_labels: Record<string, string>;
  missing_codes: string[];
  measure: Measure;
}

export interface DatasetMetaDto {
  total_rows: number;
  active_rows: number;
  total_cols: number;
  can_undo: boolean;
  can_redo: boolean;
  split_col: string | null;
  active_filter_label: string | null;
  variables: VariableMeta[];
  /** Something to tell the user about the file just opened. */
  notice?: string;
}

/** A worksheet with data in an Excel file. */
export interface ExcelSheet {
  name: string;
  rows: number;
  cols: number;
}

export interface GridCellDto {
  raw: string;
  display: string;
  is_labeled: boolean;
  is_numeric: boolean;
}

export interface GridSlice {
  row_start: number;
  total_rows: number;
  total_cols: number;
  variables: VariableMeta[];
  rows: GridCellDto[][];
}

export interface ColumnPeek {
  name: string;
  label: string;
  is_numeric: boolean;
  valid_n: number;
  missing_n: number;
  mean: number | null;
  sd: number | null;
  median: number | null;
  min: number | null;
  max: number | null;
  bins: number[];
  top_cats: [string, number][];
}

export interface StatTable {
  caption: string;
  headers: string[];
  rows: (string | number | null)[][];
}

export type PlotThemeId = "default" | "apa_grayscale" | "nature" | "colorblind" | "minimal_dark";

export interface PlotStyle {
  title?: string;
  subtitle?: string;
  xLabel?: string;
  yLabel?: string;
  theme?: PlotThemeId;
  fontSize?: number;
  fontFamily?: "sans" | "serif" | "mono";
  showGrid?: boolean;
  showLegend?: boolean;
  aspect?: "wide" | "standard" | "square";
}

export interface ChartSpec {
  title: string;
  chart_type: string;
  payload: Record<string, unknown>;
  style?: PlotStyle;
}

export interface AssumptionGuard {
  severity: "warning" | "info";
  assumption: string;
  message: string;
  action_label?: string | null;
  action_request?: Record<string, unknown> | null;
}

export interface AnalysisResult {
  title: string;
  decision: string;
  apa?: string | null;
  reject_h0?: boolean | null;
  decision_tone?: "positive" | "warning" | "danger" | "neutral" | null;
  tables: StatTable[];
  charts: ChartSpec[];
  r_code: string;
  spss_syntax: string;
  save_columns?: [string, (number | null)[]][] | null;
  guards?: AssumptionGuard[];
  sample_note?: string | null;
}

export interface OutputItem {
  id: string;
  time: string;
  result: AnalysisResult;
  request?: Record<string, unknown>;
}

export interface TransformResponse {
  message: string;
  meta: DatasetMetaDto;
}

export type RecipeStep =
  | {
      step_type: "Transform";
      label: string;
      request: Record<string, unknown>;
    }
  | {
      step_type: "SetFilter";
      col_name: string;
      operator: string;
      value: string;
    }
  | {
      step_type: "ClearFilter";
    }
  | {
      step_type: "SetSplit";
      col_name: string | null;
    }
  | {
      step_type: "Analysis";
      label: string;
      request: Record<string, unknown>;
      chart_styles?: (PlotStyle | null)[];
    };

export interface SigmaRecipe {
  format: string;
  version: string;
  name: string;
  description: string;
  created_at: string;
  steps: RecipeStep[];
}

export interface RecipeCompatibility {
  required_columns: string[];
  matched_columns: string[];
  missing_columns: string[];
  suggested_map: Record<string, string>;
  available_columns: string[];
  transform_count: number;
  view_step_count: number;
  analysis_count: number;
}

export interface RecipeStepReport {
  step_index: number;
  kind: string;
  label: string;
  ok: boolean;
  message: string;
}

export interface RecipeOutputEntry {
  step_index: number;
  label: string;
  request: Record<string, unknown>;
  result: AnalysisResult;
  chart_styles?: (PlotStyle | null)[];
}

export interface RecipeRunResult {
  recipe_name: string;
  total_steps: number;
  succeeded_steps: number;
  failed_steps: number;
  aborted: boolean;
  step_reports: RecipeStepReport[];
  outputs: RecipeOutputEntry[];
}

export interface ApplyRecipeDto {
  meta: DatasetMetaDto;
  report: RecipeRunResult;
}

export type DialogKind =
  | null
  | "descriptives"
  | "frequencies"
  | "normality"
  | "graphical_summary"
  | "ratio"
  | "means"
  | "missing_pattern"
  | "one_sample_t"
  | "two_sample_t"
  | "paired_t"
  | "one_way_anova"
  | "two_way_anova"
  | "repeated_anova"
  | "ancova"
  | "manova"
  | "mixed_model"
  | "cox_ph"
  | "doe_factorial"
  | "weibull"
  | "one_proportion"
  | "two_proportions"
  | "one_variance"
  | "two_variances"
  | "summarized_test"
  | "correlation"
  | "partial_corr"
  | "regression"
  | "hierarchical_regression"
  | "logistic"
  | "reliability"
  | "factor_pca"
  | "kmeans"
  | "chisquare"
  | "fisher_exact"
  | "gof_chisquare"
  | "mann_whitney"
  | "wilcoxon"
  | "kruskal_wallis"
  | "friedman"
  | "mcnemar"
  | "probability"
  | "power"
  | "imr_chart"
  | "xbar_r_chart"
  | "p_chart"
  | "u_chart"
  | "gage_rr"
  | "process_capability"
  | "kaplan_meier"
  | "time_series"
  | "g_histogram"
  | "g_boxplot"
  | "g_scatter"
  | "g_bar"
  | "g_interval"
  | "g_dotplot"
  | "g_pareto"
  | "g_pp"
  | "g_qq"
  | "d_split_file"
  | "d_select_cases"
  | "d_merge_external"
  | "t_compute"
  | "t_recode"
  | "t_reverse_code"
  | "t_sort"
  | "t_filter"
  | "t_standardize"
  | "t_impute"
  | "t_find_replace"
  | "t_remove_dups"
  | "t_outliers"
  | "t_clean_text"
  | "t_split_col"
  | "t_rank"
  | "t_ln"
  | "t_sqrt"
  | "t_stack"
  | "t_unstack"
  | "t_aggregate"
  | "value_labels";

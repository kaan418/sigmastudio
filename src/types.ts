export type VarType = "Numeric" | "Text";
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

export interface ChartSpec {
  title: string;
  chart_type: string;
  payload: Record<string, unknown>;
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

export type DialogKind =
  | null
  | "descriptives"
  | "frequencies"
  | "normality"
  | "graphical_summary"
  | "ratio"
  | "means"
  | "one_sample_t"
  | "two_sample_t"
  | "paired_t"
  | "one_way_anova"
  | "two_way_anova"
  | "repeated_anova"
  | "ancova"
  | "one_proportion"
  | "two_proportions"
  | "one_variance"
  | "two_variances"
  | "summarized_test"
  | "correlation"
  | "partial_corr"
  | "regression"
  | "logistic"
  | "reliability"
  | "factor_pca"
  | "kmeans"
  | "chisquare"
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
  | "t_rank"
  | "t_ln"
  | "t_sqrt"
  | "t_stack"
  | "t_unstack"
  | "t_aggregate"
  | "value_labels";

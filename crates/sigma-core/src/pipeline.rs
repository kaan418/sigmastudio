use crate::dataset::Dataset;
use crate::stats::{
    ancova_one_way, chi_square_crosstab, correlation_matrix_with_opts, cox_proportional_hazards,
    descriptives_custom, doe_factorial, factor_pca, finalize_p_display, fisher_exact_2x2,
    frequencies_custom, friedman_test,
    gage_rr_crossed, gof_chisquare, graphical_summary, hierarchical_regression,
    imr_control_chart, kaplan_meier_survival, kmeans_clustering, kruskal_wallis_with_opts,
    linear_regression_full, logistic_regression_with_opts, mann_whitney_test, manova_one_way,
    mcnemar_test, means_report, missing_value_pattern, mixed_linear_model, normality,
    one_proportion_col, one_sample_t, one_variance_col, one_way_anova_configured, p_chart,
    paired_t, partial_correlation, power_analysis_with_opts, probability_calc, process_capability,
    ratio_stats, reliability_cronbach, repeated_measures_anova_with_opts, standalone_graph,
    summarized_test, time_series_analysis, two_proportions_col, two_sample_t_with_opts,
    two_variances_test, two_way_anova, u_chart, weibull_reliability, wilcoxon_test,
    xbar_r_control_chart, AnalysisResult, OneWayAnovaOptions,
};
use crate::transform::{
    aggregate_by_group, clean_empty_rows, clean_text_columns, compute_variable, filter_indices,
    filter_rows, find_replace, handle_outliers, impute_missing, math_transform, rank_cases,
    recode_column, remove_duplicates, reverse_code_likert, sort_rows, split_text_column,
    stack_columns, standardize_columns, unstack_column,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

fn default_alt() -> String {
    "two-sided".to_string()
}

fn default_alpha() -> f64 {
    0.05
}

fn default_true() -> bool {
    true
}

fn default_two() -> usize {
    2
}

fn default_one() -> usize {
    1
}

fn default_three() -> usize {
    3
}

fn default_two_sided() -> String {
    "two-sided".to_string()
}

fn default_bonferroni() -> String {
    "bonferroni".to_string()
}

fn default_none() -> String {
    "none".to_string()
}

fn default_levene_mean() -> String {
    "mean".to_string()
}

fn default_dunnett_side() -> String {
    "two-sided".to_string()
}

fn default_missing_analysis() -> String {
    "analysis".to_string()
}

/// Active non-destructive case filter applied before statistical analyses.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveFilter {
    pub col_name: String,
    pub operator: String,
    pub value: String,
    pub label: String,
}

impl ActiveFilter {
    /// Construct an `ActiveFilter` with the standard formatted display label.
    pub fn new(col_name: String, operator: String, value: String) -> Self {
        let label = if operator == "not_missing" || operator == "is_missing" {
            format!("{col_name} {operator}")
        } else {
            format!("{col_name} {operator} {value}")
        };
        Self {
            col_name,
            operator,
            value,
            label,
        }
    }
}

/// Supported data cleaning and transformation requests.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TransformRequest {
    Compute { target_name: String, formula: String },
    Recode { src_col: String, target_col: String, rules_text: String },
    Sort { col_name: String, ascending: bool },
    Filter { col_name: String, operator: String, value: String },
    Standardize { columns: Vec<String> },
    Impute { columns: Vec<String>, strategy: String, constant: Option<f64> },
    FindReplace { col_opt: Option<String>, find: String, replace: String },
    RemoveDuplicates { columns: Vec<String> },
    CleanEmptyRows,
    RankCases { columns: Vec<String> },
    MathTransform { columns: Vec<String>, op: String },
    Stack { columns: Vec<String>, val_name: String, grp_name: String },
    Unstack { val_col: String, grp_col: String },
    Aggregate { grp_col: String, val_cols: Vec<String> },
    ReverseCode { columns: Vec<String>, scale_min: f64, scale_max: f64, in_place: bool },
    Outliers { columns: Vec<String>, method: String, threshold: f64, action: String },
    CleanText { columns: Vec<String>, trim: bool, collapse_spaces: bool, case_mode: String },
    SplitColumn { col_name: String, delimiter: String, max_parts: usize, trim_parts: bool },
}

/// Supported statistical analysis and graph requests.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum AnalysisRequest {
    Descriptives {
        columns: Vec<String>,
        #[serde(default)]
        grp_col: Option<String>,
        #[serde(default)]
        metrics: Option<Vec<String>>,
    },
    Frequencies {
        columns: Vec<String>,
        chart_type: String,
        #[serde(default = "default_true")]
        display_tables: bool,
        #[serde(default)]
        stats: Option<Vec<String>>,
        #[serde(default)]
        grp_col: Option<String>,
    },
    Normality {
        column: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    GraphicalSummary {
        column: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Ratio {
        num_col: String,
        den_col: String,
        grp_col: Option<String>,
    },
    Means {
        val_col: String,
        grp_col: String,
    },
    OneSampleT {
        column: String,
        mu0: f64,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    TwoSampleT {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default)]
        assume_equal_var: bool,
    },
    PairedT {
        col1: String,
        col2: String,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    OneWayAnova {
        val_col: String,
        grp_col: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default = "default_true")]
        show_tukey: bool,
        #[serde(default = "default_true")]
        show_bonferroni: bool,
        #[serde(default = "default_true")]
        show_games_howell: bool,
        #[serde(default)]
        show_holm: bool,
        #[serde(default)]
        show_fdr: bool,
        #[serde(default)]
        show_lsd: bool,
        #[serde(default)]
        show_scheffe: bool,
        #[serde(default)]
        show_tamhane_t2: bool,
        #[serde(default)]
        show_dunnett: bool,
        #[serde(default)]
        dunnett_control: Option<String>,
        #[serde(default = "default_dunnett_side")]
        dunnett_side: String,
        #[serde(default)]
        show_duncan: bool,
        #[serde(default = "default_levene_mean")]
        levene_method: String,
        #[serde(default = "default_true")]
        show_descriptives: bool,
        #[serde(default = "default_true")]
        show_homogeneity: bool,
        #[serde(default = "default_true")]
        show_welch: bool,
        #[serde(default)]
        show_brown_forsythe: bool,
        #[serde(default)]
        show_means_plot: bool,
        #[serde(default = "default_missing_analysis")]
        missing_mode: String,
    },
    TwoWayAnova {
        val_col: String,
        factor1: String,
        factor2: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    OneProportionCol {
        column: String,
        success_val: String,
        p0: f64,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    TwoProportionsCol {
        column: String,
        success_val: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    OneVarianceCol {
        column: String,
        sigma0: f64,
        #[serde(default = "default_alt")]
        alternative: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    TwoVariances {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    SummarizedTest {
        test_type: String,
        params: serde_json::Value,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Correlation {
        columns: Vec<String>,
        method: String,
        #[serde(default = "default_none")]
        p_adjust: String,
    },
    PartialCorr {
        x_col: String,
        y_col: String,
        control_cols: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    LinearRegression {
        y_col: String,
        x_cols: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default)]
        save_cols: bool,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        reference_levels: BTreeMap<String, String>,
        #[serde(default)]
        robust_se: bool,
    },
    HierarchicalRegression {
        y_col: String,
        blocks: Vec<Vec<String>>,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default)]
        robust_se: bool,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        reference_levels: BTreeMap<String, String>,
    },
    LogisticRegression {
        y_col: String,
        x_cols: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        reference_levels: BTreeMap<String, String>,
    },
    Reliability {
        columns: Vec<String>,
    },
    FactorPca {
        columns: Vec<String>,
        n_factors: Option<usize>,
        #[serde(default = "default_true")]
        use_varimax: bool,
    },
    KMeans {
        columns: Vec<String>,
        k: usize,
        #[serde(default)]
        save_cluster: bool,
    },
    ChiSquare {
        row_col: String,
        col_col: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default = "default_true")]
        show_expected: bool,
    },
    FisherExact {
        row_col: String,
        col_col: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    GofChiSquare {
        column: String,
        expected_probs: Option<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    MannWhitney {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Wilcoxon {
        col1: String,
        col2: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    KruskalWallis {
        val_col: String,
        grp_col: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default = "default_true")]
        show_dunn: bool,
        #[serde(default = "default_bonferroni")]
        dunn_adjust: String,
    },
    Friedman {
        columns: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    McNemar {
        col1: String,
        col2: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Probability {
        dist_name: String,
        mode: String,
        value: f64,
        params: serde_json::Value,
    },
    PowerAnalysis {
        test_type: String,
        solve_for: String,
        effect_size: f64,
        #[serde(default = "default_alpha")]
        alpha: f64,
        power_target: f64,
        sample_n: usize,
        #[serde(default = "default_two_sided")]
        tail: String,
        #[serde(default = "default_three")]
        groups: usize,
        #[serde(default = "default_one")]
        df: usize,
    },
    ImrChart {
        column: String,
    },
    XbarRChart {
        column: String,
        subgroup_size: usize,
    },
    ProcessCapability {
        column: String,
        #[serde(default)]
        lsl: Option<f64>,
        #[serde(default)]
        usl: Option<f64>,
        #[serde(default)]
        target: Option<f64>,
        #[serde(default)]
        subgroup_size: usize,
    },
    RepeatedAnova {
        columns: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default = "default_bonferroni")]
        p_adjust: String,
    },
    Ancova {
        val_col: String,
        factor_col: String,
        cov_cols: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Manova {
        dv_cols: Vec<String>,
        grp_col: String,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    MixedModel {
        y_col: String,
        x_cols: Vec<String>,
        grp_col: String,
        #[serde(default = "default_true")]
        reml: bool,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    CoxPh {
        time_col: String,
        event_col: String,
        event_val: String,
        x_cols: Vec<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    DoeFactorial {
        response_col: String,
        factor_cols: Vec<String>,
        #[serde(default = "default_two")]
        max_order: usize,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    Weibull {
        time_col: String,
        #[serde(default)]
        event_col: Option<String>,
        #[serde(default)]
        event_val: Option<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    PChart {
        defectives_col: String,
        #[serde(default)]
        size_col: Option<String>,
        #[serde(default)]
        const_size: Option<f64>,
    },
    UChart {
        defects_col: String,
        #[serde(default)]
        size_col: Option<String>,
        #[serde(default)]
        const_size: Option<f64>,
    },
    GageRr {
        part_col: String,
        operator_col: String,
        meas_col: String,
        #[serde(default)]
        tolerance: Option<f64>,
    },
    KaplanMeier {
        time_col: String,
        event_col: String,
        event_val: String,
        #[serde(default)]
        grp_col: Option<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    TimeSeries {
        column: String,
        ma_window: usize,
        forecast_steps: usize,
    },
    MissingPattern {
        columns: Vec<String>,
    },
    Graph {
        graph_type: String,
        x_col: String,
        y_col: Option<String>,
        grp_col: Option<String>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
}

/// Apply a single transform step to `ds` and return its summary message.
pub fn apply_transform_request(
    ds: &mut Dataset,
    request: &TransformRequest,
) -> Result<String, String> {
    match request {
        TransformRequest::Compute { target_name, formula } => {
            let valid = compute_variable(ds, target_name, formula)?;
            Ok(format!("Computed '{target_name}' ({valid} valid values)"))
        }
        TransformRequest::Recode {
            src_col,
            target_col,
            rules_text,
        } => {
            let changed = recode_column(ds, src_col, target_col, rules_text)?;
            Ok(format!(
                "Recoded '{src_col}' → '{target_col}' ({changed} cells mapped)"
            ))
        }
        TransformRequest::Sort { col_name, ascending } => {
            sort_rows(ds, col_name, *ascending)?;
            Ok(format!(
                "Sorted by '{col_name}' ({})",
                if *ascending { "Ascending" } else { "Descending" }
            ))
        }
        TransformRequest::Filter {
            col_name,
            operator,
            value,
        } => {
            let (before, after) = filter_rows(ds, col_name, operator, value)?;
            Ok(format!("Kept {after} of {before} rows (Undo available)"))
        }
        TransformRequest::Standardize { columns } => {
            let created = standardize_columns(ds, columns)?;
            Ok(format!("Created Z-Score columns: {}", created.join(", ")))
        }
        TransformRequest::Impute {
            columns,
            strategy,
            constant,
        } => {
            let filled = impute_missing(ds, columns, strategy, *constant)?;
            Ok(format!("Imputed {filled} missing cell(s) using {strategy}"))
        }
        TransformRequest::FindReplace {
            col_opt,
            find,
            replace,
        } => {
            let cnt = find_replace(ds, col_opt.as_deref(), find, replace)?;
            Ok(format!("Replaced {cnt} occurrence(s) of '{find}'"))
        }
        TransformRequest::RemoveDuplicates { columns } => {
            let removed = remove_duplicates(ds, columns)?;
            Ok(format!("Removed {removed} duplicate row(s)"))
        }
        TransformRequest::CleanEmptyRows => {
            let removed = clean_empty_rows(ds);
            Ok(format!("Removed {removed} completely empty row(s)"))
        }
        TransformRequest::RankCases { columns } => {
            let created = rank_cases(ds, columns)?;
            Ok(format!("Created Rank columns: {}", created.join(", ")))
        }
        TransformRequest::MathTransform { columns, op } => {
            let created = math_transform(ds, columns, op)?;
            Ok(format!("Created columns: {}", created.join(", ")))
        }
        TransformRequest::Stack {
            columns,
            val_name,
            grp_name,
        } => {
            let n = stack_columns(ds, columns, val_name, grp_name)?;
            Ok(format!("Stacked into {n} rows ({grp_name}, {val_name})"))
        }
        TransformRequest::Unstack { val_col, grp_col } => {
            let k = unstack_column(ds, val_col, grp_col)?;
            Ok(format!("Unstacked '{val_col}' into {k} group columns"))
        }
        TransformRequest::Aggregate { grp_col, val_cols } => {
            let k = aggregate_by_group(ds, grp_col, val_cols)?;
            Ok(format!("Aggregated into {k} group summary rows"))
        }
        TransformRequest::ReverseCode {
            columns,
            scale_min,
            scale_max,
            in_place,
        } => {
            let (cols_out, cnt) =
                reverse_code_likert(ds, columns, *scale_min, *scale_max, *in_place)?;
            Ok(format!(
                "Reverse-coded {} ({cnt} values on {scale_min}–{scale_max} scale)",
                cols_out.join(", ")
            ))
        }
        TransformRequest::Outliers {
            columns,
            method,
            threshold,
            action,
        } => {
            let (cols_out, cells, rows) =
                handle_outliers(ds, columns, method, *threshold, action)?;
            Ok(match action.as_str() {
                "flag" => format!(
                    "Flagged {cells} outlier(s) in {rows} row(s) → {}",
                    cols_out.join(", ")
                ),
                "filter_remove" => {
                    format!("Removed {rows} row(s) containing outliers ({cells} outlier cell(s))")
                }
                "set_missing" => {
                    format!("Set {cells} outlier cell(s) to missing across {rows} row(s)")
                }
                "winsorize" => format!("Winsorized {cells} outlier cell(s) across {rows} row(s)"),
                _ => format!("Processed {cells} outlier(s)"),
            })
        }
        TransformRequest::CleanText {
            columns,
            trim,
            collapse_spaces,
            case_mode,
        } => {
            let modified =
                clean_text_columns(ds, columns, *trim, *collapse_spaces, case_mode)?;
            Ok(format!(
                "Cleaned text across {} column(s) ({modified} cell(s) updated)",
                columns.len()
            ))
        }
        TransformRequest::SplitColumn {
            col_name,
            delimiter,
            max_parts,
            trim_parts,
        } => {
            let (created, split_rows) =
                split_text_column(ds, col_name, delimiter, *max_parts, *trim_parts)?;
            Ok(format!(
                "Split '{col_name}' ({split_rows} row(s) split) → {}",
                created.join(", ")
            ))
        }
    }
}

/// Run a single statistical analysis directly against `ds`.
pub fn execute_analysis_request(
    ds: &Dataset,
    request: &AnalysisRequest,
) -> Result<AnalysisResult, String> {
    match request {
        AnalysisRequest::Descriptives {
            columns,
            grp_col,
            metrics,
        } => descriptives_custom(ds, columns, grp_col.as_deref(), metrics.as_deref()),
        AnalysisRequest::Frequencies {
            columns,
            chart_type,
            display_tables,
            stats,
            grp_col,
        } => frequencies_custom(
            ds,
            columns,
            chart_type,
            *display_tables,
            stats.as_deref(),
            grp_col.as_deref(),
        ),
        AnalysisRequest::Normality { column, alpha } => normality(ds, column, *alpha),
        AnalysisRequest::GraphicalSummary { column, alpha } => {
            graphical_summary(ds, column, *alpha)
        }
        AnalysisRequest::Ratio {
            num_col,
            den_col,
            grp_col,
        } => ratio_stats(ds, num_col, den_col, grp_col.as_deref()),
        AnalysisRequest::Means { val_col, grp_col } => means_report(ds, val_col, grp_col),
        AnalysisRequest::OneSampleT {
            column,
            mu0,
            alternative,
            alpha,
        } => one_sample_t(ds, column, *mu0, alternative, *alpha),
        AnalysisRequest::TwoSampleT {
            val_col,
            grp_col,
            g1,
            g2,
            alternative,
            alpha,
            assume_equal_var,
        } => {
            if g1.is_empty() && g2.is_empty() {
                let grps = ds.unique_groups(grp_col)?;
                if grps.len() < 2 {
                    return Err(format!("Grouping column '{grp_col}' needs at least 2 distinct groups."));
                }
                two_sample_t_with_opts(ds, val_col, grp_col, &grps[0].0, &grps[1].0, alternative, *alpha, *assume_equal_var)
            } else {
                two_sample_t_with_opts(ds, val_col, grp_col, g1, g2, alternative, *alpha, *assume_equal_var)
            }
        }
        AnalysisRequest::PairedT {
            col1,
            col2,
            alternative,
            alpha,
        } => paired_t(ds, col1, col2, alternative, *alpha),
        AnalysisRequest::OneWayAnova {
            val_col,
            grp_col,
            alpha,
            show_tukey,
            show_bonferroni,
            show_games_howell,
            show_holm,
            show_fdr,
            show_lsd,
            show_scheffe,
            show_tamhane_t2,
            show_dunnett,
            dunnett_control,
            dunnett_side,
            show_duncan,
            levene_method,
            show_descriptives,
            show_homogeneity,
            show_welch,
            show_brown_forsythe,
            show_means_plot,
            missing_mode,
        } => {
            let opts = OneWayAnovaOptions {
                show_tukey: *show_tukey,
                show_bonferroni: *show_bonferroni,
                show_games_howell: *show_games_howell,
                show_holm: *show_holm,
                show_fdr: *show_fdr,
                show_lsd: *show_lsd,
                show_scheffe: *show_scheffe,
                show_tamhane_t2: *show_tamhane_t2,
                show_dunnett: *show_dunnett,
                dunnett_control: dunnett_control.clone(),
                dunnett_side: dunnett_side.clone(),
                show_duncan: *show_duncan,
                levene_method: levene_method.clone(),
                show_descriptives: *show_descriptives,
                show_homogeneity: *show_homogeneity,
                show_welch: *show_welch,
                show_brown_forsythe: *show_brown_forsythe,
                show_means_plot: *show_means_plot,
                missing_mode: missing_mode.clone(),
            };
            one_way_anova_configured(ds, val_col, grp_col, *alpha, &opts)
        }
        AnalysisRequest::TwoWayAnova {
            val_col,
            factor1,
            factor2,
            alpha,
        } => two_way_anova(ds, val_col, factor1, factor2, *alpha),
        AnalysisRequest::OneProportionCol {
            column,
            success_val,
            p0,
            alternative,
            alpha,
        } => one_proportion_col(ds, column, success_val, *p0, alternative, *alpha),
        AnalysisRequest::TwoProportionsCol {
            column,
            success_val,
            grp_col,
            g1,
            g2,
            alternative,
            alpha,
        } => two_proportions_col(
            ds,
            column,
            success_val,
            grp_col,
            g1,
            g2,
            alternative,
            *alpha,
        ),
        AnalysisRequest::OneVarianceCol {
            column,
            sigma0,
            alternative,
            alpha,
        } => one_variance_col(ds, column, *sigma0, alternative, *alpha),
        AnalysisRequest::TwoVariances {
            val_col,
            grp_col,
            g1,
            g2,
            alpha,
        } => two_variances_test(ds, val_col, grp_col, g1, g2, *alpha),
        AnalysisRequest::Correlation {
            columns,
            method,
            p_adjust,
        } => correlation_matrix_with_opts(ds, columns, method, p_adjust),
        AnalysisRequest::PartialCorr {
            x_col,
            y_col,
            control_cols,
            alpha,
        } => partial_correlation(ds, x_col, y_col, control_cols, *alpha),
        AnalysisRequest::LinearRegression {
            y_col,
            x_cols,
            alpha,
            save_cols,
            reference_levels,
            robust_se,
        } => linear_regression_full(
            ds,
            y_col,
            x_cols,
            *alpha,
            *save_cols,
            reference_levels,
            *robust_se,
        ),
        AnalysisRequest::HierarchicalRegression {
            y_col,
            blocks,
            alpha,
            robust_se,
            reference_levels,
        } => hierarchical_regression(ds, y_col, blocks, *alpha, *robust_se, reference_levels),
        AnalysisRequest::LogisticRegression {
            y_col,
            x_cols,
            alpha,
            reference_levels,
        } => logistic_regression_with_opts(ds, y_col, x_cols, *alpha, reference_levels),
        AnalysisRequest::Reliability { columns } => reliability_cronbach(ds, columns),
        AnalysisRequest::FactorPca {
            columns,
            n_factors,
            use_varimax,
        } => factor_pca(ds, columns, *n_factors, *use_varimax),
        AnalysisRequest::KMeans {
            columns,
            k,
            save_cluster,
        } => kmeans_clustering(ds, columns, *k, *save_cluster),
        AnalysisRequest::ChiSquare {
            row_col,
            col_col,
            alpha,
            show_expected,
        } => chi_square_crosstab(ds, row_col, col_col, *alpha, *show_expected),
        AnalysisRequest::FisherExact {
            row_col,
            col_col,
            alpha,
        } => fisher_exact_2x2(ds, row_col, col_col, *alpha),
        AnalysisRequest::GofChiSquare {
            column,
            expected_probs,
            alpha,
        } => gof_chisquare(ds, column, expected_probs.as_deref(), *alpha),
        AnalysisRequest::MannWhitney {
            val_col,
            grp_col,
            g1,
            g2,
            alpha,
        } => {
            if g1.is_empty() && g2.is_empty() {
                let grps = ds.unique_groups(grp_col)?;
                if grps.len() < 2 {
                    return Err(format!("Grouping column '{grp_col}' needs at least 2 distinct groups."));
                }
                mann_whitney_test(ds, val_col, grp_col, &grps[0].0, &grps[1].0, *alpha)
            } else {
                mann_whitney_test(ds, val_col, grp_col, g1, g2, *alpha)
            }
        }
        AnalysisRequest::Wilcoxon { col1, col2, alpha } => wilcoxon_test(ds, col1, col2, *alpha),
        AnalysisRequest::KruskalWallis {
            val_col,
            grp_col,
            alpha,
            show_dunn,
            dunn_adjust,
        } => kruskal_wallis_with_opts(ds, val_col, grp_col, *alpha, *show_dunn, dunn_adjust),
        AnalysisRequest::Friedman { columns, alpha } => friedman_test(ds, columns, *alpha),
        AnalysisRequest::McNemar { col1, col2, alpha } => mcnemar_test(ds, col1, col2, *alpha),
        AnalysisRequest::ImrChart { column } => imr_control_chart(ds, column),
        AnalysisRequest::XbarRChart {
            column,
            subgroup_size,
        } => xbar_r_control_chart(ds, column, *subgroup_size),
        AnalysisRequest::ProcessCapability {
            column,
            lsl,
            usl,
            target,
            subgroup_size,
        } => process_capability(ds, column, *lsl, *usl, *target, *subgroup_size),
        AnalysisRequest::RepeatedAnova {
            columns,
            alpha,
            p_adjust,
        } => repeated_measures_anova_with_opts(ds, columns, *alpha, p_adjust),
        AnalysisRequest::Ancova {
            val_col,
            factor_col,
            cov_cols,
            alpha,
        } => ancova_one_way(ds, val_col, factor_col, cov_cols, *alpha),
        AnalysisRequest::Manova {
            dv_cols,
            grp_col,
            alpha,
        } => manova_one_way(ds, dv_cols, grp_col, *alpha),
        AnalysisRequest::MixedModel {
            y_col,
            x_cols,
            grp_col,
            reml,
            alpha,
        } => mixed_linear_model(ds, y_col, x_cols, grp_col, *reml, *alpha),
        AnalysisRequest::CoxPh {
            time_col,
            event_col,
            event_val,
            x_cols,
            alpha,
        } => cox_proportional_hazards(ds, time_col, event_col, event_val, x_cols, *alpha),
        AnalysisRequest::DoeFactorial {
            response_col,
            factor_cols,
            max_order,
            alpha,
        } => doe_factorial(ds, response_col, factor_cols, *max_order, *alpha),
        AnalysisRequest::Weibull {
            time_col,
            event_col,
            event_val,
            alpha,
        } => weibull_reliability(
            ds,
            time_col,
            event_col.as_deref(),
            event_val.as_deref(),
            *alpha,
        ),
        AnalysisRequest::PChart {
            defectives_col,
            size_col,
            const_size,
        } => p_chart(ds, defectives_col, size_col.as_deref(), *const_size),
        AnalysisRequest::UChart {
            defects_col,
            size_col,
            const_size,
        } => u_chart(ds, defects_col, size_col.as_deref(), *const_size),
        AnalysisRequest::GageRr {
            part_col,
            operator_col,
            meas_col,
            tolerance,
        } => gage_rr_crossed(ds, part_col, operator_col, meas_col, *tolerance),
        AnalysisRequest::KaplanMeier {
            time_col,
            event_col,
            event_val,
            grp_col,
            alpha,
        } => kaplan_meier_survival(
            ds,
            time_col,
            event_col,
            event_val,
            grp_col.as_deref(),
            *alpha,
        ),
        AnalysisRequest::TimeSeries {
            column,
            ma_window,
            forecast_steps,
        } => time_series_analysis(ds, column, *ma_window, *forecast_steps),
        AnalysisRequest::MissingPattern { columns } => missing_value_pattern(ds, columns),
        AnalysisRequest::Graph {
            graph_type,
            x_col,
            y_col,
            grp_col,
            alpha,
        } => standalone_graph(
            ds,
            graph_type,
            x_col,
            y_col.as_deref(),
            grp_col.as_deref(),
            *alpha,
        ),
        AnalysisRequest::SummarizedTest {
            test_type,
            params,
            alpha,
        } => summarized_test(test_type, params, *alpha),
        AnalysisRequest::Probability {
            dist_name,
            mode,
            value,
            params,
        } => probability_calc(dist_name, mode, *value, params),
        AnalysisRequest::PowerAnalysis {
            test_type,
            solve_for,
            effect_size,
            alpha,
            power_target,
            sample_n,
            tail,
            groups,
            df,
        } => power_analysis_with_opts(
            test_type,
            solve_for,
            *effect_size,
            *alpha,
            *power_target,
            *sample_n,
            tail,
            *groups,
            *df,
        ),
    }
}

/// Execute an analysis request respecting optional `active_filter` and `split_col`.
/// Returns the combined `AnalysisResult` and optional active row index mapping.
pub fn execute_analysis_with_views(
    ds: &Dataset,
    request: &AnalysisRequest,
    split_col: Option<&str>,
    active_filter: Option<&ActiveFilter>,
) -> Result<(AnalysisResult, Option<Vec<usize>>), String> {
    let is_calculator = matches!(
        request,
        AnalysisRequest::SummarizedTest { .. }
            | AnalysisRequest::Probability { .. }
            | AnalysisRequest::PowerAnalysis { .. }
    );
    if is_calculator {
        let mut res = execute_analysis_request(&Dataset::new_blank(1, 1), request)?;
        finalize_p_display(&mut res);
        return Ok((res, None));
    }

    let (active_ds, filter_idxs, filt_lbl) = if let Some(f) = active_filter {
        let idxs = filter_indices(ds, &f.col_name, &f.operator, &f.value)?;
        if idxs.is_empty() {
            return Err(format!(
                "Active Select Cases filter ({}) matches 0 rows.",
                f.label
            ));
        }
        (ds.subset_by_indices(&idxs), Some(idxs), Some(f.label.clone()))
    } else {
        (ds.clone(), None, None)
    };

    let mut result = if let Some(sc) = split_col {
        let subgroups = active_ds.split_by_column(sc)?;
        let mut combined_tables = Vec::new();
        let mut combined_charts = Vec::new();
        let mut combined_guards = Vec::new();
        let mut decisions = Vec::new();
        let mut apas = Vec::new();
        let mut sample_notes = Vec::new();
        let mut base_title = String::new();
        let mut r_code = String::new();
        let mut spss_syntax = String::new();

        for (lbl, sub) in subgroups {
            match execute_analysis_request(&sub, request) {
                Ok(mut r) => {
                    if base_title.is_empty() {
                        base_title = r.title.clone();
                        r_code = r.r_code.clone();
                        spss_syntax = format!(
                            "SPLIT FILE SEPARATE BY {sc}.\n{}\nSPLIT FILE OFF.",
                            r.spss_syntax
                        );
                    }
                    decisions.push(format!("[{sc} = {lbl}] {}", r.decision));
                    if let Some(a) = r.apa {
                        apas.push(format!("[{lbl}] {a}"));
                    }
                    for t in &mut r.tables {
                        t.caption = format!("[{sc} = {lbl}] {}", t.caption);
                        combined_tables.push(t.clone());
                    }
                    for ch in &mut r.charts {
                        ch.title = format!("[{sc} = {lbl}] {}", ch.title);
                        combined_charts.push(ch.clone());
                    }
                    for mut g in r.guards {
                        g.message = format!("[{sc} = {lbl}] {}", g.message);
                        combined_guards.push(g);
                    }
                    if let Some(sn) = r.sample_note.take().or_else(|| compute_sample_note(&sub, request)) {
                        sample_notes.push(format!("[{sc} = {lbl}] {sn}"));
                    }
                }
                Err(err) => {
                    decisions.push(format!("[{sc} = {lbl}] Skipped: {err}"));
                }
            }
        }
        if combined_tables.is_empty() && combined_charts.is_empty() {
            return Err(format!(
                "All subgroups of '{sc}' failed or had insufficient data."
            ));
        }
        AnalysisResult {
            title: format!("{base_title} (Split by {sc})"),
            decision: decisions.join(" | "),
            apa: if apas.is_empty() {
                None
            } else {
                Some(apas.join(" "))
            },
            reject_h0: None,
            decision_tone: None,
            tables: combined_tables,
            charts: combined_charts,
            r_code,
            spss_syntax,
            save_columns: None,
            guards: combined_guards,
            sample_note: if sample_notes.is_empty() {
                None
            } else {
                Some(sample_notes.join(" | "))
            },
        }
    } else {
        let mut res = execute_analysis_request(&active_ds, request)?;
        if res.sample_note.is_none() {
            res.sample_note = compute_sample_note(&active_ds, request);
        }
        res
    };

    if let Some(g) = crate::stats::guards::check_nominal_outcome(&active_ds, &numeric_outcomes(request)) {
        result.guards.insert(0, g);
    }
    if let Some(fl) = filt_lbl {
        result.title = format!("{} [Filter: {}]", result.title, fl);
    }
    finalize_p_display(&mut result);
    if !result.r_code.is_empty() {
        result.r_code = escape_names_for_r(&result.r_code, request);
        // Without na.strings, R would count blank text cells as an extra "" category.
        result.r_code = format!(
            "# data <- read.csv(\"file.csv\", check.names = FALSE, na.strings = c(\"\", \"NA\"))  # read.csv2 if the file has ; between columns\n{}",
            result.r_code
        );
    }

    Ok((result, filter_idxs))
}

/// A quote, backslash or backtick inside a variable or group name would end the R string early.
fn escape_names_for_r(code: &str, request: &AnalysisRequest) -> String {
    fn names(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) if s.contains(['"', '\\', '`']) => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| names(x, out)),
            serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| {
                names(&serde_json::Value::String(k.clone()), out);
                names(x, out);
            }),
            _ => {}
        }
    }
    let mut found = Vec::new();
    if let Ok(v) = serde_json::to_value(request) {
        names(&v, &mut found);
    }
    found.sort();
    found.dedup();
    found.iter().fold(code.to_string(), |code, n| {
        let slashes = n.replace('\\', "\\\\");
        code.replace(&format!("\"{n}\""), &format!("\"{}\"", slashes.replace('"', "\\\"")))
            .replace(&format!("`{n}`"), &format!("`{}`", slashes.replace('`', "\\`")))
    })
}

fn fmt_excl_word(excl: usize) -> &'static str {
    if excl == 1 { "row" } else { "rows" }
}

/// Dependent variables that the test treats as quantities.
fn numeric_outcomes(request: &AnalysisRequest) -> Vec<&str> {
    use AnalysisRequest as A;
    match request {
        A::OneSampleT { column, .. } | A::OneVarianceCol { column, .. } => vec![column],
        A::PairedT { col1, col2, .. } | A::Wilcoxon { col1, col2, .. } => vec![col1, col2],
        A::TwoSampleT { val_col, .. }
        | A::OneWayAnova { val_col, .. }
        | A::TwoWayAnova { val_col, .. }
        | A::TwoVariances { val_col, .. }
        | A::MannWhitney { val_col, .. }
        | A::KruskalWallis { val_col, .. }
        | A::Ancova { val_col, .. } => vec![val_col],
        A::LinearRegression { y_col, .. }
        | A::HierarchicalRegression { y_col, .. }
        | A::MixedModel { y_col, .. } => vec![y_col],
        A::RepeatedAnova { columns, .. } | A::Friedman { columns, .. } => {
            columns.iter().map(String::as_str).collect()
        }
        A::Manova { dv_cols, .. } => dv_cols.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    }
}

fn compute_sample_note(ds: &Dataset, request: &AnalysisRequest) -> Option<String> {
    let total = ds.n_rows;
    if total == 0 {
        return None;
    }

    let col_valid = |col: &str, numeric_only: bool, r: usize| -> bool {
        let Some(ci) = ds.col_index(col) else {
            return true;
        };
        if numeric_only {
            ds.valid_numeric_at(ci, r).is_some()
        } else {
            ds.valid_text_at(ci, r).is_some()
        }
    };

    let listwise_note = |checks: Vec<(&str, bool)>| -> Option<String> {
        let mut valid = 0usize;
        for r in 0..total {
            if checks.iter().all(|&(c, num)| col_valid(c, num, r)) {
                valid += 1;
            }
        }
        let excl = total.saturating_sub(valid);
        Some(format!(
            "Sample: N = {valid} ({excl} {} excluded due to missing values)",
            fmt_excl_word(excl)
        ))
    };

    match request {
        AnalysisRequest::SummarizedTest { .. }
        | AnalysisRequest::Probability { .. }
        | AnalysisRequest::PowerAnalysis { .. }
        | AnalysisRequest::MissingPattern { .. } => None,

        AnalysisRequest::Graph { graph_type, x_col, y_col, grp_col, .. } => {
            let y = y_col.as_deref().filter(|s| !s.is_empty());
            let grp = grp_col.as_deref().filter(|s| !s.is_empty());
            let mut used = vec![(x_col.as_str(), !matches!(graph_type.as_str(), "bar" | "pareto"))];
            match graph_type.as_str() {
                "scatter" | "bar" => used.extend(y.map(|c| (c, true))),
                "boxplot" | "interval_plot" => used.extend(grp.map(|c| (c, false))),
                _ => {}
            }
            listwise_note(used)
        }

        AnalysisRequest::Descriptives { columns, grp_col, .. } => {
            let mut min_n = usize::MAX;
            let mut max_n = 0usize;
            for c in columns {
                let mut valid_c = 0usize;
                for r in 0..total {
                    let grp_ok = grp_col
                        .as_deref()
                        .filter(|g| !g.trim().is_empty())
                        .map(|g| col_valid(g, false, r))
                        .unwrap_or(true);
                    if grp_ok && col_valid(c, true, r) {
                        valid_c += 1;
                    }
                }
                min_n = min_n.min(valid_c);
                max_n = max_n.max(valid_c);
            }
            if columns.is_empty() {
                min_n = 0;
            }
            let mut complete = 0usize;
            for r in 0..total {
                let cols_ok = columns.iter().all(|c| col_valid(c, true, r));
                let grp_ok = grp_col
                    .as_deref()
                    .filter(|g| !g.trim().is_empty())
                    .map(|g| col_valid(g, false, r))
                    .unwrap_or(true);
                if cols_ok && grp_ok {
                    complete += 1;
                }
            }
            let any_missing = total.saturating_sub(complete);
            let n_span = if min_n == max_n {
                format!("N = {min_n}")
            } else {
                format!("N = {min_n}–{max_n}")
            };
            Some(format!(
                "Sample: {n_span} ({any_missing} of {total} rows contain missing values)"
            ))
        }
        AnalysisRequest::Frequencies { columns, grp_col, .. } => {
            let mut min_n = usize::MAX;
            let mut max_n = 0usize;
            for c in columns {
                let mut valid_c = 0usize;
                for r in 0..total {
                    let grp_ok = grp_col
                        .as_deref()
                        .filter(|g| !g.trim().is_empty())
                        .map(|g| col_valid(g, false, r))
                        .unwrap_or(true);
                    if grp_ok && col_valid(c, false, r) {
                        valid_c += 1;
                    }
                }
                min_n = min_n.min(valid_c);
                max_n = max_n.max(valid_c);
            }
            if columns.is_empty() {
                min_n = 0;
            }
            let mut complete = 0usize;
            for r in 0..total {
                let cols_ok = columns.iter().all(|c| col_valid(c, false, r));
                let grp_ok = grp_col
                    .as_deref()
                    .filter(|g| !g.trim().is_empty())
                    .map(|g| col_valid(g, false, r))
                    .unwrap_or(true);
                if cols_ok && grp_ok {
                    complete += 1;
                }
            }
            let any_missing = total.saturating_sub(complete);
            let n_span = if min_n == max_n {
                format!("N = {min_n}")
            } else {
                format!("N = {min_n}–{max_n}")
            };
            Some(format!(
                "Sample: {n_span} ({any_missing} of {total} rows contain missing values)"
            ))
        }
        AnalysisRequest::Correlation { columns, .. } => {
            let idxs: Vec<usize> = columns.iter().filter_map(|c| ds.col_index(c)).collect();
            if idxs.len() < 2 {
                return None;
            }
            let mut min_n = usize::MAX;
            let mut max_n = 0usize;
            for i in 0..idxs.len() {
                for j in (i + 1)..idxs.len() {
                    let cnt = (0..total)
                        .filter(|&r| ds.valid_numeric_at(idxs[i], r).is_some() && ds.valid_numeric_at(idxs[j], r).is_some())
                        .count();
                    min_n = min_n.min(cnt);
                    max_n = max_n.max(cnt);
                }
            }
            let complete = (0..total)
                .filter(|&r| idxs.iter().all(|&ci| ds.valid_numeric_at(ci, r).is_some()))
                .count();
            let any_missing = total.saturating_sub(complete);
            let n_span = if min_n == max_n {
                format!("N = {min_n}")
            } else {
                format!("Pairwise N = {min_n}–{max_n}")
            };
            Some(format!(
                "Sample: {n_span} ({any_missing} of {total} rows contain missing values)"
            ))
        }

        AnalysisRequest::TwoSampleT { val_col, grp_col, g1, g2, .. }
        | AnalysisRequest::MannWhitney { val_col, grp_col, g1, g2, .. } => {
            let vi = ds.col_index(val_col)?;
            let gi = ds.col_index(grp_col)?;
            let gm = &ds.variables[gi];
            let (eff_g1, eff_g2): (String, String) = if g1.is_empty() && g2.is_empty() {
                let grps = ds.unique_groups(grp_col).unwrap_or_default();
                if grps.len() >= 2 {
                    (grps[0].0.clone(), grps[1].0.clone())
                } else {
                    (g1.clone(), g2.clone())
                }
            } else {
                (g1.clone(), g2.clone())
            };
            let mut used = 0usize;
            let mut missing_in_groups = 0usize;
            for r in 0..total {
                let gr = ds.columns[gi].raw_string(r);
                if gr.is_empty() || gm.is_missing_code(&gr) {
                    missing_in_groups += 1;
                    continue;
                }
                let gl = gm.format_label(&gr).unwrap_or(&gr);
                let in_target = gr == eff_g1 || gl == eff_g1 || gr == eff_g2 || gl == eff_g2;
                if in_target {
                    if ds.valid_numeric_at(vi, r).is_some() {
                        used += 1;
                    } else {
                        missing_in_groups += 1;
                    }
                }
            }
            Some(format!(
                "Sample: N = {used} ({missing_in_groups} {} excluded due to missing values; {total} active rows)",
                fmt_excl_word(missing_in_groups)
            ))
        }

        AnalysisRequest::TwoVariances { val_col, grp_col, g1, g2, .. } => {
            let vi = ds.col_index(val_col)?;
            let gi = ds.col_index(grp_col)?;
            let gm = &ds.variables[gi];
            let mut used = 0usize;
            let mut missing_in_groups = 0usize;
            for r in 0..total {
                let gr = ds.columns[gi].raw_string(r);
                if gr.is_empty() || gm.is_missing_code(&gr) {
                    missing_in_groups += 1;
                    continue;
                }
                if gr == *g1 || gr == *g2 {
                    if ds.valid_numeric_at(vi, r).is_some() {
                        used += 1;
                    } else {
                        missing_in_groups += 1;
                    }
                }
            }
            Some(format!(
                "Sample: N = {used} ({missing_in_groups} {} excluded due to missing values; {total} active rows)",
                fmt_excl_word(missing_in_groups)
            ))
        }

        AnalysisRequest::TwoProportionsCol { column, grp_col, g1, g2, .. } => {
            let ci = ds.col_index(column)?;
            let gi = ds.col_index(grp_col)?;
            let gm = &ds.variables[gi];
            let mut used = 0usize;
            let mut missing_in_groups = 0usize;
            for r in 0..total {
                let gr = ds.columns[gi].raw_string(r);
                if gr.is_empty() || gm.is_missing_code(&gr) {
                    missing_in_groups += 1;
                    continue;
                }
                if gr == *g1 || gr == *g2 {
                    if ds.valid_text_at(ci, r).is_some() {
                        used += 1;
                    } else {
                        missing_in_groups += 1;
                    }
                }
            }
            Some(format!(
                "Sample: N = {used} ({missing_in_groups} {} excluded due to missing values; {total} active rows)",
                fmt_excl_word(missing_in_groups)
            ))
        }

        AnalysisRequest::Normality { column, .. }
        | AnalysisRequest::GraphicalSummary { column, .. }
        | AnalysisRequest::OneSampleT { column, .. }
        | AnalysisRequest::OneVarianceCol { column, .. }
        | AnalysisRequest::ImrChart { column }
        | AnalysisRequest::XbarRChart { column, .. }
        | AnalysisRequest::ProcessCapability { column, .. }
        | AnalysisRequest::TimeSeries { column, .. } => listwise_note(vec![(column.as_str(), true)]),

        AnalysisRequest::OneProportionCol { column, .. }
        | AnalysisRequest::GofChiSquare { column, .. } => listwise_note(vec![(column.as_str(), false)]),

        AnalysisRequest::PairedT { col1, col2, .. }
        | AnalysisRequest::Wilcoxon { col1, col2, .. } => {
            listwise_note(vec![(col1.as_str(), true), (col2.as_str(), true)])
        }

        AnalysisRequest::ChiSquare { row_col, col_col, .. }
        | AnalysisRequest::FisherExact { row_col, col_col, .. }
        | AnalysisRequest::McNemar { col1: row_col, col2: col_col, .. } => {
            listwise_note(vec![(row_col.as_str(), false), (col_col.as_str(), false)])
        }

        AnalysisRequest::OneWayAnova { val_col, grp_col, .. }
        | AnalysisRequest::KruskalWallis { val_col, grp_col, .. } => {
            listwise_note(vec![(val_col.as_str(), true), (grp_col.as_str(), false)])
        }

        AnalysisRequest::Means { val_col, grp_col } => {
            listwise_note(vec![(val_col.as_str(), true), (grp_col.as_str(), false)])
        }

        AnalysisRequest::TwoWayAnova { val_col, factor1, factor2, .. } => listwise_note(vec![
            (val_col.as_str(), true),
            (factor1.as_str(), false),
            (factor2.as_str(), false),
        ]),

        AnalysisRequest::Ratio { num_col, den_col, grp_col } => {
            let ni = ds.col_index(num_col)?;
            let di = ds.col_index(den_col)?;
            let gi = grp_col
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .and_then(|g| ds.col_index(g));
            let mut used = 0usize;
            for r in 0..total {
                let num_ok = ds.valid_numeric_at(ni, r).is_some();
                let den_ok = ds.valid_numeric_at(di, r).is_some_and(|d| d != 0.0);
                let grp_ok = gi.map(|idx| ds.valid_text_at(idx, r).is_some()).unwrap_or(true);
                if num_ok && den_ok && grp_ok {
                    used += 1;
                }
            }
            let excluded = total.saturating_sub(used);
            Some(format!(
                "Sample: N = {used} ({excluded} {} excluded due to missing values or zero denominator; {total} active rows)",
                fmt_excl_word(excluded)
            ))
        }

        AnalysisRequest::PartialCorr { x_col, y_col, control_cols, .. } => {
            let mut checks = vec![(x_col.as_str(), true), (y_col.as_str(), true)];
            for c in control_cols {
                checks.push((c.as_str(), true));
            }
            listwise_note(checks)
        }

        AnalysisRequest::LinearRegression { y_col, x_cols, reference_levels, .. } => {
            let mut checks = vec![(y_col.as_str(), true)];
            for c in x_cols {
                let is_num = ds
                    .col_index(c)
                    .map(|ci| {
                        let m = &ds.variables[ci];
                        m.var_type != crate::dataset::VarType::Text
                            && !matches!(m.measure, crate::dataset::Measure::Nominal | crate::dataset::Measure::Ordinal)
                            && !reference_levels.contains_key(c)
                    })
                    .unwrap_or(true);
                checks.push((c.as_str(), is_num));
            }
            listwise_note(checks)
        }

        AnalysisRequest::HierarchicalRegression { y_col, blocks, reference_levels, .. } => {
            let mut checks = vec![(y_col.as_str(), true)];
            for blk in blocks {
                for c in blk {
                    let is_num = ds
                        .col_index(c)
                        .map(|ci| {
                            let m = &ds.variables[ci];
                            m.var_type != crate::dataset::VarType::Text
                                && !matches!(m.measure, crate::dataset::Measure::Nominal | crate::dataset::Measure::Ordinal)
                                && !reference_levels.contains_key(c)
                        })
                        .unwrap_or(true);
                    checks.push((c.as_str(), is_num));
                }
            }
            listwise_note(checks)
        }

        AnalysisRequest::LogisticRegression {
            y_col,
            x_cols,
            reference_levels,
            ..
        } => {
            let mut checks = vec![(y_col.as_str(), false)];
            for c in x_cols {
                let is_num = ds
                    .col_index(c)
                    .map(|ci| {
                        let m = &ds.variables[ci];
                        m.var_type != crate::dataset::VarType::Text
                            && !matches!(m.measure, crate::dataset::Measure::Nominal | crate::dataset::Measure::Ordinal)
                            && !reference_levels.contains_key(c)
                    })
                    .unwrap_or(true);
                checks.push((c.as_str(), is_num));
            }
            listwise_note(checks)
        }

        AnalysisRequest::Reliability { columns }
        | AnalysisRequest::FactorPca { columns, .. }
        | AnalysisRequest::KMeans { columns, .. }
        | AnalysisRequest::Friedman { columns, .. }
        | AnalysisRequest::RepeatedAnova { columns, .. } => {
            listwise_note(columns.iter().map(|c| (c.as_str(), true)).collect())
        }

        AnalysisRequest::Ancova { val_col, factor_col, cov_cols, .. } => {
            let mut checks = vec![(val_col.as_str(), true), (factor_col.as_str(), false)];
            for c in cov_cols {
                checks.push((c.as_str(), true));
            }
            listwise_note(checks)
        }

        AnalysisRequest::Manova { dv_cols, grp_col, .. } => {
            let mut checks: Vec<(&str, bool)> = dv_cols.iter().map(|c| (c.as_str(), true)).collect();
            checks.push((grp_col.as_str(), false));
            listwise_note(checks)
        }

        AnalysisRequest::MixedModel { y_col, x_cols, grp_col, .. } => {
            let mut checks = vec![(y_col.as_str(), true), (grp_col.as_str(), false)];
            for c in x_cols {
                checks.push((c.as_str(), true));
            }
            listwise_note(checks)
        }

        AnalysisRequest::CoxPh { time_col, event_col, x_cols, .. } => {
            let mut checks = vec![(time_col.as_str(), true), (event_col.as_str(), false)];
            for c in x_cols {
                checks.push((c.as_str(), true));
            }
            listwise_note(checks)
        }

        AnalysisRequest::DoeFactorial { response_col, factor_cols, .. } => {
            let mut checks = vec![(response_col.as_str(), true)];
            for c in factor_cols {
                checks.push((c.as_str(), false));
            }
            listwise_note(checks)
        }

        AnalysisRequest::Weibull { time_col, event_col, .. } => {
            let mut checks = vec![(time_col.as_str(), true)];
            if let Some(ec) = event_col.as_deref().filter(|s| !s.trim().is_empty()) {
                checks.push((ec, false));
            }
            listwise_note(checks)
        }

        AnalysisRequest::PChart { defectives_col, size_col, .. }
        | AnalysisRequest::UChart { defects_col: defectives_col, size_col, .. } => {
            let mut checks = vec![(defectives_col.as_str(), true)];
            if let Some(sc) = size_col.as_deref().filter(|s| !s.trim().is_empty()) {
                checks.push((sc, true));
            }
            listwise_note(checks)
        }

        AnalysisRequest::GageRr { part_col, operator_col, meas_col, .. } => listwise_note(vec![
            (part_col.as_str(), false),
            (operator_col.as_str(), false),
            (meas_col.as_str(), true),
        ]),

        AnalysisRequest::KaplanMeier { time_col, event_col, grp_col, .. } => {
            let mut checks = vec![(time_col.as_str(), true), (event_col.as_str(), false)];
            if let Some(gc) = grp_col.as_deref().filter(|s| !s.trim().is_empty()) {
                checks.push((gc, false));
            }
            listwise_note(checks)
        }
    }
}

/// Write `save_columns` produced by regression or clustering back onto `ds`,
/// scattering through `filter_idxs` when an active filter subset was analyzed.
pub fn apply_saved_columns(
    ds: &mut Dataset,
    cols: &[(String, Vec<Option<f64>>)],
    filter_idxs: Option<&[usize]>,
) -> bool {
    let mut saved_any = false;
    if let Some(idxs) = filter_idxs {
        for (name, vals) in cols {
            if vals.len() == idxs.len() {
                let mut full_col = vec![None; ds.n_rows];
                for (&orig_r, &v) in idxs.iter().zip(vals.iter()) {
                    if orig_r < ds.n_rows {
                        full_col[orig_r] = v;
                    }
                }
                ds.set_numeric_column(name.clone(), full_col);
                saved_any = true;
            }
        }
    } else {
        for (name, vals) in cols {
            ds.set_numeric_column(name.clone(), vals.clone());
            saved_any = true;
        }
    }
    saved_any
}

const FORMULA_BUILTINS: [&str; 7] = ["abs", "sqrt", "ln", "log", "log10", "exp", "round"];

fn walk_formula_tokens(formula: &str, map: Option<&HashMap<String, String>>) -> (Vec<String>, String) {
    let chars: Vec<char> = formula.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let in_formula = |name: &str| {
        let plain = name.chars().all(|c| is_word(c) || c == ' ') && name.starts_with(|c: char| c.is_alphabetic() || c == '_');
        if plain { name.to_string() } else { format!("[{name}]") }
    };
    let mut idents = Vec::new();
    let mut rewritten = String::with_capacity(formula.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            // Skip scientific notation suffix (e.g. 1e-5, 2.5E+3) so e/E is not treated as an identifier
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let exp_pos = i;
                i += 1;
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                let digit_start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i == digit_start {
                    i = exp_pos;
                }
            }
            for ch in &chars[start..i] {
                rewritten.push(*ch);
            }
        } else if let Some(len) = matches!(c, '[' | '`' | '"' | '\'')
            .then(|| chars[i + 1..].iter().position(|&x| x == if c == '[' { ']' } else { c }))
            .flatten()
        {
            let ident: String = chars[i + 1..i + 1 + len].iter().collect();
            match map.and_then(|mp| mp.get(&ident)) {
                Some(m) => rewritten.push_str(&in_formula(m)),
                None => rewritten.extend(&chars[i..i + len + 2]),
            }
            if !idents.contains(&ident) {
                idents.push(ident);
            }
            i += len + 2;
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && is_word(chars[i]) {
                i += 1;
            }
            // Words side by side are one name with spaces in it ("Exam Score 2")
            loop {
                let gap = chars[i..].iter().take_while(|&&x| x == ' ').count();
                let word = chars[i + gap..].iter().take_while(|&&x| is_word(x)).count();
                if gap == 0 || word == 0 {
                    break;
                }
                i += gap + word;
            }
            let ident: String = chars[start..i].iter().collect();
            let mut look = i;
            while look < chars.len() && chars[look].is_whitespace() {
                look += 1;
            }
            let next_is_paren = look < chars.len() && chars[look] == '(';
            let is_builtin = FORMULA_BUILTINS.contains(&ident.to_lowercase().as_str());
            if next_is_paren || is_builtin {
                rewritten.push_str(&ident);
            } else {
                if !idents.contains(&ident) {
                    idents.push(ident.clone());
                }
                if let Some(m) = map.and_then(|mp| mp.get(&ident)) {
                    rewritten.push_str(&in_formula(m));
                } else {
                    rewritten.push_str(&ident);
                }
            }
        } else {
            rewritten.push(c);
            i += 1;
        }
    }

    (idents, rewritten)
}

/// Extract column identifiers referenced by a `Compute` formula, ignoring numbers,
/// scientific notation (`1e-5`), and function calls (`abs`, `sqrt`, `ln`, `log`, `log10`, `exp`, `round`, etc.).
pub fn formula_identifiers(formula: &str) -> Vec<String> {
    walk_formula_tokens(formula, None).0
}

/// Rewrite column identifiers inside a `Compute` formula according to `map`,
/// preserving numeric literals, scientific notation, and function names.
pub fn remap_formula_identifiers(formula: &str, map: &HashMap<String, String>) -> String {
    walk_formula_tokens(formula, Some(map)).1
}

fn remap_str(s: &mut String, map: &HashMap<String, String>) {
    if let Some(target) = map.get(s.as_str()) {
        *s = target.clone();
    }
}

fn remap_opt(opt: &mut Option<String>, map: &HashMap<String, String>) {
    if let Some(s) = opt.as_mut() {
        remap_str(s, map);
    }
}

fn remap_vec(cols: &mut [String], map: &HashMap<String, String>) {
    for c in cols.iter_mut() {
        remap_str(c, map);
    }
}

impl TransformRequest {
    /// Column names read from the dataset by this transform step.
    pub fn referenced_input_columns(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self {
            Self::Compute { formula, .. } => out.extend(formula_identifiers(formula)),
            Self::Recode { src_col, .. } => out.push(src_col.clone()),
            Self::Sort { col_name, .. } | Self::Filter { col_name, .. } => {
                out.push(col_name.clone());
            }
            Self::Standardize { columns }
            | Self::Impute { columns, .. }
            | Self::RemoveDuplicates { columns }
            | Self::RankCases { columns }
            | Self::MathTransform { columns, .. }
            | Self::Stack { columns, .. }
            | Self::ReverseCode { columns, .. }
            | Self::Outliers { columns, .. }
            | Self::CleanText { columns, .. } => out.extend(columns.iter().cloned()),
            Self::FindReplace { col_opt, .. } => {
                if let Some(c) = col_opt.as_ref().filter(|s| !s.trim().is_empty()) {
                    out.push(c.clone());
                }
            }
            Self::CleanEmptyRows => {}
            Self::Unstack { val_col, grp_col } => {
                out.push(val_col.clone());
                out.push(grp_col.clone());
            }
            Self::Aggregate { grp_col, val_cols } => {
                out.push(grp_col.clone());
                out.extend(val_cols.iter().cloned());
            }
            Self::SplitColumn { col_name, .. } => out.push(col_name.clone()),
        }
        out
    }

    /// Deterministic column names created by this transform step.
    pub fn produced_columns(&self) -> Vec<String> {
        match self {
            Self::Compute { target_name, .. } => vec![target_name.clone()],
            Self::Recode { target_col, .. } => vec![target_col.clone()],
            Self::Standardize { columns } => columns.iter().map(|c| format!("Z_{c}")).collect(),
            Self::RankCases { columns } => columns.iter().map(|c| format!("RANK_{c}")).collect(),
            Self::MathTransform { columns, op } => {
                let prefix = if op == "ln" { "LN" } else { "SQRT" };
                columns.iter().map(|c| format!("{prefix}_{c}")).collect()
            }
            Self::Stack {
                val_name, grp_name, ..
            } => vec![grp_name.clone(), val_name.clone()],
            Self::Aggregate { grp_col, val_cols } => {
                let mut out = vec![grp_col.clone(), "N".to_string()];
                for c in val_cols {
                    out.push(format!("{c}_Mean"));
                    out.push(format!("{c}_SD"));
                }
                out
            }
            Self::ReverseCode {
                columns, in_place, ..
            } => {
                if *in_place {
                    Vec::new()
                } else {
                    columns.iter().map(|c| format!("REV_{c}")).collect()
                }
            }
            Self::Outliers {
                columns, action, ..
            } => {
                if action == "flag" {
                    columns.iter().map(|c| format!("OUT_{c}")).collect()
                } else {
                    Vec::new()
                }
            }
            Self::SplitColumn {
                col_name,
                max_parts,
                ..
            } => (1..=*max_parts)
                .map(|i| format!("{col_name}_Part{i}"))
                .collect(),
            Self::Sort { .. }
            | Self::Filter { .. }
            | Self::Impute { .. }
            | Self::FindReplace { .. }
            | Self::RemoveDuplicates { .. }
            | Self::CleanEmptyRows
            | Self::Unstack { .. }
            | Self::CleanText { .. } => Vec::new(),
        }
    }

    /// Remap referenced input column names in place according to `map`.
    pub fn remap_columns(&mut self, map: &HashMap<String, String>) {
        match self {
            Self::Compute { formula, .. } => {
                *formula = remap_formula_identifiers(formula, map);
            }
            Self::Recode { src_col, .. } => remap_str(src_col, map),
            Self::Sort { col_name, .. } | Self::Filter { col_name, .. } => {
                remap_str(col_name, map);
            }
            Self::Standardize { columns }
            | Self::Impute { columns, .. }
            | Self::RemoveDuplicates { columns }
            | Self::RankCases { columns }
            | Self::MathTransform { columns, .. }
            | Self::Stack { columns, .. }
            | Self::ReverseCode { columns, .. }
            | Self::Outliers { columns, .. }
            | Self::CleanText { columns, .. } => remap_vec(columns, map),
            Self::FindReplace { col_opt, .. } => remap_opt(col_opt, map),
            Self::CleanEmptyRows => {}
            Self::Unstack { val_col, grp_col } => {
                remap_str(val_col, map);
                remap_str(grp_col, map);
            }
            Self::Aggregate { grp_col, val_cols } => {
                remap_str(grp_col, map);
                remap_vec(val_cols, map);
            }
            Self::SplitColumn { col_name, .. } => remap_str(col_name, map),
        }
    }
}

impl AnalysisRequest {
    /// Column names read from the dataset by this analysis step.
    pub fn referenced_input_columns(&self) -> Vec<String> {
        let mut out = Vec::new();
        let push_opt = |acc: &mut Vec<String>, opt: &Option<String>| {
            if let Some(c) = opt.as_ref().filter(|s| !s.trim().is_empty()) {
                acc.push(c.clone());
            }
        };
        match self {
            Self::Descriptives {
                columns, grp_col, ..
            }
            | Self::Frequencies {
                columns, grp_col, ..
            } => {
                out.extend(columns.iter().cloned());
                push_opt(&mut out, grp_col);
            }
            Self::Normality { column, .. }
            | Self::GraphicalSummary { column, .. }
            | Self::OneSampleT { column, .. }
            | Self::OneProportionCol { column, .. }
            | Self::OneVarianceCol { column, .. }
            | Self::GofChiSquare { column, .. }
            | Self::ImrChart { column }
            | Self::XbarRChart { column, .. }
            | Self::ProcessCapability { column, .. }
            | Self::TimeSeries { column, .. } => out.push(column.clone()),
            Self::Ratio {
                num_col,
                den_col,
                grp_col,
            } => {
                out.push(num_col.clone());
                out.push(den_col.clone());
                push_opt(&mut out, grp_col);
            }
            Self::Means { val_col, grp_col }
            | Self::TwoSampleT {
                val_col, grp_col, ..
            }
            | Self::OneWayAnova {
                val_col, grp_col, ..
            }
            | Self::TwoVariances {
                val_col, grp_col, ..
            }
            | Self::MannWhitney {
                val_col, grp_col, ..
            }
            | Self::KruskalWallis {
                val_col, grp_col, ..
            } => {
                out.push(val_col.clone());
                out.push(grp_col.clone());
            }
            Self::PairedT { col1, col2, .. }
            | Self::Wilcoxon { col1, col2, .. }
            | Self::McNemar { col1, col2, .. } => {
                out.push(col1.clone());
                out.push(col2.clone());
            }
            Self::TwoWayAnova {
                val_col,
                factor1,
                factor2,
                ..
            } => {
                out.push(val_col.clone());
                out.push(factor1.clone());
                out.push(factor2.clone());
            }
            Self::TwoProportionsCol {
                column, grp_col, ..
            } => {
                out.push(column.clone());
                out.push(grp_col.clone());
            }
            Self::SummarizedTest { .. } | Self::Probability { .. } | Self::PowerAnalysis { .. } => {
            }
            Self::Correlation { columns, .. }
            | Self::Reliability { columns }
            | Self::FactorPca { columns, .. }
            | Self::KMeans { columns, .. }
            | Self::Friedman { columns, .. }
            | Self::RepeatedAnova { columns, .. }
            | Self::MissingPattern { columns } => out.extend(columns.iter().cloned()),
            Self::PartialCorr {
                x_col,
                y_col,
                control_cols,
                ..
            } => {
                out.push(x_col.clone());
                out.push(y_col.clone());
                out.extend(control_cols.iter().cloned());
            }
            Self::LinearRegression { y_col, x_cols, .. }
            | Self::LogisticRegression { y_col, x_cols, .. } => {
                out.push(y_col.clone());
                out.extend(x_cols.iter().cloned());
            }
            Self::HierarchicalRegression { y_col, blocks, .. } => {
                out.push(y_col.clone());
                for blk in blocks {
                    out.extend(blk.iter().cloned());
                }
            }
            Self::ChiSquare {
                row_col, col_col, ..
            }
            | Self::FisherExact {
                row_col, col_col, ..
            } => {
                out.push(row_col.clone());
                out.push(col_col.clone());
            }
            Self::Ancova {
                val_col,
                factor_col,
                cov_cols,
                ..
            } => {
                out.push(val_col.clone());
                out.push(factor_col.clone());
                out.extend(cov_cols.iter().cloned());
            }
            Self::Manova {
                dv_cols, grp_col, ..
            } => {
                out.extend(dv_cols.iter().cloned());
                out.push(grp_col.clone());
            }
            Self::MixedModel {
                y_col,
                x_cols,
                grp_col,
                ..
            } => {
                out.push(y_col.clone());
                out.extend(x_cols.iter().cloned());
                out.push(grp_col.clone());
            }
            Self::CoxPh {
                time_col,
                event_col,
                x_cols,
                ..
            } => {
                out.push(time_col.clone());
                out.push(event_col.clone());
                out.extend(x_cols.iter().cloned());
            }
            Self::DoeFactorial {
                response_col,
                factor_cols,
                ..
            } => {
                out.push(response_col.clone());
                out.extend(factor_cols.iter().cloned());
            }
            Self::Weibull {
                time_col,
                event_col,
                ..
            } => {
                out.push(time_col.clone());
                push_opt(&mut out, event_col);
            }
            Self::PChart {
                defectives_col,
                size_col,
                ..
            } => {
                out.push(defectives_col.clone());
                push_opt(&mut out, size_col);
            }
            Self::UChart {
                defects_col,
                size_col,
                ..
            } => {
                out.push(defects_col.clone());
                push_opt(&mut out, size_col);
            }
            Self::GageRr {
                part_col,
                operator_col,
                meas_col,
                ..
            } => {
                out.push(part_col.clone());
                out.push(operator_col.clone());
                out.push(meas_col.clone());
            }
            Self::KaplanMeier {
                time_col,
                event_col,
                grp_col,
                ..
            } => {
                out.push(time_col.clone());
                out.push(event_col.clone());
                push_opt(&mut out, grp_col);
            }
            Self::Graph {
                x_col,
                y_col,
                grp_col,
                ..
            } => {
                out.push(x_col.clone());
                push_opt(&mut out, y_col);
                push_opt(&mut out, grp_col);
            }
        }
        out
    }

    /// Saved columns appended to the dataset when this analysis finishes.
    pub fn produced_columns(&self) -> Vec<String> {
        match self {
            Self::LinearRegression {
                y_col,
                save_cols: true,
                ..
            } => vec![format!("PRE_{y_col}"), format!("RES_{y_col}")],
            Self::KMeans {
                k,
                save_cluster: true,
                ..
            } => vec![format!("Cluster_K{k}")],
            _ => Vec::new(),
        }
    }

    /// Remap referenced input column names in place according to `map`.
    pub fn remap_columns(&mut self, map: &HashMap<String, String>) {
        match self {
            Self::Descriptives {
                columns, grp_col, ..
            }
            | Self::Frequencies {
                columns, grp_col, ..
            } => {
                remap_vec(columns, map);
                remap_opt(grp_col, map);
            }
            Self::Normality { column, .. }
            | Self::GraphicalSummary { column, .. }
            | Self::OneSampleT { column, .. }
            | Self::OneProportionCol { column, .. }
            | Self::OneVarianceCol { column, .. }
            | Self::GofChiSquare { column, .. }
            | Self::ImrChart { column }
            | Self::XbarRChart { column, .. }
            | Self::ProcessCapability { column, .. }
            | Self::TimeSeries { column, .. } => remap_str(column, map),
            Self::Ratio {
                num_col,
                den_col,
                grp_col,
            } => {
                remap_str(num_col, map);
                remap_str(den_col, map);
                remap_opt(grp_col, map);
            }
            Self::Means { val_col, grp_col }
            | Self::TwoSampleT {
                val_col, grp_col, ..
            }
            | Self::OneWayAnova {
                val_col, grp_col, ..
            }
            | Self::TwoVariances {
                val_col, grp_col, ..
            }
            | Self::MannWhitney {
                val_col, grp_col, ..
            }
            | Self::KruskalWallis {
                val_col, grp_col, ..
            } => {
                remap_str(val_col, map);
                remap_str(grp_col, map);
            }
            Self::PairedT { col1, col2, .. }
            | Self::Wilcoxon { col1, col2, .. }
            | Self::McNemar { col1, col2, .. } => {
                remap_str(col1, map);
                remap_str(col2, map);
            }
            Self::TwoWayAnova {
                val_col,
                factor1,
                factor2,
                ..
            } => {
                remap_str(val_col, map);
                remap_str(factor1, map);
                remap_str(factor2, map);
            }
            Self::TwoProportionsCol {
                column, grp_col, ..
            } => {
                remap_str(column, map);
                remap_str(grp_col, map);
            }
            Self::SummarizedTest { .. } | Self::Probability { .. } | Self::PowerAnalysis { .. } => {
            }
            Self::Correlation { columns, .. }
            | Self::Reliability { columns }
            | Self::FactorPca { columns, .. }
            | Self::KMeans { columns, .. }
            | Self::Friedman { columns, .. }
            | Self::RepeatedAnova { columns, .. }
            | Self::MissingPattern { columns } => remap_vec(columns, map),
            Self::PartialCorr {
                x_col,
                y_col,
                control_cols,
                ..
            } => {
                remap_str(x_col, map);
                remap_str(y_col, map);
                remap_vec(control_cols, map);
            }
            Self::LinearRegression {
                y_col,
                x_cols,
                reference_levels,
                ..
            }
            | Self::LogisticRegression {
                y_col,
                x_cols,
                reference_levels,
                ..
            } => {
                remap_str(y_col, map);
                remap_vec(x_cols, map);
                if !reference_levels.is_empty() {
                    let old_refs = std::mem::take(reference_levels);
                    for (k, v) in old_refs {
                        let new_k = map.get(&k).cloned().unwrap_or(k);
                        reference_levels.insert(new_k, v);
                    }
                }
            }
            Self::HierarchicalRegression {
                y_col,
                blocks,
                reference_levels,
                ..
            } => {
                remap_str(y_col, map);
                for blk in blocks.iter_mut() {
                    remap_vec(blk, map);
                }
                if !reference_levels.is_empty() {
                    let old_refs = std::mem::take(reference_levels);
                    for (k, v) in old_refs {
                        let new_k = map.get(&k).cloned().unwrap_or(k);
                        reference_levels.insert(new_k, v);
                    }
                }
            }
            Self::ChiSquare {
                row_col, col_col, ..
            }
            | Self::FisherExact {
                row_col, col_col, ..
            } => {
                remap_str(row_col, map);
                remap_str(col_col, map);
            }
            Self::Ancova {
                val_col,
                factor_col,
                cov_cols,
                ..
            } => {
                remap_str(val_col, map);
                remap_str(factor_col, map);
                remap_vec(cov_cols, map);
            }
            Self::Manova {
                dv_cols, grp_col, ..
            } => {
                remap_vec(dv_cols, map);
                remap_str(grp_col, map);
            }
            Self::MixedModel {
                y_col,
                x_cols,
                grp_col,
                ..
            } => {
                remap_str(y_col, map);
                remap_vec(x_cols, map);
                remap_str(grp_col, map);
            }
            Self::CoxPh {
                time_col,
                event_col,
                x_cols,
                ..
            } => {
                remap_str(time_col, map);
                remap_str(event_col, map);
                remap_vec(x_cols, map);
            }
            Self::DoeFactorial {
                response_col,
                factor_cols,
                ..
            } => {
                remap_str(response_col, map);
                remap_vec(factor_cols, map);
            }
            Self::Weibull {
                time_col,
                event_col,
                ..
            } => {
                remap_str(time_col, map);
                remap_opt(event_col, map);
            }
            Self::PChart {
                defectives_col,
                size_col,
                ..
            } => {
                remap_str(defectives_col, map);
                remap_opt(size_col, map);
            }
            Self::UChart {
                defects_col,
                size_col,
                ..
            } => {
                remap_str(defects_col, map);
                remap_opt(size_col, map);
            }
            Self::GageRr {
                part_col,
                operator_col,
                meas_col,
                ..
            } => {
                remap_str(part_col, map);
                remap_str(operator_col, map);
                remap_str(meas_col, map);
            }
            Self::KaplanMeier {
                time_col,
                event_col,
                grp_col,
                ..
            } => {
                remap_str(time_col, map);
                remap_str(event_col, map);
                remap_opt(grp_col, map);
            }
            Self::Graph {
                x_col,
                y_col,
                grp_col,
                ..
            } => {
                remap_str(x_col, map);
                remap_opt(y_col, map);
                remap_opt(grp_col, map);
            }
        }
    }
}

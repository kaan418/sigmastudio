use serde::{Deserialize, Serialize};
use sigma_core::dataset::{Dataset, GridSlice, VarType, VariableMeta};
use sigma_core::io::{
    load_golden_grid_json, read_csv_file, read_project_file, read_xlsx_file, write_csv_file,
    write_project_file, write_xlsx_file,
};
use sigma_core::report::{export_report_docx_rich, export_report_html_rich, ReportItem};
use sigma_core::sav::{read_sav_file, write_sav_file};
use sigma_core::stats::{
    ancova_one_way, chi_square_crosstab, column_quick_peek, correlation_matrix,
    descriptives_custom, factor_pca, frequencies_custom, friedman_test, gage_rr_crossed,
    gof_chisquare, graphical_summary, imr_control_chart, kaplan_meier_survival,
    kmeans_clustering, kruskal_wallis_test, linear_regression, logistic_regression,
    mann_whitney_test, mcnemar_test, means_report, normality, one_proportion_col, one_sample_t,
    one_variance_col, one_way_anova, p_chart, paired_t, partial_correlation, power_analysis,
    probability_calc, process_capability, ratio_stats, reliability_cronbach,
    repeated_measures_anova, standalone_graph, summarized_test, time_series_analysis,
    two_proportions_col, two_sample_t, two_variances_test, two_way_anova, u_chart, wilcoxon_test,
    xbar_r_control_chart, AnalysisResult, ColumnPeek,
};
use sigma_core::transform::{
    aggregate_by_group, append_rows, clean_empty_rows, compute_variable, filter_indices,
    filter_rows, find_replace, impute_missing, math_transform, merge_join, rank_cases,
    recode_column, remove_duplicates, reverse_code_likert, sort_rows, stack_columns,
    standardize_columns, unstack_column,
};
use std::path::Path;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use tauri::State;

const EMBEDDED_SAMPLE_JSON: &str = include_str!("../assets/sample_en_80.json");
const EMBEDDED_QC_JSON: &str = include_str!("../assets/sample_qc_60.json");
const EMBEDDED_CLINICAL_JSON: &str = include_str!("../assets/sample_clinical_60.json");

fn read_lock<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write_lock<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize, Deserialize)]
struct ActiveFilter {
    col_name: String,
    operator: String,
    value: String,
    label: String,
}

#[derive(Serialize, Deserialize)]
struct SigmaProject {
    format: String,
    version: String,
    dataset: Dataset,
    #[serde(default)]
    split_col: Option<String>,
    #[serde(default)]
    active_filter: Option<ActiveFilter>,
    #[serde(default)]
    transform_history: Vec<String>,
    #[serde(default)]
    outputs: Vec<serde_json::Value>,
}

#[derive(Serialize)]
struct OpenedProjectDto {
    meta: DatasetMetaDto,
    outputs: Vec<serde_json::Value>,
    transform_history: Vec<String>,
}

struct WorkspaceSnapshot {
    dataset: Dataset,
    split_col: Option<String>,
    active_filter: Option<ActiveFilter>,
    transform_history: Vec<String>,
}

type ViewTuple = (Option<String>, Option<ActiveFilter>, Vec<String>);

struct AppState {
    dataset: RwLock<Dataset>,
    undo_stack: RwLock<Vec<WorkspaceSnapshot>>,
    redo_stack: RwLock<Vec<WorkspaceSnapshot>>,
    split_col: RwLock<Option<String>>,
    active_filter: RwLock<Option<ActiveFilter>>,
    transform_history: RwLock<Vec<String>>,
}

impl AppState {
    fn new() -> Self {
        let initial = load_golden_grid_json(EMBEDDED_SAMPLE_JSON)
            .unwrap_or_else(|_| Dataset::new_blank(50, 8));
        Self {
            dataset: RwLock::new(initial),
            undo_stack: RwLock::new(Vec::new()),
            redo_stack: RwLock::new(Vec::new()),
            split_col: RwLock::new(None),
            active_filter: RwLock::new(None),
            transform_history: RwLock::new(Vec::new()),
        }
    }

    fn capture_views(&self) -> ViewTuple {
        (
            read_lock(&self.split_col).clone(),
            read_lock(&self.active_filter).clone(),
            read_lock(&self.transform_history).clone(),
        )
    }

    fn push_undo_with_views(&self, dataset: Dataset, views: ViewTuple) {
        let (split_col, active_filter, transform_history) = views;
        let mut u = write_lock(&self.undo_stack);
        u.push(WorkspaceSnapshot {
            dataset,
            split_col,
            active_filter,
            transform_history,
        });
        if u.len() > 25 {
            u.remove(0);
        }
        write_lock(&self.redo_stack).clear();
    }

    fn push_undo(&self, dataset: Dataset) {
        let views = self.capture_views();
        self.push_undo_with_views(dataset, views);
    }

    fn clear_views(&self) {
        *write_lock(&self.split_col) = None;
        *write_lock(&self.active_filter) = None;
        write_lock(&self.transform_history).clear();
    }

    fn sync_views_after_schema_change(&self, ds: &Dataset) {
        let mut sc = write_lock(&self.split_col);
        if let Some(ref c) = *sc {
            if ds.col_index(c).is_none() {
                *sc = None;
            }
        }
        let mut af = write_lock(&self.active_filter);
        if let Some(ref f) = *af {
            if ds.col_index(&f.col_name).is_none() {
                *af = None;
            }
        }
    }

    fn on_column_renamed(&self, old_name: &str, new_name: &str) {
        if old_name == new_name {
            return;
        }
        let mut sc = write_lock(&self.split_col);
        if sc.as_deref() == Some(old_name) {
            *sc = Some(new_name.to_string());
        }
        let mut af = write_lock(&self.active_filter);
        if let Some(ref mut f) = *af {
            if f.col_name == old_name {
                f.col_name = new_name.to_string();
                f.label = if f.operator == "not_missing" || f.operator == "is_missing" {
                    format!("{} {}", f.col_name, f.operator)
                } else {
                    format!("{} {} {}", f.col_name, f.operator, f.value)
                };
            }
        }
    }

    fn active_dataset_with_indices(&self) -> Result<(Dataset, Option<Vec<usize>>), String> {
        let ds = read_lock(&self.dataset).clone();
        let filt = read_lock(&self.active_filter).clone();
        if let Some(f) = filt {
            let idxs = filter_indices(&ds, &f.col_name, &f.operator, &f.value)?;
            if idxs.is_empty() {
                return Err(format!("Active Select Cases filter ({}) matches 0 rows.", f.label));
            }
            let sub = ds.subset_by_indices(&idxs);
            Ok((sub, Some(idxs)))
        } else {
            Ok((ds, None))
        }
    }

    fn active_dataset(&self) -> Result<Dataset, String> {
        self.active_dataset_with_indices().map(|(ds, _)| ds)
    }
}

#[derive(Serialize)]
struct DatasetMetaDto {
    total_rows: usize,
    active_rows: usize,
    total_cols: usize,
    can_undo: bool,
    can_redo: bool,
    split_col: Option<String>,
    active_filter_label: Option<String>,
    variables: Vec<VariableMeta>,
}

fn meta_dto(state: &AppState) -> DatasetMetaDto {
    let ds = read_lock(&state.dataset);
    let split_col = read_lock(&state.split_col).clone();
    let filt = read_lock(&state.active_filter).clone();
    let (active_rows, active_filter_label) = if let Some(f) = filt {
        let cnt = filter_indices(&ds, &f.col_name, &f.operator, &f.value)
            .map(|v| v.len())
            .unwrap_or(ds.n_rows);
        (cnt, Some(f.label))
    } else {
        (ds.n_rows, None)
    };
    DatasetMetaDto {
        total_rows: ds.n_rows,
        active_rows,
        total_cols: ds.variables.len(),
        can_undo: !read_lock(&state.undo_stack).is_empty(),
        can_redo: !read_lock(&state.redo_stack).is_empty(),
        split_col,
        active_filter_label,
        variables: ds.variables.clone(),
    }
}

#[tauri::command]
fn get_dataset_meta(state: State<AppState>) -> DatasetMetaDto {
    meta_dto(&state)
}

#[tauri::command]
fn get_grid_slice(
    state: State<AppState>,
    row_start: usize,
    row_count: usize,
    show_labels: bool,
) -> GridSlice {
    let ds = read_lock(&state.dataset);
    ds.get_slice(row_start, row_count, show_labels)
}

#[tauri::command]
fn set_split_file(state: State<AppState>, col: Option<String>) -> Result<DatasetMetaDto, String> {
    if let Some(ref c) = col {
        let ds = read_lock(&state.dataset);
        if ds.col_index(c).is_none() {
            return Err(format!("Split column not found: {c}"));
        }
    }
    *write_lock(&state.split_col) = col.filter(|s| !s.trim().is_empty());
    Ok(meta_dto(&state))
}

#[tauri::command]
fn set_select_cases(
    state: State<AppState>,
    col_name: Option<String>,
    operator: Option<String>,
    value: Option<String>,
) -> Result<DatasetMetaDto, String> {
    let Some(c) = col_name.filter(|s| !s.trim().is_empty()) else {
        *write_lock(&state.active_filter) = None;
        return Ok(meta_dto(&state));
    };
    let op = operator.unwrap_or_else(|| "==".into());
    let val = value.unwrap_or_default();
    let ds = read_lock(&state.dataset);
    let idxs = filter_indices(&ds, &c, &op, &val)?;
    if idxs.is_empty() {
        return Err("Filter matches 0 rows — try a broader condition.".into());
    }
    let label = if op == "not_missing" || op == "is_missing" {
        format!("{c} {op}")
    } else {
        format!("{c} {op} {val}")
    };
    *write_lock(&state.active_filter) = Some(ActiveFilter {
        col_name: c,
        operator: op,
        value: val,
        label,
    });
    drop(ds);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn set_cell(
    state: State<AppState>,
    row: usize,
    col: usize,
    value: String,
) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    ds.set_cell(row, col, &value)?;
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo(old);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn paste_tsv(
    state: State<AppState>,
    start_row: usize,
    start_col: usize,
    tsv: String,
) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    ds.paste_tsv(start_row, start_col, &tsv)?;
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo(old);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn add_rows(state: State<AppState>, count: usize) -> DatasetMetaDto {
    let mut ds = read_lock(&state.dataset).clone();
    ds.add_rows(count);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo(old);
    meta_dto(&state)
}

#[tauri::command]
fn add_column(state: State<AppState>, name: String, is_text: bool) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    let vt = if is_text { VarType::Text } else { VarType::Numeric };
    ds.add_column(name, vt)?;
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo(old);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn delete_column(state: State<AppState>, col: usize) -> Result<DatasetMetaDto, String> {
    let prev_views = state.capture_views();
    let mut ds = read_lock(&state.dataset).clone();
    ds.delete_column(col)?;
    state.sync_views_after_schema_change(&ds);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn update_variable(
    state: State<AppState>,
    col: usize,
    meta: VariableMeta,
) -> Result<DatasetMetaDto, String> {
    let prev_views = state.capture_views();
    let mut ds = read_lock(&state.dataset).clone();
    let old_name = ds
        .variables
        .get(col)
        .map(|v| v.name.clone())
        .ok_or_else(|| "Column index out of bounds".to_string())?;
    ds.update_variable(col, meta)?;
    let new_name = ds.variables[col].name.clone();
    state.on_column_renamed(&old_name, &new_name);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn undo_action(state: State<AppState>) -> DatasetMetaDto {
    let prev = write_lock(&state.undo_stack).pop();
    if let Some(p) = prev {
        let cur_views = state.capture_views();
        let cur_ds = std::mem::replace(&mut *write_lock(&state.dataset), p.dataset);
        *write_lock(&state.split_col) = p.split_col;
        *write_lock(&state.active_filter) = p.active_filter;
        *write_lock(&state.transform_history) = p.transform_history;
        write_lock(&state.redo_stack).push(WorkspaceSnapshot {
            dataset: cur_ds,
            split_col: cur_views.0,
            active_filter: cur_views.1,
            transform_history: cur_views.2,
        });
    }
    meta_dto(&state)
}

#[tauri::command]
fn redo_action(state: State<AppState>) -> DatasetMetaDto {
    let nxt = write_lock(&state.redo_stack).pop();
    if let Some(n) = nxt {
        let cur_views = state.capture_views();
        let cur_ds = std::mem::replace(&mut *write_lock(&state.dataset), n.dataset);
        *write_lock(&state.split_col) = n.split_col;
        *write_lock(&state.active_filter) = n.active_filter;
        *write_lock(&state.transform_history) = n.transform_history;
        write_lock(&state.undo_stack).push(WorkspaceSnapshot {
            dataset: cur_ds,
            split_col: cur_views.0,
            active_filter: cur_views.1,
            transform_history: cur_views.2,
        });
    }
    meta_dto(&state)
}

#[tauri::command]
fn new_blank_dataset(state: State<AppState>) -> DatasetMetaDto {
    let prev_views = state.capture_views();
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), Dataset::new_blank(50, 8));
    state.push_undo_with_views(old, prev_views);
    meta_dto(&state)
}

#[tauri::command]
fn load_sample_dataset(
    state: State<AppState>,
    preset: Option<String>,
) -> Result<DatasetMetaDto, String> {
    let raw = match preset.as_deref() {
        Some("qc") => EMBEDDED_QC_JSON,
        Some("clinical") => EMBEDDED_CLINICAL_JSON,
        _ => EMBEDDED_SAMPLE_JSON,
    };
    let ds = load_golden_grid_json(raw)?;
    let prev_views = state.capture_views();
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn save_sigma_project(
    state: State<AppState>,
    outputs: Vec<serde_json::Value>,
    path: String,
) -> Result<String, String> {
    let proj = SigmaProject {
        format: "sigmastudio-project-v1".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        dataset: read_lock(&state.dataset).clone(),
        split_col: read_lock(&state.split_col).clone(),
        active_filter: read_lock(&state.active_filter).clone(),
        transform_history: read_lock(&state.transform_history).clone(),
        outputs,
    };
    let raw = serde_json::to_string_pretty(&proj)
        .map_err(|e| format!("Failed to serialize project: {e}"))?;
    std::fs::write(&path, raw).map_err(|e| format!("Failed to write .sigma project: {e}"))?;
    Ok(format!("Saved reproducible project to {path}"))
}

#[tauri::command]
fn open_sigma_project(state: State<AppState>, path: String) -> Result<OpenedProjectDto, String> {
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read project file: {e}"))?;
    let prev_views = state.capture_views();
    if let Ok(proj) = serde_json::from_str::<SigmaProject>(&raw) {
        *write_lock(&state.split_col) = proj.split_col;
        *write_lock(&state.active_filter) = proj.active_filter;
        *write_lock(&state.transform_history) = proj.transform_history.clone();
        state.sync_views_after_schema_change(&proj.dataset);
        let old = std::mem::replace(&mut *write_lock(&state.dataset), proj.dataset);
        state.push_undo_with_views(old, prev_views);
        return Ok(OpenedProjectDto {
            meta: meta_dto(&state),
            outputs: proj.outputs,
            transform_history: proj.transform_history,
        });
    }
    // Backwards compatibility with legacy raw-dataset .sigmastudio files
    let ds = read_project_file(Path::new(&path))?;
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(OpenedProjectDto {
        meta: meta_dto(&state),
        outputs: Vec::new(),
        transform_history: Vec::new(),
    })
}

fn load_dataset_from_path(p: &Path) -> Result<Dataset, String> {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "csv" | "txt" => read_csv_file(p),
        "xlsx" | "xls" => read_xlsx_file(p),
        "sav" => read_sav_file(p),
        "sigma" | "sigmastudio" | "json" => {
            if let Ok(raw) = std::fs::read_to_string(p) {
                if let Ok(proj) = serde_json::from_str::<SigmaProject>(&raw) {
                    return Ok(proj.dataset);
                }
            }
            read_project_file(p)
        }
        _ => Err("Supported formats: .sigma, .sav, .csv, .xlsx, .xls, .sigmastudio".into()),
    }
}

#[derive(Serialize)]
struct ExternalFileInfo {
    path: String,
    file_name: String,
    n_rows: usize,
    variables: Vec<String>,
}

#[tauri::command]
fn inspect_external_file(path: String) -> Result<ExternalFileInfo, String> {
    let p = Path::new(&path);
    let ds = load_dataset_from_path(p)?;
    let file_name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&path)
        .to_string();
    Ok(ExternalFileInfo {
        path,
        file_name,
        n_rows: ds.n_rows,
        variables: ds.variables.into_iter().map(|v| v.name).collect(),
    })
}

#[tauri::command]
fn merge_external_file(
    state: State<AppState>,
    path: String,
    mode: String,
    left_key: Option<String>,
    right_key: Option<String>,
) -> Result<TransformResponse, String> {
    let other = load_dataset_from_path(Path::new(&path))?;
    let mut ds = read_lock(&state.dataset).clone();
    let msg = match mode.as_str() {
        "append" => {
            let (added_rows, added_cols) = append_rows(&mut ds, &other)?;
            format!("Appended {added_rows} rows ({added_cols} new column(s) added)")
        }
        "left_join" | "inner_join" => {
            let lk = left_key
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Select a key column from the current dataset.".to_string())?;
            let rk = right_key
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Select a key column from the external file.".to_string())?;
            let jt = if mode == "inner_join" { "inner" } else { "left" };
            let (final_rows, matched, added_cols) = merge_join(&mut ds, &other, &lk, &rk, jt)?;
            let label = if jt == "inner" { "Inner Join" } else { "Left Join" };
            format!(
                "{label} on '{lk}' = '{rk}': {final_rows} rows ({matched} matched, +{added_cols} col(s))"
            )
        }
        _ => return Err(format!("Unsupported merge mode: {mode}")),
    };
    let prev_views = state.capture_views();
    state.sync_views_after_schema_change(&ds);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    write_lock(&state.transform_history).push(msg.clone());
    state.push_undo_with_views(old, prev_views);
    Ok(TransformResponse {
        message: msg,
        meta: meta_dto(&state),
    })
}

#[tauri::command]
fn open_data_file(state: State<AppState>, path: String) -> Result<DatasetMetaDto, String> {
    let ds = load_dataset_from_path(Path::new(&path))?;
    let prev_views = state.capture_views();
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn save_data_file(state: State<AppState>, path: String) -> Result<String, String> {
    let ds = read_lock(&state.dataset);
    let p = Path::new(&path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "csv" => write_csv_file(&ds, p)?,
        "xlsx" => write_xlsx_file(&ds, p)?,
        "sav" => write_sav_file(&ds, p)?,
        "sigmastudio" | "json" => write_project_file(&ds, p)?,
        _ => return Err("Supported export formats: .sav, .csv, .xlsx, .sigmastudio".into()),
    }
    Ok(format!("Saved to {path}"))
}

#[tauri::command]
fn export_report_file(items: Vec<ReportItem>, path: String) -> Result<String, String> {
    if items.is_empty() {
        return Err("No analysis results to export.".into());
    }
    let p = Path::new(&path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "docx" => export_report_docx_rich(&items, p)?,
        "html" | "htm" => export_report_html_rich(&items, p)?,
        _ => return Err("Supported report formats: .docx, .html".into()),
    }
    Ok(format!("Report exported to {path}"))
}

#[tauri::command]
fn get_unique_groups(state: State<AppState>, col: String) -> Result<Vec<(String, String)>, String> {
    match state.active_dataset() {
        Ok(ds) => ds.unique_groups(&col),
        Err(_) => read_lock(&state.dataset).unique_groups(&col),
    }
}

#[tauri::command]
fn get_column_peek(state: State<AppState>, col: String) -> Result<ColumnPeek, String> {
    let ds = state.active_dataset()?;
    column_quick_peek(&ds, &col)
}

#[derive(Deserialize)]
#[serde(tag = "kind")]
enum TransformRequest {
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
}

#[derive(Serialize)]
struct TransformResponse {
    message: String,
    meta: DatasetMetaDto,
}

#[tauri::command]
fn run_transform(
    state: State<AppState>,
    request: TransformRequest,
) -> Result<TransformResponse, String> {
    let mut ds = read_lock(&state.dataset).clone();
    let msg = match request {
        TransformRequest::Compute { target_name, formula } => {
            let valid = compute_variable(&mut ds, &target_name, &formula)?;
            format!("Computed '{target_name}' ({valid} valid values)")
        }
        TransformRequest::Recode { src_col, target_col, rules_text } => {
            let changed = recode_column(&mut ds, &src_col, &target_col, &rules_text)?;
            format!("Recoded '{src_col}' → '{target_col}' ({changed} cells mapped)")
        }
        TransformRequest::Sort { col_name, ascending } => {
            sort_rows(&mut ds, &col_name, ascending)?;
            format!("Sorted by '{col_name}' ({})", if ascending { "Ascending" } else { "Descending" })
        }
        TransformRequest::Filter { col_name, operator, value } => {
            let (before, after) = filter_rows(&mut ds, &col_name, &operator, &value)?;
            format!("Kept {after} of {before} rows (Undo available)")
        }
        TransformRequest::Standardize { columns } => {
            let created = standardize_columns(&mut ds, &columns)?;
            format!("Created Z-Score columns: {}", created.join(", "))
        }
        TransformRequest::Impute { columns, strategy, constant } => {
            let filled = impute_missing(&mut ds, &columns, &strategy, constant)?;
            format!("Imputed {filled} missing cell(s) using {strategy}")
        }
        TransformRequest::FindReplace { col_opt, find, replace } => {
            let cnt = find_replace(&mut ds, col_opt.as_deref(), &find, &replace)?;
            format!("Replaced {cnt} occurrence(s) of '{find}'")
        }
        TransformRequest::RemoveDuplicates { columns } => {
            let removed = remove_duplicates(&mut ds, &columns)?;
            format!("Removed {removed} duplicate row(s)")
        }
        TransformRequest::CleanEmptyRows => {
            let removed = clean_empty_rows(&mut ds);
            format!("Removed {removed} completely empty row(s)")
        }
        TransformRequest::RankCases { columns } => {
            let created = rank_cases(&mut ds, &columns)?;
            format!("Created Rank columns: {}", created.join(", "))
        }
        TransformRequest::MathTransform { columns, op } => {
            let created = math_transform(&mut ds, &columns, &op)?;
            format!("Created columns: {}", created.join(", "))
        }
        TransformRequest::Stack { columns, val_name, grp_name } => {
            let n = stack_columns(&mut ds, &columns, &val_name, &grp_name)?;
            format!("Stacked into {n} rows ({grp_name}, {val_name})")
        }
        TransformRequest::Unstack { val_col, grp_col } => {
            let k = unstack_column(&mut ds, &val_col, &grp_col)?;
            format!("Unstacked '{val_col}' into {k} group columns")
        }
        TransformRequest::Aggregate { grp_col, val_cols } => {
            let k = aggregate_by_group(&mut ds, &grp_col, &val_cols)?;
            format!("Aggregated into {k} group summary rows")
        }
        TransformRequest::ReverseCode { columns, scale_min, scale_max, in_place } => {
            let (cols_out, cnt) = reverse_code_likert(&mut ds, &columns, scale_min, scale_max, in_place)?;
            format!("Reverse-coded {} ({cnt} values on {scale_min}–{scale_max} scale)", cols_out.join(", "))
        }
    };
    let prev_views = state.capture_views();
    state.sync_views_after_schema_change(&ds);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    write_lock(&state.transform_history).push(msg.clone());
    state.push_undo_with_views(old, prev_views);
    Ok(TransformResponse {
        message: msg,
        meta: meta_dto(&state),
    })
}

fn default_alt() -> String { "two-sided".to_string() }
fn default_alpha() -> f64 { 0.05 }
fn default_true() -> bool { true }

#[derive(Deserialize)]
#[serde(tag = "kind")]
enum AnalysisRequest {
    Descriptives {
        columns: Vec<String>,
        #[serde(default)] grp_col: Option<String>,
        #[serde(default)] metrics: Option<Vec<String>>,
    },
    Frequencies {
        columns: Vec<String>,
        chart_type: String,
        #[serde(default = "default_true")] display_tables: bool,
        #[serde(default)] stats: Option<Vec<String>>,
        #[serde(default)] grp_col: Option<String>,
    },
    Normality { column: String, #[serde(default = "default_alpha")] alpha: f64 },
    GraphicalSummary { column: String, #[serde(default = "default_alpha")] alpha: f64 },
    Ratio { num_col: String, den_col: String, grp_col: Option<String> },
    Means { val_col: String, grp_col: String },
    OneSampleT {
        column: String,
        mu0: f64,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    TwoSampleT {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    PairedT {
        col1: String,
        col2: String,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    OneWayAnova {
        val_col: String,
        grp_col: String,
        #[serde(default = "default_alpha")] alpha: f64,
        #[serde(default = "default_true")] show_tukey: bool,
        #[serde(default = "default_true")] show_bonferroni: bool,
        #[serde(default = "default_true")] show_games_howell: bool,
    },
    TwoWayAnova {
        val_col: String,
        factor1: String,
        factor2: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    OneProportionCol {
        column: String,
        success_val: String,
        p0: f64,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    TwoProportionsCol {
        column: String,
        success_val: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    OneVarianceCol {
        column: String,
        sigma0: f64,
        #[serde(default = "default_alt")] alternative: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    TwoVariances {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    SummarizedTest {
        test_type: String,
        params: serde_json::Value,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    Correlation { columns: Vec<String>, method: String },
    PartialCorr {
        x_col: String,
        y_col: String,
        control_cols: Vec<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    LinearRegression {
        y_col: String,
        x_cols: Vec<String>,
        #[serde(default = "default_alpha")] alpha: f64,
        #[serde(default)] save_cols: bool,
    },
    LogisticRegression {
        y_col: String,
        x_cols: Vec<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    Reliability { columns: Vec<String> },
    FactorPca {
        columns: Vec<String>,
        n_factors: Option<usize>,
        #[serde(default = "default_true")] use_varimax: bool,
    },
    KMeans {
        columns: Vec<String>,
        k: usize,
        #[serde(default)] save_cluster: bool,
    },
    ChiSquare {
        row_col: String,
        col_col: String,
        #[serde(default = "default_alpha")] alpha: f64,
        #[serde(default = "default_true")] show_expected: bool,
    },
    GofChiSquare {
        column: String,
        expected_probs: Option<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    MannWhitney {
        val_col: String,
        grp_col: String,
        g1: String,
        g2: String,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    Wilcoxon { col1: String, col2: String, #[serde(default = "default_alpha")] alpha: f64 },
    KruskalWallis {
        val_col: String,
        grp_col: String,
        #[serde(default = "default_alpha")] alpha: f64,
        #[serde(default = "default_true")] show_dunn: bool,
    },
    Friedman { columns: Vec<String>, #[serde(default = "default_alpha")] alpha: f64 },
    McNemar { col1: String, col2: String, #[serde(default = "default_alpha")] alpha: f64 },
    Probability { dist_name: String, mode: String, value: f64, params: serde_json::Value },
    PowerAnalysis {
        test_type: String,
        solve_for: String,
        effect_size: f64,
        #[serde(default = "default_alpha")] alpha: f64,
        power_target: f64,
        sample_n: usize,
    },
    ImrChart { column: String },
    XbarRChart { column: String, subgroup_size: usize },
    ProcessCapability {
        column: String,
        #[serde(default)] lsl: Option<f64>,
        #[serde(default)] usl: Option<f64>,
        #[serde(default)] target: Option<f64>,
        #[serde(default)] subgroup_size: usize,
    },
    RepeatedAnova {
        columns: Vec<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    Ancova {
        val_col: String,
        factor_col: String,
        cov_cols: Vec<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    PChart {
        defectives_col: String,
        #[serde(default)] size_col: Option<String>,
        #[serde(default)] const_size: Option<f64>,
    },
    UChart {
        defects_col: String,
        #[serde(default)] size_col: Option<String>,
        #[serde(default)] const_size: Option<f64>,
    },
    GageRr {
        part_col: String,
        operator_col: String,
        meas_col: String,
        #[serde(default)] tolerance: Option<f64>,
    },
    KaplanMeier {
        time_col: String,
        event_col: String,
        event_val: String,
        #[serde(default)] grp_col: Option<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
    TimeSeries { column: String, ma_window: usize, forecast_steps: usize },
    Graph {
        graph_type: String,
        x_col: String,
        y_col: Option<String>,
        grp_col: Option<String>,
        #[serde(default = "default_alpha")] alpha: f64,
    },
}

fn execute_on_dataset(ds: &Dataset, request: &AnalysisRequest) -> Result<AnalysisResult, String> {
    match request {
        AnalysisRequest::Descriptives { columns, grp_col, metrics } => {
            descriptives_custom(ds, columns, grp_col.as_deref(), metrics.as_deref())
        }
        AnalysisRequest::Frequencies { columns, chart_type, display_tables, stats, grp_col } => {
            frequencies_custom(ds, columns, chart_type, *display_tables, stats.as_deref(), grp_col.as_deref())
        }
        AnalysisRequest::Normality { column, alpha } => normality(ds, column, *alpha),
        AnalysisRequest::GraphicalSummary { column, alpha } => graphical_summary(ds, column, *alpha),
        AnalysisRequest::Ratio { num_col, den_col, grp_col } => {
            ratio_stats(ds, num_col, den_col, grp_col.as_deref())
        }
        AnalysisRequest::Means { val_col, grp_col } => means_report(ds, val_col, grp_col),
        AnalysisRequest::OneSampleT { column, mu0, alternative, alpha } => {
            one_sample_t(ds, column, *mu0, alternative, *alpha)
        }
        AnalysisRequest::TwoSampleT { val_col, grp_col, g1, g2, alternative, alpha } => {
            two_sample_t(ds, val_col, grp_col, g1, g2, alternative, *alpha)
        }
        AnalysisRequest::PairedT { col1, col2, alternative, alpha } => {
            paired_t(ds, col1, col2, alternative, *alpha)
        }
        AnalysisRequest::OneWayAnova { val_col, grp_col, alpha, show_tukey, show_bonferroni, show_games_howell } => {
            one_way_anova(ds, val_col, grp_col, *alpha, *show_tukey, *show_bonferroni, *show_games_howell)
        }
        AnalysisRequest::TwoWayAnova { val_col, factor1, factor2, alpha } => {
            two_way_anova(ds, val_col, factor1, factor2, *alpha)
        }
        AnalysisRequest::OneProportionCol { column, success_val, p0, alternative, alpha } => {
            one_proportion_col(ds, column, success_val, *p0, alternative, *alpha)
        }
        AnalysisRequest::TwoProportionsCol { column, success_val, grp_col, g1, g2, alternative, alpha } => {
            two_proportions_col(ds, column, success_val, grp_col, g1, g2, alternative, *alpha)
        }
        AnalysisRequest::OneVarianceCol { column, sigma0, alternative, alpha } => {
            one_variance_col(ds, column, *sigma0, alternative, *alpha)
        }
        AnalysisRequest::TwoVariances { val_col, grp_col, g1, g2, alpha } => {
            two_variances_test(ds, val_col, grp_col, g1, g2, *alpha)
        }
        AnalysisRequest::Correlation { columns, method } => correlation_matrix(ds, columns, method),
        AnalysisRequest::PartialCorr { x_col, y_col, control_cols, alpha } => {
            partial_correlation(ds, x_col, y_col, control_cols, *alpha)
        }
        AnalysisRequest::LinearRegression { y_col, x_cols, alpha, save_cols } => {
            linear_regression(ds, y_col, x_cols, *alpha, *save_cols)
        }
        AnalysisRequest::LogisticRegression { y_col, x_cols, alpha } => {
            logistic_regression(ds, y_col, x_cols, *alpha)
        }
        AnalysisRequest::Reliability { columns } => reliability_cronbach(ds, columns),
        AnalysisRequest::FactorPca { columns, n_factors, use_varimax } => {
            factor_pca(ds, columns, *n_factors, *use_varimax)
        }
        AnalysisRequest::KMeans { columns, k, save_cluster } => {
            kmeans_clustering(ds, columns, *k, *save_cluster)
        }
        AnalysisRequest::ChiSquare { row_col, col_col, alpha, show_expected } => {
            chi_square_crosstab(ds, row_col, col_col, *alpha, *show_expected)
        }
        AnalysisRequest::GofChiSquare { column, expected_probs, alpha } => {
            gof_chisquare(ds, column, expected_probs.as_deref(), *alpha)
        }
        AnalysisRequest::MannWhitney { val_col, grp_col, g1, g2, alpha } => {
            mann_whitney_test(ds, val_col, grp_col, g1, g2, *alpha)
        }
        AnalysisRequest::Wilcoxon { col1, col2, alpha } => wilcoxon_test(ds, col1, col2, *alpha),
        AnalysisRequest::KruskalWallis { val_col, grp_col, alpha, show_dunn } => {
            kruskal_wallis_test(ds, val_col, grp_col, *alpha, *show_dunn)
        }
        AnalysisRequest::Friedman { columns, alpha } => friedman_test(ds, columns, *alpha),
        AnalysisRequest::McNemar { col1, col2, alpha } => mcnemar_test(ds, col1, col2, *alpha),
        AnalysisRequest::ImrChart { column } => imr_control_chart(ds, column),
        AnalysisRequest::XbarRChart { column, subgroup_size } => {
            xbar_r_control_chart(ds, column, *subgroup_size)
        }
        AnalysisRequest::ProcessCapability { column, lsl, usl, target, subgroup_size } => {
            process_capability(ds, column, *lsl, *usl, *target, *subgroup_size)
        }
        AnalysisRequest::RepeatedAnova { columns, alpha } => {
            repeated_measures_anova(ds, columns, *alpha)
        }
        AnalysisRequest::Ancova { val_col, factor_col, cov_cols, alpha } => {
            ancova_one_way(ds, val_col, factor_col, cov_cols, *alpha)
        }
        AnalysisRequest::PChart { defectives_col, size_col, const_size } => {
            p_chart(ds, defectives_col, size_col.as_deref(), *const_size)
        }
        AnalysisRequest::UChart { defects_col, size_col, const_size } => {
            u_chart(ds, defects_col, size_col.as_deref(), *const_size)
        }
        AnalysisRequest::GageRr { part_col, operator_col, meas_col, tolerance } => {
            gage_rr_crossed(ds, part_col, operator_col, meas_col, *tolerance)
        }
        AnalysisRequest::KaplanMeier { time_col, event_col, event_val, grp_col, alpha } => {
            kaplan_meier_survival(ds, time_col, event_col, event_val, grp_col.as_deref(), *alpha)
        }
        AnalysisRequest::TimeSeries { column, ma_window, forecast_steps } => {
            time_series_analysis(ds, column, *ma_window, *forecast_steps)
        }
        AnalysisRequest::Graph { graph_type, x_col, y_col, grp_col, alpha } => {
            standalone_graph(ds, graph_type, x_col, y_col.as_deref(), grp_col.as_deref(), *alpha)
        }
        AnalysisRequest::SummarizedTest { test_type, params, alpha } => {
            summarized_test(test_type, params, *alpha)
        }
        AnalysisRequest::Probability { dist_name, mode, value, params } => {
            probability_calc(dist_name, mode, *value, params)
        }
        AnalysisRequest::PowerAnalysis { test_type, solve_for, effect_size, alpha, power_target, sample_n } => {
            power_analysis(test_type, solve_for, *effect_size, *alpha, *power_target, *sample_n)
        }
    }
}

#[tauri::command]
fn run_analysis(
    state: State<AppState>,
    request: AnalysisRequest,
) -> Result<AnalysisResult, String> {
    let is_calculator = matches!(
        request,
        AnalysisRequest::SummarizedTest { .. }
            | AnalysisRequest::Probability { .. }
            | AnalysisRequest::PowerAnalysis { .. }
    );
    if is_calculator {
        return execute_on_dataset(&Dataset::new_blank(1, 1), &request);
    }

    let (active_ds, filter_idxs) = state.active_dataset_with_indices()?;
    let split_col = read_lock(&state.split_col).clone();
    let filt_lbl = read_lock(&state.active_filter).as_ref().map(|f| f.label.clone());

    let mut result = if let Some(ref sc) = split_col {
        let subgroups = active_ds.split_by_column(sc)?;
        let mut combined_tables = Vec::new();
        let mut combined_charts = Vec::new();
        let mut decisions = Vec::new();
        let mut apas = Vec::new();
        let mut base_title = String::new();
        let mut r_code = String::new();
        let mut spss_syntax = String::new();

        for (lbl, sub) in subgroups {
            match execute_on_dataset(&sub, &request) {
                Ok(mut r) => {
                    if base_title.is_empty() {
                        base_title = r.title.clone();
                        r_code = r.r_code.clone();
                        spss_syntax = format!("SPLIT FILE SEPARATE BY {sc}.\n{}\nSPLIT FILE OFF.", r.spss_syntax);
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
                }
                Err(err) => {
                    decisions.push(format!("[{sc} = {lbl}] Skipped: {err}"));
                }
            }
        }
        if combined_tables.is_empty() && combined_charts.is_empty() {
            return Err(format!("All subgroups of '{sc}' failed or had insufficient data."));
        }
        AnalysisResult {
            title: format!("{base_title} (Split by {sc})"),
            decision: decisions.join(" | "),
            apa: if apas.is_empty() { None } else { Some(apas.join(" ")) },
            reject_h0: None,
            decision_tone: None,
            tables: combined_tables,
            charts: combined_charts,
            r_code,
            spss_syntax,
            save_columns: None,
        }
    } else {
        execute_on_dataset(&active_ds, &request)?
    };

    if let Some(fl) = filt_lbl {
        result.title = format!("{} [Filter: {}]", result.title, fl);
    }

    if let Some(cols) = result.save_columns.clone() {
        if !cols.is_empty() {
            let mut ds = read_lock(&state.dataset).clone();
            let mut saved_any = false;
            if let Some(ref idxs) = filter_idxs {
                for (name, vals) in &cols {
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
                for (name, vals) in &cols {
                    ds.set_numeric_column(name.clone(), vals.clone());
                    saved_any = true;
                }
            }
            if saved_any {
                let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
                state.push_undo(old);
            } else {
                result.save_columns = None;
            }
        }
    }

    Ok(result)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(err) = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_dataset_meta,
            get_grid_slice,
            set_split_file,
            set_select_cases,
            set_cell,
            paste_tsv,
            add_rows,
            add_column,
            delete_column,
            update_variable,
            undo_action,
            redo_action,
            new_blank_dataset,
            load_sample_dataset,
            open_data_file,
            inspect_external_file,
            merge_external_file,
            save_data_file,
            save_sigma_project,
            open_sigma_project,
            export_report_file,
            get_unique_groups,
            get_column_peek,
            run_transform,
            run_analysis,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("Fatal error while running SigmaStudio: {err}");
    }
}

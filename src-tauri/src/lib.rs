use serde::{Deserialize, Serialize};
use sigma_core::dataset::{ClearScope, ColumnData, Dataset, GridSlice, VarType, VariableMeta};
use sigma_core::io::{
    list_excel_sheets, load_golden_grid_json, read_csv_bytes_noted, read_project_file,
    read_xlsx_file_noted, write_csv_file_for, write_project_file, write_xlsx_file, ExcelSheet,
};
use sigma_core::pipeline::{
    apply_saved_columns, apply_transform_request, execute_analysis_with_views, ActiveFilter,
    AnalysisRequest, TransformRequest,
};
use sigma_core::recipe::{
    execute_recipe, inspect_recipe_against_dataset, load_recipe_file, save_recipe_file,
    validate_recipe, RecipeCompatibility, RecipeRunResult, RecipeStep, SigmaRecipe, RECIPE_FORMAT,
};
use sigma_core::report::{
    export_report_docx_rich, export_report_html_rich, save_chart_png_base64, save_chart_svg,
    ReportItem,
};
use sigma_core::sav::{read_sav_file, sav_losses, write_sav_file};
use sigma_core::stats::{column_quick_peek, AnalysisResult, AssumptionGuard, ColumnPeek};
use sigma_core::syntax::parse_syntax_script;
use sigma_core::transform::{append_rows_noted, filter_indices, merge_join};
use sigma_core::workspace::{merge_views, ViewTuple};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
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
    recipe_steps: Vec<RecipeStep>,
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
    views: ViewTuple,
    /// Views right after the change this snapshot takes back; `None` when that change replaced
    /// the whole dataset, so nothing set on the new data carries over.
    base: Option<ViewTuple>,
}

struct AppState {
    dataset: RwLock<Dataset>,
    undo_stack: RwLock<Vec<WorkspaceSnapshot>>,
    redo_stack: RwLock<Vec<WorkspaceSnapshot>>,
    split_col: RwLock<Option<String>>,
    active_filter: RwLock<Option<ActiveFilter>>,
    transform_history: RwLock<Vec<String>>,
    recipe_steps: RwLock<Vec<RecipeStep>>,
}

impl AppState {
    fn new() -> Self {
        let initial = Dataset::new_empty();
        Self {
            dataset: RwLock::new(initial),
            undo_stack: RwLock::new(Vec::new()),
            redo_stack: RwLock::new(Vec::new()),
            split_col: RwLock::new(None),
            active_filter: RwLock::new(None),
            transform_history: RwLock::new(Vec::new()),
            recipe_steps: RwLock::new(Vec::new()),
        }
    }

    fn capture_views(&self) -> ViewTuple {
        (
            read_lock(&self.split_col).clone(),
            read_lock(&self.active_filter).clone(),
            read_lock(&self.transform_history).clone(),
            read_lock(&self.recipe_steps).clone(),
        )
    }

    fn restore_views(&self, views: ViewTuple) {
        *write_lock(&self.split_col) = views.0;
        *write_lock(&self.active_filter) = views.1;
        *write_lock(&self.transform_history) = views.2;
        *write_lock(&self.recipe_steps) = views.3;
    }

    /// Goes back to `snap` and returns the snapshot that takes this step back again.
    fn swap_in(&self, snap: WorkspaceSnapshot) -> WorkspaceSnapshot {
        let before = self.capture_views();
        let old = std::mem::replace(&mut *write_lock(&self.dataset), snap.dataset);
        let restored = match snap.base {
            Some(ref base) => {
                merge_views(snap.views, base, before.clone(), &old, &read_lock(&self.dataset))
            }
            None => snap.views,
        };
        self.restore_views(restored.clone());
        WorkspaceSnapshot {
            dataset: old,
            views: before,
            base: snap.base.is_some().then_some(restored),
        }
    }

    /// Call after the change is made, with the data and views from before it.
    fn push_undo_with_views(&self, dataset: Dataset, views: ViewTuple) {
        let base = Some(self.capture_views());
        self.push_snapshot(WorkspaceSnapshot { dataset, views, base });
    }

    /// Like `push_undo_with_views`, for changes that replace the whole dataset.
    fn push_undo_replaced(&self, dataset: Dataset, views: ViewTuple) {
        self.push_snapshot(WorkspaceSnapshot { dataset, views, base: None });
    }

    fn undo(&self) {
        let prev = write_lock(&self.undo_stack).pop();
        if let Some(prev) = prev {
            let back = self.swap_in(prev);
            write_lock(&self.redo_stack).push(back);
        }
    }

    fn redo(&self) {
        let next = write_lock(&self.redo_stack).pop();
        if let Some(next) = next {
            let back = self.swap_in(next);
            write_lock(&self.undo_stack).push(back);
        }
    }

    fn push_snapshot(&self, snapshot: WorkspaceSnapshot) {
        let mut u = write_lock(&self.undo_stack);
        u.push(snapshot);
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
        write_lock(&self.recipe_steps).clear();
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
    /// Something the user should know about the file just opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    notice: Option<String>,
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
        notice: None,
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
    let cleaned = col.filter(|s| !s.trim().is_empty());
    if let Some(ref c) = cleaned {
        let ds = read_lock(&state.dataset);
        if ds.col_index(c).is_none() {
            return Err(format!("Split column not found: {c}"));
        }
    }
    *write_lock(&state.split_col) = cleaned.clone();
    write_lock(&state.recipe_steps).push(RecipeStep::SetSplit { col_name: cleaned });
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
        write_lock(&state.recipe_steps).push(RecipeStep::ClearFilter);
        return Ok(meta_dto(&state));
    };
    let op = operator.unwrap_or_else(|| "==".into());
    let val = value.unwrap_or_default();
    let ds = read_lock(&state.dataset);
    let idxs = filter_indices(&ds, &c, &op, &val)?;
    if idxs.is_empty() {
        return Err("Filter matches 0 rows — try a broader condition.".into());
    }
    drop(ds);
    let filter = ActiveFilter::new(c.clone(), op.clone(), val.clone());
    *write_lock(&state.active_filter) = Some(filter);
    write_lock(&state.recipe_steps).push(RecipeStep::SetFilter {
        col_name: c,
        operator: op,
        value: val,
    });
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
    let prev_dims = (ds.n_rows, ds.variables.len());
    let edit = ds.set_cell(row, col, &value)?;
    if edit.old_value != edit.new_value || (ds.n_rows, ds.variables.len()) != prev_dims {
        let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
        state.push_undo(old);
    }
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
fn clear_range(
    state: State<AppState>,
    r1: usize,
    c1: usize,
    r2: usize,
    c2: usize,
) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    let cleared = ds.clear_range(r1, c1, r2, c2)?;
    if cleared > 0 {
        let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
        state.push_undo(old);
    }
    Ok(meta_dto(&state))
}

#[tauri::command]
fn clear_selection(
    state: State<AppState>,
    r1: usize,
    c1: usize,
    r2: usize,
    c2: usize,
    scope: ClearScope,
) -> Result<DatasetMetaDto, String> {
    let prev_views = state.capture_views();
    let mut ds = read_lock(&state.dataset).clone();
    if ds.clear_selection(r1, c1, r2, c2, scope)? {
        state.sync_views_after_schema_change(&ds);
        let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
        state.push_undo_with_views(old, prev_views);
    }
    Ok(meta_dto(&state))
}

#[tauri::command]
fn copy_range_tsv(
    state: State<AppState>,
    r1: usize,
    c1: usize,
    r2: usize,
    c2: usize,
    show_labels: bool,
) -> Result<String, String> {
    let ds = read_lock(&state.dataset);
    ds.copy_range_tsv(r1, c1, r2, c2, show_labels)
}

#[tauri::command]
fn find_edge_cell(
    state: State<AppState>,
    row: usize,
    col: usize,
    dr: isize,
    dc: isize,
) -> (usize, usize) {
    let ds = read_lock(&state.dataset);
    ds.find_edge_cell(row, col, dr, dc)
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
fn insert_row(state: State<AppState>, row: usize) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    let prev_rows = ds.n_rows;
    ds.insert_row_at(row)?;
    if ds.n_rows != prev_rows {
        let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
        state.push_undo(old);
    }
    Ok(meta_dto(&state))
}

#[tauri::command]
fn insert_column(
    state: State<AppState>,
    col: usize,
    name: Option<String>,
    is_text: bool,
) -> Result<DatasetMetaDto, String> {
    let mut ds = read_lock(&state.dataset).clone();
    let vt = if is_text { VarType::Text } else { VarType::Numeric };
    ds.insert_column_at(col, name, vt)?;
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
    let old_name = ds.variables.get(col).map(|v| v.name.clone());
    ds.update_or_create_variable(col, meta)?;
    let new_name = ds.variables[col].name.clone();
    if let Some(prev) = old_name {
        state.on_column_renamed(&prev, &new_name);
    }
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_with_views(old, prev_views);
    Ok(meta_dto(&state))
}

#[tauri::command]
fn undo_action(state: State<AppState>) -> DatasetMetaDto {
    state.undo();
    meta_dto(&state)
}

#[tauri::command]
fn redo_action(state: State<AppState>) -> DatasetMetaDto {
    state.redo();
    meta_dto(&state)
}

#[tauri::command]
fn new_blank_dataset(state: State<AppState>) -> DatasetMetaDto {
    let prev_views = state.capture_views();
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), Dataset::new_empty());
    state.push_undo_replaced(old, prev_views);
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
    state.push_undo_replaced(old, prev_views);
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
        recipe_steps: read_lock(&state.recipe_steps).clone(),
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
    if let Ok(mut proj) = serde_json::from_str::<SigmaProject>(&raw) {
        proj.dataset = proj.dataset.checked()?;
        *write_lock(&state.split_col) = proj.split_col;
        *write_lock(&state.active_filter) = proj.active_filter;
        *write_lock(&state.transform_history) = proj.transform_history.clone();
        *write_lock(&state.recipe_steps) = proj.recipe_steps;
        state.sync_views_after_schema_change(&proj.dataset);
        let old = std::mem::replace(&mut *write_lock(&state.dataset), proj.dataset);
        state.push_undo_replaced(old, prev_views);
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
    state.push_undo_replaced(old, prev_views);
    Ok(OpenedProjectDto {
        meta: meta_dto(&state),
        outputs: Vec::new(),
        transform_history: Vec::new(),
    })
}

fn load_dataset_from_path(p: &Path) -> Result<Dataset, String> {
    load_dataset_noted(p, None).map(|(ds, _)| ds)
}

/// Loads a data file (`sheet` picks the worksheet of an Excel file) with an optional note for the user.
fn load_dataset_noted(p: &Path, sheet: Option<&str>) -> Result<(Dataset, Option<String>), String> {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "csv" | "txt" | "tsv" | "tab" => {
            let bytes = std::fs::read(p).map_err(|e| format!("Failed to read CSV: {e}"))?;
            read_csv_bytes_noted(&bytes)
        }
        "xlsx" | "xls" => read_xlsx_file_noted(p, sheet),
        "sav" => Ok((read_sav_file(p)?, None)),
        "sigma" | "sigmastudio" | "json" => {
            if let Ok(raw) = std::fs::read_to_string(p) {
                if let Ok(proj) = serde_json::from_str::<SigmaProject>(&raw) {
                    return Ok((proj.dataset.checked()?, None));
                }
            }
            Ok((read_project_file(p)?, None))
        }
        _ => Err("Supported formats: .sigma, .sav, .csv, .tsv, .tab, .txt, .xlsx, .xls, .sigmastudio".into()),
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
            let (added_rows, added_cols, notes) = append_rows_noted(&mut ds, &other)?;
            let mut msg = format!("Appended {added_rows} rows ({added_cols} new column(s) added)");
            if !notes.is_empty() {
                msg.push_str(&format!(". Check: {}", notes.join("; ")));
            }
            msg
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

/// Worksheets with data in an Excel file, so the user can pick one.
#[tauri::command]
fn excel_sheets(path: String) -> Result<Vec<ExcelSheet>, String> {
    list_excel_sheets(Path::new(&path))
}

#[tauri::command]
fn open_data_file(
    state: State<AppState>,
    path: String,
    sheet: Option<String>,
) -> Result<DatasetMetaDto, String> {
    let (ds, notice) = load_dataset_noted(Path::new(&path), sheet.as_deref())?;
    let prev_views = state.capture_views();
    state.clear_views();
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    state.push_undo_replaced(old, prev_views);
    Ok(DatasetMetaDto { notice, ..meta_dto(&state) })
}

/// Whether numbers are written with a comma on this computer (3,5), as in Turkey: spreadsheet
/// programs then expect `;` between the columns of a CSV file.
#[cfg(windows)]
fn uses_decimal_comma() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoEx(name: *const u16, kind: u32, data: *mut u16, len: i32) -> i32;
    }
    const LOCALE_SDECIMAL: u32 = 0x0E;
    let mut buf = [0u16; 8];
    // SAFETY: a null name means the user's regional settings; the buffer length is passed along.
    let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_SDECIMAL, buf.as_mut_ptr(), buf.len() as i32) };
    n > 1 && buf[0] == u16::from(b',')
}

#[cfg(not(windows))]
fn uses_decimal_comma() -> bool {
    false
}

#[tauri::command]
fn save_data_file(state: State<AppState>, path: String) -> Result<String, String> {
    let ds = read_lock(&state.dataset);
    let p = Path::new(&path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut notes = Vec::new();
    match ext.as_str() {
        "csv" => write_csv_file_for(&ds, p, uses_decimal_comma())?,
        "xlsx" => write_xlsx_file(&ds, p)?,
        "sav" => {
            write_sav_file(&ds, p)?;
            notes = sav_losses(&ds);
        }
        "sigmastudio" | "json" => write_project_file(&ds, p)?,
        _ => return Err("Supported export formats: .sav, .csv, .xlsx, .sigmastudio".into()),
    }
    if !notes.is_empty() {
        return Ok(format!("Saved to {path}. Note: {}", notes.join("; ")));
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
fn save_chart_export(path: String, format: String, data: String) -> Result<String, String> {
    let p = Path::new(&path);
    match format.to_lowercase().as_str() {
        "png" => {
            let (w, h) = save_chart_png_base64(&data, p)?;
            Ok(format!("Saved 300 DPI PNG ({w}×{h} px) to {path}"))
        }
        "svg" => {
            let bytes = save_chart_svg(&data, p)?;
            Ok(format!("Saved vector SVG ({bytes} bytes) to {path}"))
        }
        _ => Err("Supported chart export formats: png, svg".into()),
    }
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
    let msg = apply_transform_request(&mut ds, &request)?;
    let prev_views = state.capture_views();
    state.sync_views_after_schema_change(&ds);
    let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
    write_lock(&state.transform_history).push(msg.clone());
    write_lock(&state.recipe_steps).push(RecipeStep::Transform {
        label: msg.clone(),
        request,
    });
    state.push_undo_with_views(old, prev_views);
    Ok(TransformResponse {
        message: msg,
        meta: meta_dto(&state),
    })
}

/// Runs beside the window, so a long analysis does not freeze it.
#[tauri::command(async)]
fn run_analysis(
    state: State<'_, AppState>,
    request: AnalysisRequest,
) -> Result<AnalysisResult, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| analyse(&state, request)))
        .unwrap_or_else(|_| Err(COULD_NOT_FINISH.into()))
}

const COULD_NOT_FINISH: &str =
    "This calculation could not be completed with these values. Your data is unchanged.";

/// Whether an analysis that ran beside the window still belongs to the data on screen.
fn same_data(a: &Dataset, b: &Dataset) -> bool {
    let bits = |v: &Option<f64>| v.map(f64::to_bits);
    a.n_rows == b.n_rows
        && a.variables.len() == b.variables.len()
        && a.variables.iter().zip(&b.variables).all(|(x, y)| x.name == y.name && x.missing_codes == y.missing_codes)
        && a.columns.iter().zip(&b.columns).all(|(x, y)| match (x, y) {
            (ColumnData::Numeric(x), ColumnData::Numeric(y)) => x.iter().map(bits).eq(y.iter().map(bits)),
            (ColumnData::Text(x), ColumnData::Text(y)) => x == y,
            _ => false,
        })
}

fn analyse(state: &AppState, request: AnalysisRequest) -> Result<AnalysisResult, String> {
    let is_calculator = matches!(
        request,
        AnalysisRequest::SummarizedTest { .. }
            | AnalysisRequest::Probability { .. }
            | AnalysisRequest::PowerAnalysis { .. }
    );
    if is_calculator {
        let (res, _) =
            execute_analysis_with_views(&Dataset::new_blank(1, 1), &request, None, None)?;
        return Ok(res);
    }

    let ds_snapshot = read_lock(&state.dataset).clone();
    let split_col = read_lock(&state.split_col).clone();
    let active_filter = read_lock(&state.active_filter).clone();

    let (mut result, filter_idxs) = execute_analysis_with_views(
        &ds_snapshot,
        &request,
        split_col.as_deref(),
        active_filter.as_ref(),
    )?;

    if let Some(cols) = result.save_columns.clone().filter(|c| !c.is_empty()) {
        let mut with_columns = ds_snapshot.clone();
        if apply_saved_columns(&mut with_columns, &cols, filter_idxs.as_deref()) {
            let mut current = write_lock(&state.dataset);
            if same_data(&current, &ds_snapshot) {
                let old = std::mem::replace(&mut *current, with_columns);
                drop(current);
                state.push_undo(old);
            } else {
                result.save_columns = None;
                result.guards.push(AssumptionGuard {
                    severity: "warning".into(),
                    assumption: "New Columns Not Added".into(),
                    message: "The data changed while this analysis ran, so its new columns were not added. Run it again to add them.".into(),
                    action_label: None,
                    action_request: None,
                });
            }
        } else {
            result.save_columns = None;
        }
    }

    Ok(result)
}

#[derive(Serialize)]
struct ApplyRecipeDto {
    meta: DatasetMetaDto,
    report: RecipeRunResult,
}

#[tauri::command]
fn get_session_recipe_steps(state: State<AppState>) -> Vec<RecipeStep> {
    read_lock(&state.recipe_steps).clone()
}

#[tauri::command]
fn clear_session_recipe_steps(state: State<AppState>) -> Result<(), String> {
    write_lock(&state.recipe_steps).clear();
    Ok(())
}

#[tauri::command]
fn save_recipe_file_cmd(recipe: SigmaRecipe, path: String) -> Result<String, String> {
    let bytes = save_recipe_file(&recipe, Path::new(&path))?;
    Ok(format!(
        "Saved analysis recipe '{}' ({} steps, {} bytes) to {path}",
        recipe.name.trim(),
        recipe.steps.len(),
        bytes
    ))
}

#[tauri::command]
fn load_recipe_file_cmd(path: String) -> Result<SigmaRecipe, String> {
    let p = Path::new(&path);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext == "sigma" || ext == "sigmastudio" {
        const MAX_PROJECT_IMPORT_BYTES: u64 = 50 * 1024 * 1024;
        let meta = std::fs::metadata(p)
            .map_err(|e| format!("Failed to inspect project file: {e}"))?;
        if meta.len() > MAX_PROJECT_IMPORT_BYTES {
            return Err(format!(
                "Project file exceeds the maximum {MAX_PROJECT_IMPORT_BYTES}-byte recipe extraction limit."
            ));
        }
        let raw = std::fs::read_to_string(p)
            .map_err(|e| format!("Failed to read project file: {e}"))?;
        let proj: SigmaProject = serde_json::from_str(&raw)
            .map_err(|e| format!("File does not contain a saved SigmaStudio project: {e}"))?;
        let mut steps = proj.recipe_steps;
        for out in proj.outputs.iter().rev() {
            let Some(req_val) = out.get("request") else {
                continue;
            };
            let Ok(req) = serde_json::from_value::<AnalysisRequest>(req_val.clone()) else {
                continue;
            };
            let label = out
                .get("result")
                .and_then(|r| r.get("title"))
                .and_then(|t| t.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Saved Analysis")
                .to_string();
            let chart_styles = out
                .get("result")
                .and_then(|r| r.get("charts"))
                .and_then(|c| c.as_array())
                .map(|arr| arr.iter().map(|ch| ch.get("style").cloned()).collect())
                .unwrap_or_default();
            steps.push(RecipeStep::Analysis {
                label,
                request: req,
                chart_styles,
            });
        }
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Extracted Project Recipe")
            .to_string();
        let recipe = SigmaRecipe {
            format: RECIPE_FORMAT.to_string(),
            version: proj.version,
            name,
            description: format!("Extracted from {}", p.file_name().and_then(|s| s.to_str()).unwrap_or("project")),
            created_at: String::new(),
            steps,
        };
        validate_recipe(&recipe)?;
        return Ok(recipe);
    }

    load_recipe_file(p)
}

#[tauri::command]
fn inspect_recipe_compatibility(
    state: State<AppState>,
    recipe: SigmaRecipe,
    external_data_path: Option<String>,
) -> Result<RecipeCompatibility, String> {
    if let Some(ext_path) = external_data_path.filter(|s| !s.trim().is_empty()) {
        let ds = load_dataset_from_path(Path::new(&ext_path))?;
        inspect_recipe_against_dataset(&recipe, &ds)
    } else {
        let ds = read_lock(&state.dataset);
        inspect_recipe_against_dataset(&recipe, &ds)
    }
}

#[tauri::command]
fn apply_recipe_cmd(
    state: State<AppState>,
    recipe: SigmaRecipe,
    column_map: HashMap<String, String>,
    external_data_path: Option<String>,
    stop_on_transform_error: bool,
) -> Result<ApplyRecipeDto, String> {
    let ext_path = external_data_path.filter(|s| !s.trim().is_empty());
    let is_external = ext_path.is_some();

    let mut work_ds = if let Some(ref path_str) = ext_path {
        load_dataset_from_path(Path::new(path_str))?
    } else {
        read_lock(&state.dataset).clone()
    };
    let mut work_split = if is_external {
        None
    } else {
        read_lock(&state.split_col).clone()
    };
    let mut work_filter = if is_external {
        None
    } else {
        read_lock(&state.active_filter).clone()
    };

    let report = execute_recipe(
        &mut work_ds,
        &mut work_split,
        &mut work_filter,
        &recipe,
        &column_map,
        stop_on_transform_error,
    )?;

    if report.aborted {
        return Ok(ApplyRecipeDto {
            meta: meta_dto(&state),
            report,
        });
    }

    let prev_views = state.capture_views();
    *write_lock(&state.split_col) = work_split;
    *write_lock(&state.active_filter) = work_filter;
    state.sync_views_after_schema_change(&work_ds);

    if is_external {
        let mut hist = write_lock(&state.transform_history);
        hist.clear();
        for rep in &report.step_reports {
            if rep.ok && rep.kind == "transform" {
                hist.push(rep.message.clone());
            }
        }
        drop(hist);
        let mut rec = write_lock(&state.recipe_steps);
        rec.clear();
        for step in &recipe.steps {
            if !matches!(step, RecipeStep::Analysis { .. }) {
                rec.push(step.clone());
            }
        }
    } else {
        let mut hist = write_lock(&state.transform_history);
        for rep in &report.step_reports {
            if rep.ok && rep.kind == "transform" {
                hist.push(rep.message.clone());
            }
        }
        drop(hist);
        let mut rec = write_lock(&state.recipe_steps);
        for step in &recipe.steps {
            if !matches!(step, RecipeStep::Analysis { .. }) {
                rec.push(step.clone());
            }
        }
    }

    let old_ds = std::mem::replace(&mut *write_lock(&state.dataset), work_ds);
    if is_external {
        state.push_undo_replaced(old_ds, prev_views);
    } else {
        state.push_undo_with_views(old_ds, prev_views);
    }

    Ok(ApplyRecipeDto {
        meta: meta_dto(&state),
        report,
    })
}

#[tauri::command]
fn run_syntax_script_cmd(
    state: State<AppState>,
    script: String,
    stop_on_transform_error: bool,
) -> Result<ApplyRecipeDto, String> {
    let steps = parse_syntax_script(&script)?;
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        name: "Syntax Script".to_string(),
        description: String::new(),
        created_at: String::new(),
        steps: steps.clone(),
    };

    let mut work_ds = read_lock(&state.dataset).clone();
    let mut work_split = read_lock(&state.split_col).clone();
    let mut work_filter = read_lock(&state.active_filter).clone();

    let report = execute_recipe(
        &mut work_ds,
        &mut work_split,
        &mut work_filter,
        &recipe,
        &HashMap::new(),
        stop_on_transform_error,
    )?;

    if report.aborted {
        return Ok(ApplyRecipeDto {
            meta: meta_dto(&state),
            report,
        });
    }

    let prev_views = state.capture_views();
    *write_lock(&state.split_col) = work_split;
    *write_lock(&state.active_filter) = work_filter;
    state.sync_views_after_schema_change(&work_ds);

    let mut hist = write_lock(&state.transform_history);
    for rep in &report.step_reports {
        if rep.ok && rep.kind == "transform" {
            hist.push(rep.message.clone());
        }
    }
    drop(hist);
    let mut rec = write_lock(&state.recipe_steps);
    for step in &steps {
        if !matches!(step, RecipeStep::Analysis { .. }) {
            rec.push(step.clone());
        }
    }
    drop(rec);

    let old_ds = std::mem::replace(&mut *write_lock(&state.dataset), work_ds);
    state.push_undo_with_views(old_ds, prev_views);

    Ok(ApplyRecipeDto {
        meta: meta_dto(&state),
        report,
    })
}

/// File this window was started with; read once by the UI when it is ready.
struct StartupFile(Mutex<Option<String>>);

const POSITION_ARG: &str = "--window-at=";

/// Splits the command line into the file to open and the position of the window.
fn parse_launch_args<I: IntoIterator<Item = String>>(args: I) -> (Option<String>, Option<(i32, i32)>) {
    let mut file = None;
    let mut position = None;
    for arg in args {
        if let Some(at) = arg.strip_prefix(POSITION_ARG) {
            position = at
                .split_once(',')
                .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        } else if file.is_none() && !arg.starts_with('-') {
            file = Some(arg);
        }
    }
    (file, position)
}

#[tauri::command]
fn take_startup_file(startup: State<StartupFile>) -> Option<String> {
    startup.0.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// Each window is its own process, so every dataset keeps its own data, undo history and outputs.
#[tauri::command]
fn open_in_new_window(window: tauri::Window, path: Option<String>) -> Result<(), String> {
    // Inside an AppImage the running binary lives in a temporary mount; start the image itself.
    let exe = match std::env::var_os("APPIMAGE") {
        Some(image) => std::path::PathBuf::from(image),
        None => std::env::current_exe().map_err(|e| format!("Could not open a new window: {e}"))?,
    };
    let mut cmd = std::process::Command::new(exe);
    if !window.is_maximized().unwrap_or(false) {
        if let (Ok(pos), Ok(Some(mon))) = (window.outer_position(), window.current_monitor()) {
            // Cascade; start again from the corner once the window would leave the screen.
            let (mx, my) = (mon.position().x, mon.position().y);
            let (mut x, mut y) = (pos.x + 36, pos.y + 36);
            if x > mx + mon.size().width as i32 / 2 || y > my + mon.size().height as i32 / 2 {
                (x, y) = (mx + 24, my + 24);
            }
            cmd.arg(format!("{POSITION_ARG}{x},{y}"));
        }
    }
    if let Some(p) = path {
        cmd.arg(p);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not open a new window: {e}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// A panic inside a command becomes an error message instead of closing the program.
fn keep_alive<R: tauri::Runtime>(
    handler: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let resolver = invoke.resolver.clone();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(invoke))).unwrap_or_else(|_| {
            resolver.reject(COULD_NOT_FINISH);
            true
        })
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (file, position) = parse_launch_args(std::env::args().skip(1));
    let startup_file = StartupFile(Mutex::new(file));
    if let Err(err) = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .manage(startup_file)
        .setup(move |app| {
            // Built here instead of from the config alone: Paste in the right-click menu reads the
            // clipboard, which the web view otherwise blocks behind a permission prompt.
            let config = &app.config().app.windows[0];
            let win = tauri::WebviewWindowBuilder::from_config(app.handle(), config)?
                .enable_clipboard_access()
                .build()?;
            if let Some((x, y)) = position {
                // A window that cannot be moved still works; keep the default position then.
                let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
            }
            Ok(())
        })
        .invoke_handler(keep_alive(tauri::generate_handler![
            get_dataset_meta,
            get_grid_slice,
            set_split_file,
            set_select_cases,
            set_cell,
            paste_tsv,
            clear_range,
            clear_selection,
            take_startup_file,
            open_in_new_window,
            copy_range_tsv,
            find_edge_cell,
            add_rows,
            add_column,
            insert_row,
            insert_column,
            delete_column,
            update_variable,
            undo_action,
            redo_action,
            new_blank_dataset,
            load_sample_dataset,
            open_data_file,
            excel_sheets,
            inspect_external_file,
            merge_external_file,
            save_data_file,
            save_sigma_project,
            open_sigma_project,
            export_report_file,
            save_chart_export,
            get_unique_groups,
            get_column_peek,
            run_transform,
            run_analysis,
            get_session_recipe_steps,
            clear_session_recipe_steps,
            save_recipe_file_cmd,
            load_recipe_file_cmd,
            inspect_recipe_compatibility,
            apply_recipe_cmd,
            run_syntax_script_cmd,
        ]))
        .run(tauri::generate_context!())
    {
        eprintln!("Fatal error while running SigmaStudio: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Edit a cell, then switch a filter on, then undo: the filter must stay.
    #[test]
    fn undo_keeps_a_filter_set_after_the_edit() {
        let state = AppState::new();
        let edit = |v: &str| {
            let mut ds = read_lock(&state.dataset).clone();
            ds.set_cell(0, 0, v).unwrap();
            let old = std::mem::replace(&mut *write_lock(&state.dataset), ds);
            state.push_undo(old);
        };
        edit("1");
        edit("2");
        let name = read_lock(&state.dataset).variables[0].name.clone();
        let filter = ActiveFilter::new(name, "not_missing".into(), String::new());
        *write_lock(&state.active_filter) = Some(filter.clone());
        state.undo();
        assert_eq!(read_lock(&state.dataset).columns[0].raw_string(0), "1");
        assert_eq!(*read_lock(&state.active_filter), Some(filter.clone()));
        state.redo();
        assert_eq!(read_lock(&state.dataset).columns[0].raw_string(0), "2");
        assert_eq!(*read_lock(&state.active_filter), Some(filter));
        // The first edit created the variable: without it there is nothing to filter on.
        state.undo();
        state.undo();
        assert_eq!(*read_lock(&state.active_filter), None);
    }

    #[test]
    fn launch_args_give_file_and_position() {
        let args = |v: &[&str]| parse_launch_args(v.iter().map(|s| s.to_string()));
        assert_eq!(args(&[]), (None, None));
        assert_eq!(
            args(&["--window-at=-20,36", r"C:\Veri\anket sonuç.csv"]),
            (Some(r"C:\Veri\anket sonuç.csv".into()), Some((-20, 36)))
        );
        assert_eq!(args(&["--window-at=x", "--flag"]), (None, None));
    }
}

use serde::{Deserialize, Serialize};
use sigma_core::dataset::{ClearScope, Dataset, VarType, VariableMeta};
use sigma_core::io::{load_golden_grid_json, read_csv_bytes_noted, write_csv_string};
use sigma_core::pipeline::{
    apply_saved_columns, apply_transform_request, execute_analysis_with_views, ActiveFilter,
    AnalysisRequest, TransformRequest,
};
use sigma_core::recipe::{
    execute_recipe, inspect_recipe_against_dataset, parse_recipe_json, serialize_recipe_json,
    validate_recipe, RecipeRunResult, RecipeStep, SigmaRecipe, RECIPE_FORMAT,
};
use sigma_core::report::{
    export_report_docx_bytes, export_report_html_string, validate_chart_png_base64,
    validate_chart_svg, ReportItem,
};
use sigma_core::sav::{read_sav_bytes, write_sav_bytes};
use sigma_core::stats::column_quick_peek;
use sigma_core::syntax::parse_syntax_script;
use sigma_core::transform::{append_rows_noted, filter_indices, merge_join};
use sigma_core::workspace::{merge_views, ViewTuple};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

const EMBEDDED_SAMPLE_JSON: &str = include_str!("../../../src-tauri/assets/sample_en_80.json");
const EMBEDDED_QC_JSON: &str = include_str!("../../../src-tauri/assets/sample_qc_60.json");
const EMBEDDED_CLINICAL_JSON: &str =
    include_str!("../../../src-tauri/assets/sample_clinical_60.json");

const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const MAX_EXTERNAL_FILES: usize = 20;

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

#[derive(Serialize)]
struct ExternalFileInfo {
    path: String,
    file_name: String,
    n_rows: usize,
    variables: Vec<String>,
}

#[derive(Serialize)]
struct TransformResponse {
    message: String,
    meta: DatasetMetaDto,
}

#[derive(Serialize)]
struct ApplyRecipeDto {
    meta: DatasetMetaDto,
    report: RecipeRunResult,
}

struct WorkspaceSnapshot {
    dataset: Dataset,
    views: ViewTuple,
    /// Views right after the change this snapshot takes back; `None` when that change replaced
    /// the whole dataset, so nothing set on the new data carries over.
    base: Option<ViewTuple>,
}

fn to_js_err(msg: String) -> JsValue {
    JsValue::from_str(&msg)
}

fn to_json<T: Serialize>(val: &T) -> Result<String, String> {
    serde_json::to_string(val).map_err(|e| format!("Serialization error: {e}"))
}

fn file_extension_lower(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rsplit_once('.') {
        Some((_, ext)) => ext.to_ascii_lowercase(),
        None => String::new(),
    }
}

fn file_stem(name: &str) -> &str {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.trim().is_empty() => stem,
        _ => base,
    }
}

fn file_basename(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn load_dataset_from_bytes(file_name: &str, bytes: &[u8]) -> Result<Dataset, String> {
    load_dataset_noted(file_name, bytes).map(|(ds, _)| ds)
}

/// Loads an uploaded data file with an optional note for the user.
fn load_dataset_noted(file_name: &str, bytes: &[u8]) -> Result<(Dataset, Option<String>), String> {
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(format!(
            "File size ({} bytes) exceeds the 50 MB browser demo limit.",
            bytes.len()
        ));
    }
    let ext = file_extension_lower(file_name);
    match ext.as_str() {
        "csv" | "txt" | "tsv" | "tab" => read_csv_bytes_noted(bytes),
        "sav" => Ok((read_sav_bytes(bytes)?, None)),
        "sigma" | "sigmastudio" | "json" => {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| "File is not valid UTF-8 JSON.".to_string())?;
            if let Ok(proj) = serde_json::from_str::<SigmaProject>(text) {
                return Ok((proj.dataset.checked()?, None));
            }
            serde_json::from_str::<Dataset>(text)
                .map_err(|e| format!("Invalid .sigmastudio file: {e}"))?
                .checked()
                .map(|ds| (ds, None))
        }
        "xlsx" | "xls" => Err(
            "Excel (.xlsx/.xls) import is available in the native Desktop app (~6 MB). In the browser WASM demo, upload .csv, .tsv, .sav, .sigma, or .sigmarecipe."
                .to_string(),
        ),
        _ => Err("Supported browser formats: .sigma, .sav, .csv, .tsv, .tab, .txt, .sigmastudio".into()),
    }
}

#[wasm_bindgen]
pub struct WasmWorkspace {
    dataset: Dataset,
    undo_stack: Vec<WorkspaceSnapshot>,
    redo_stack: Vec<WorkspaceSnapshot>,
    split_col: Option<String>,
    active_filter: Option<ActiveFilter>,
    transform_history: Vec<String>,
    recipe_steps: Vec<RecipeStep>,
    external_files: HashMap<String, Dataset>,
    external_order: Vec<String>,
}

impl Default for WasmWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmWorkspace {
    fn capture_views(&self) -> ViewTuple {
        (
            self.split_col.clone(),
            self.active_filter.clone(),
            self.transform_history.clone(),
            self.recipe_steps.clone(),
        )
    }

    /// Goes back to `snap` and returns the snapshot that takes this step back again.
    fn swap_in(&mut self, snap: WorkspaceSnapshot) -> WorkspaceSnapshot {
        let before = self.capture_views();
        let old = std::mem::replace(&mut self.dataset, snap.dataset);
        let restored = match snap.base {
            Some(ref base) => merge_views(snap.views, base, before.clone(), &old, &self.dataset),
            None => snap.views,
        };
        (self.split_col, self.active_filter, self.transform_history, self.recipe_steps) =
            restored.clone();
        WorkspaceSnapshot {
            dataset: old,
            views: before,
            base: snap.base.is_some().then_some(restored),
        }
    }

    /// Call after the change is made, with the data and views from before it.
    fn push_undo_with_views(&mut self, dataset: Dataset, views: ViewTuple) {
        let base = Some(self.capture_views());
        self.push_snapshot(WorkspaceSnapshot { dataset, views, base });
    }

    /// Like `push_undo_with_views`, for changes that replace the whole dataset.
    fn push_undo_replaced(&mut self, dataset: Dataset, views: ViewTuple) {
        self.push_snapshot(WorkspaceSnapshot { dataset, views, base: None });
    }

    fn push_snapshot(&mut self, snapshot: WorkspaceSnapshot) {
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > 25 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn push_undo(&mut self, dataset: Dataset) {
        let views = self.capture_views();
        self.push_undo_with_views(dataset, views);
    }

    fn clear_views(&mut self) {
        self.split_col = None;
        self.active_filter = None;
        self.transform_history.clear();
        self.recipe_steps.clear();
    }

    fn sync_views_after_schema_change(&mut self) {
        if let Some(ref c) = self.split_col {
            if self.dataset.col_index(c).is_none() {
                self.split_col = None;
            }
        }
        if let Some(ref f) = self.active_filter {
            if self.dataset.col_index(&f.col_name).is_none() {
                self.active_filter = None;
            }
        }
    }

    fn sync_views_after_schema_change_for(&mut self, ds: &Dataset) {
        if let Some(ref c) = self.split_col {
            if ds.col_index(c).is_none() {
                self.split_col = None;
            }
        }
        if let Some(ref f) = self.active_filter {
            if ds.col_index(&f.col_name).is_none() {
                self.active_filter = None;
            }
        }
    }

    fn on_column_renamed(&mut self, old_name: &str, new_name: &str) {
        if old_name == new_name {
            return;
        }
        if self.split_col.as_deref() == Some(old_name) {
            self.split_col = Some(new_name.to_string());
        }
        if let Some(ref mut f) = self.active_filter {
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

    fn meta_dto(&self) -> DatasetMetaDto {
        let (active_rows, active_filter_label) = if let Some(ref f) = self.active_filter {
            let cnt = filter_indices(&self.dataset, &f.col_name, &f.operator, &f.value)
                .map(|v| v.len())
                .unwrap_or(self.dataset.n_rows);
            (cnt, Some(f.label.clone()))
        } else {
            (self.dataset.n_rows, None)
        };
        DatasetMetaDto {
            total_rows: self.dataset.n_rows,
            active_rows,
            total_cols: self.dataset.variables.len(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            split_col: self.split_col.clone(),
            active_filter_label,
            variables: self.dataset.variables.clone(),
            notice: None,
        }
    }

    fn active_dataset(&self) -> Result<Dataset, String> {
        if let Some(ref f) = self.active_filter {
            let idxs = filter_indices(&self.dataset, &f.col_name, &f.operator, &f.value)?;
            if idxs.is_empty() {
                return Err(format!(
                    "Active Select Cases filter ({}) matches 0 rows.",
                    f.label
                ));
            }
            Ok(self.dataset.subset_by_indices(&idxs))
        } else {
            Ok(self.dataset.clone())
        }
    }

    pub fn inner_get_dataset_meta(&self) -> Result<String, String> {
        to_json(&self.meta_dto())
    }

    pub fn inner_get_grid_slice(
        &self,
        row_start: usize,
        row_count: usize,
        show_labels: bool,
    ) -> Result<String, String> {
        to_json(&self.dataset.get_slice(row_start, row_count, show_labels))
    }

    pub fn inner_get_column_peek(&self, col: &str) -> Result<String, String> {
        let ds = self.active_dataset()?;
        let peek = column_quick_peek(&ds, col)?;
        to_json(&peek)
    }

    pub fn inner_set_split_file(&mut self, col: Option<String>) -> Result<String, String> {
        let cleaned = col.filter(|s| !s.trim().is_empty());
        if let Some(ref c) = cleaned {
            if self.dataset.col_index(c).is_none() {
                return Err(format!("Split column not found: {c}"));
            }
        }
        self.split_col = cleaned.clone();
        self.recipe_steps.push(RecipeStep::SetSplit { col_name: cleaned });
        to_json(&self.meta_dto())
    }

    pub fn inner_set_select_cases(
        &mut self,
        col_name: Option<String>,
        operator: Option<String>,
        value: Option<String>,
    ) -> Result<String, String> {
        let Some(c) = col_name.filter(|s| !s.trim().is_empty()) else {
            self.active_filter = None;
            self.recipe_steps.push(RecipeStep::ClearFilter);
            return to_json(&self.meta_dto());
        };
        let op = operator.unwrap_or_else(|| "==".into());
        let val = value.unwrap_or_default();
        let idxs = filter_indices(&self.dataset, &c, &op, &val)?;
        if idxs.is_empty() {
            return Err("Filter matches 0 rows — try a broader condition.".into());
        }
        let filter = ActiveFilter::new(c.clone(), op.clone(), val.clone());
        self.active_filter = Some(filter);
        self.recipe_steps.push(RecipeStep::SetFilter {
            col_name: c,
            operator: op,
            value: val,
        });
        to_json(&self.meta_dto())
    }

    pub fn inner_set_cell(&mut self, row: usize, col: usize, value: &str) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        let prev_dims = (ds.n_rows, ds.variables.len());
        let edit = ds.set_cell(row, col, value)?;
        if edit.old_value != edit.new_value || (ds.n_rows, ds.variables.len()) != prev_dims {
            let old = std::mem::replace(&mut self.dataset, ds);
            self.push_undo(old);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_paste_tsv(
        &mut self,
        start_row: usize,
        start_col: usize,
        tsv: &str,
    ) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        ds.paste_tsv(start_row, start_col, tsv)?;
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo(old);
        to_json(&self.meta_dto())
    }

    pub fn inner_clear_range(
        &mut self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
    ) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        let cleared = ds.clear_range(r1, c1, r2, c2)?;
        if cleared > 0 {
            let old = std::mem::replace(&mut self.dataset, ds);
            self.push_undo(old);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_clear_selection(
        &mut self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        scope: &str,
    ) -> Result<String, String> {
        let scope: ClearScope = serde_json::from_value(serde_json::json!(scope))
            .map_err(|e| format!("Invalid clear scope: {e}"))?;
        let prev_views = self.capture_views();
        let mut ds = self.dataset.clone();
        if ds.clear_selection(r1, c1, r2, c2, scope)? {
            self.sync_views_after_schema_change_for(&ds);
            let old = std::mem::replace(&mut self.dataset, ds);
            self.push_undo_with_views(old, prev_views);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_copy_range_tsv(
        &self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        show_labels: bool,
    ) -> Result<String, String> {
        self.dataset.copy_range_tsv(r1, c1, r2, c2, show_labels)
    }

    pub fn inner_find_edge_cell(
        &self,
        row: usize,
        col: usize,
        dr: isize,
        dc: isize,
    ) -> Result<String, String> {
        let (r, c) = self.dataset.find_edge_cell(row, col, dr, dc);
        to_json(&(r, c))
    }

    pub fn inner_add_rows(&mut self, count: usize) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        ds.add_rows(count);
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo(old);
        to_json(&self.meta_dto())
    }

    pub fn inner_add_column(&mut self, name: &str, is_text: bool) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        let vt = if is_text { VarType::Text } else { VarType::Numeric };
        ds.add_column(name.to_string(), vt)?;
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo(old);
        to_json(&self.meta_dto())
    }

    pub fn inner_insert_row(&mut self, row: usize) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        let prev_rows = ds.n_rows;
        ds.insert_row_at(row)?;
        if ds.n_rows != prev_rows {
            let old = std::mem::replace(&mut self.dataset, ds);
            self.push_undo(old);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_insert_column(
        &mut self,
        col: usize,
        name: Option<String>,
        is_text: bool,
    ) -> Result<String, String> {
        let mut ds = self.dataset.clone();
        let vt = if is_text { VarType::Text } else { VarType::Numeric };
        ds.insert_column_at(col, name, vt)?;
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo(old);
        to_json(&self.meta_dto())
    }

    pub fn inner_delete_column(&mut self, col: usize) -> Result<String, String> {
        let prev_views = self.capture_views();
        let mut ds = self.dataset.clone();
        ds.delete_column(col)?;
        self.sync_views_after_schema_change_for(&ds);
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo_with_views(old, prev_views);
        to_json(&self.meta_dto())
    }

    pub fn inner_update_variable(&mut self, col: usize, meta_json: &str) -> Result<String, String> {
        let meta: VariableMeta =
            serde_json::from_str(meta_json).map_err(|e| format!("Invalid variable metadata: {e}"))?;
        let prev_views = self.capture_views();
        let mut ds = self.dataset.clone();
        let old_name = ds.variables.get(col).map(|v| v.name.clone());
        ds.update_or_create_variable(col, meta)?;
        let new_name = ds.variables[col].name.clone();
        if let Some(prev) = old_name {
            self.on_column_renamed(&prev, &new_name);
        }
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo_with_views(old, prev_views);
        to_json(&self.meta_dto())
    }

    pub fn inner_undo_action(&mut self) -> Result<String, String> {
        if let Some(prev) = self.undo_stack.pop() {
            let back = self.swap_in(prev);
            self.redo_stack.push(back);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_redo_action(&mut self) -> Result<String, String> {
        if let Some(next) = self.redo_stack.pop() {
            let back = self.swap_in(next);
            self.undo_stack.push(back);
        }
        to_json(&self.meta_dto())
    }

    pub fn inner_new_blank_dataset(&mut self) -> Result<String, String> {
        let prev_views = self.capture_views();
        self.clear_views();
        let old = std::mem::replace(&mut self.dataset, Dataset::new_empty());
        self.push_undo_replaced(old, prev_views);
        to_json(&self.meta_dto())
    }

    pub fn inner_load_sample_dataset(&mut self, preset: &str) -> Result<String, String> {
        let raw = match preset {
            "qc" => EMBEDDED_QC_JSON,
            "clinical" => EMBEDDED_CLINICAL_JSON,
            _ => EMBEDDED_SAMPLE_JSON,
        };
        let ds = load_golden_grid_json(raw)?;
        let prev_views = self.capture_views();
        self.clear_views();
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo_replaced(old, prev_views);
        to_json(&self.meta_dto())
    }

    pub fn inner_open_data_bytes(&mut self, file_name: &str, bytes: &[u8]) -> Result<String, String> {
        let (ds, notice) = load_dataset_noted(file_name, bytes)?;
        let prev_views = self.capture_views();
        self.clear_views();
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo_replaced(old, prev_views);
        to_json(&DatasetMetaDto { notice, ..self.meta_dto() })
    }

    pub fn inner_open_sigma_project_str(&mut self, raw: &str) -> Result<String, String> {
        if raw.len() > MAX_UPLOAD_BYTES {
            return Err("Project file exceeds the 50 MB browser demo limit.".into());
        }
        let prev_views = self.capture_views();
        if let Ok(mut proj) = serde_json::from_str::<SigmaProject>(raw) {
            proj.dataset = proj.dataset.checked()?;
            self.split_col = proj.split_col;
            self.active_filter = proj.active_filter;
            self.transform_history = proj.transform_history.clone();
            self.recipe_steps = proj.recipe_steps;
            let old = std::mem::replace(&mut self.dataset, proj.dataset);
            self.sync_views_after_schema_change();
            self.push_undo_replaced(old, prev_views);
            return to_json(&OpenedProjectDto {
                meta: self.meta_dto(),
                outputs: proj.outputs,
                transform_history: proj.transform_history,
            });
        }
        let ds = serde_json::from_str::<Dataset>(raw)
            .map_err(|e| format!("Invalid .sigmastudio file: {e}"))?
            .checked()?;
        self.clear_views();
        let old = std::mem::replace(&mut self.dataset, ds);
        self.push_undo_replaced(old, prev_views);
        to_json(&OpenedProjectDto {
            meta: self.meta_dto(),
            outputs: Vec::new(),
            transform_history: Vec::new(),
        })
    }

    pub fn inner_save_sigma_project_str(&self, outputs_json: &str) -> Result<String, String> {
        let outputs: Vec<serde_json::Value> = serde_json::from_str(outputs_json)
            .map_err(|e| format!("Invalid outputs payload: {e}"))?;
        let proj = SigmaProject {
            format: "sigmastudio-project-v1".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dataset: self.dataset.clone(),
            split_col: self.split_col.clone(),
            active_filter: self.active_filter.clone(),
            transform_history: self.transform_history.clone(),
            recipe_steps: self.recipe_steps.clone(),
            outputs,
        };
        serde_json::to_string_pretty(&proj)
            .map_err(|e| format!("Failed to serialize project: {e}"))
    }

    pub fn inner_export_data_bytes(&self, ext: &str) -> Result<Vec<u8>, String> {
        match ext.to_ascii_lowercase().as_str() {
            "csv" => write_csv_string(&self.dataset).map(String::into_bytes),
            "sav" => write_sav_bytes(&self.dataset),
            "sigmastudio" | "json" => serde_json::to_string_pretty(&self.dataset)
                .map(String::into_bytes)
                .map_err(|e| format!("Serialize error: {e}")),
            "xlsx" | "xls" => Err(
                "Excel (.xlsx) export is available in the native Desktop app (~6 MB). Use CSV or .sav in the browser demo."
                    .into(),
            ),
            _ => Err("Supported browser export formats: .sav, .csv, .sigmastudio".into()),
        }
    }

    pub fn inner_export_report_bytes(&self, items_json: &str, ext: &str) -> Result<Vec<u8>, String> {
        let items: Vec<ReportItem> = serde_json::from_str(items_json)
            .map_err(|e| format!("Invalid report payload: {e}"))?;
        if items.is_empty() {
            return Err("No analysis results to export.".into());
        }
        match ext.to_ascii_lowercase().as_str() {
            "docx" => export_report_docx_bytes(&items),
            "html" | "htm" => Ok(export_report_html_string(&items).into_bytes()),
            _ => Err("Supported report formats: .docx, .html".into()),
        }
    }

    pub fn inner_validate_chart_png(&self, raw_b64: &str) -> Result<Vec<u8>, String> {
        let (bytes, _w, _h) = validate_chart_png_base64(raw_b64)?;
        Ok(bytes)
    }

    pub fn inner_validate_chart_svg(&self, svg_xml: &str) -> Result<String, String> {
        validate_chart_svg(svg_xml).map(str::to_string)
    }

    pub fn inner_get_unique_groups(&self, col: &str) -> Result<String, String> {
        let pairs = match self.active_dataset() {
            Ok(ds) => ds.unique_groups(col)?,
            Err(_) => self.dataset.unique_groups(col)?,
        };
        to_json(&pairs)
    }

    pub fn inner_run_transform(&mut self, request_json: &str) -> Result<String, String> {
        let request: TransformRequest = serde_json::from_str(request_json)
            .map_err(|e| format!("Invalid transform request: {e}"))?;
        let mut ds = self.dataset.clone();
        let msg = apply_transform_request(&mut ds, &request)?;
        let prev_views = self.capture_views();
        self.sync_views_after_schema_change_for(&ds);
        let old = std::mem::replace(&mut self.dataset, ds);
        self.transform_history.push(msg.clone());
        self.recipe_steps.push(RecipeStep::Transform {
            label: msg.clone(),
            request,
        });
        self.push_undo_with_views(old, prev_views);
        to_json(&TransformResponse {
            message: msg,
            meta: self.meta_dto(),
        })
    }

    pub fn inner_run_analysis(&mut self, request_json: &str) -> Result<String, String> {
        let request: AnalysisRequest = serde_json::from_str(request_json)
            .map_err(|e| format!("Invalid analysis request: {e}"))?;
        let is_calculator = matches!(
            request,
            AnalysisRequest::SummarizedTest { .. }
                | AnalysisRequest::Probability { .. }
                | AnalysisRequest::PowerAnalysis { .. }
        );
        if is_calculator {
            let (res, _) =
                execute_analysis_with_views(&Dataset::new_blank(1, 1), &request, None, None)?;
            return to_json(&res);
        }

        let (mut result, filter_idxs) = execute_analysis_with_views(
            &self.dataset,
            &request,
            self.split_col.as_deref(),
            self.active_filter.as_ref(),
        )?;

        if let Some(cols) = result.save_columns.clone() {
            if !cols.is_empty() {
                let mut ds = self.dataset.clone();
                if apply_saved_columns(&mut ds, &cols, filter_idxs.as_deref()) {
                    let old = std::mem::replace(&mut self.dataset, ds);
                    self.push_undo(old);
                } else {
                    result.save_columns = None;
                }
            }
        }

        to_json(&result)
    }

    pub fn inner_register_external_bytes(
        &mut self,
        token: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        if token.trim().is_empty() {
            return Err("External file token cannot be empty.".into());
        }
        let ds = load_dataset_from_bytes(file_name, bytes)?;
        let info = ExternalFileInfo {
            path: token.to_string(),
            file_name: file_basename(file_name).to_string(),
            n_rows: ds.n_rows,
            variables: ds.variables.iter().map(|v| v.name.clone()).collect(),
        };
        if !self.external_files.contains_key(token) {
            if self.external_files.len() >= MAX_EXTERNAL_FILES {
                if let Some(oldest) = self.external_order.first().cloned() {
                    self.external_order.remove(0);
                    self.external_files.remove(&oldest);
                }
            }
            self.external_order.push(token.to_string());
        }
        self.external_files.insert(token.to_string(), ds);
        to_json(&info)
    }

    pub fn inner_merge_external_token(
        &mut self,
        token: &str,
        mode: &str,
        left_key: Option<String>,
        right_key: Option<String>,
    ) -> Result<String, String> {
        let other = self
            .external_files
            .get(token)
            .ok_or_else(|| "Uploaded external file session expired; please re-select the file.".to_string())?
            .clone();
        let mut ds = self.dataset.clone();
        let msg = match mode {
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
        let prev_views = self.capture_views();
        self.sync_views_after_schema_change_for(&ds);
        let old = std::mem::replace(&mut self.dataset, ds);
        self.transform_history.push(msg.clone());
        self.push_undo_with_views(old, prev_views);
        to_json(&TransformResponse {
            message: msg,
            meta: self.meta_dto(),
        })
    }

    pub fn inner_get_session_recipe_steps(&self) -> Result<String, String> {
        to_json(&self.recipe_steps)
    }

    pub fn inner_clear_session_recipe_steps(&mut self) {
        self.recipe_steps.clear();
    }

    pub fn inner_serialize_recipe(&self, recipe_json: &str) -> Result<String, String> {
        let recipe: SigmaRecipe = serde_json::from_str(recipe_json)
            .map_err(|e| format!("Invalid recipe payload: {e}"))?;
        serialize_recipe_json(&recipe)
    }

    pub fn inner_load_recipe_str(&self, file_name: &str, raw: &str) -> Result<String, String> {
        let ext = file_extension_lower(file_name);
        if ext == "sigma" || ext == "sigmastudio" {
            if raw.len() > MAX_UPLOAD_BYTES {
                return Err(format!(
                    "Project file exceeds the maximum {MAX_UPLOAD_BYTES}-byte recipe extraction limit."
                ));
            }
            let proj: SigmaProject = serde_json::from_str(raw)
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
            let recipe = SigmaRecipe {
                format: RECIPE_FORMAT.to_string(),
                version: proj.version,
                name: file_stem(file_name).to_string(),
                description: format!("Extracted from {}", file_basename(file_name)),
                created_at: String::new(),
                steps,
            };
            validate_recipe(&recipe)?;
            return to_json(&recipe);
        }
        let recipe = parse_recipe_json(raw)?;
        to_json(&recipe)
    }

    pub fn inner_inspect_recipe_compatibility(
        &self,
        recipe_json: &str,
        external_token: Option<String>,
    ) -> Result<String, String> {
        let recipe: SigmaRecipe = serde_json::from_str(recipe_json)
            .map_err(|e| format!("Invalid recipe JSON: {e}"))?;
        let compat = if let Some(tok) = external_token.filter(|s| !s.trim().is_empty()) {
            let ext_ds = self.external_files.get(&tok).ok_or_else(|| {
                "Uploaded target dataset expired; please re-select the file.".to_string()
            })?;
            inspect_recipe_against_dataset(&recipe, ext_ds)?
        } else {
            inspect_recipe_against_dataset(&recipe, &self.dataset)?
        };
        to_json(&compat)
    }

    pub fn inner_apply_recipe(
        &mut self,
        recipe_json: &str,
        column_map_json: &str,
        external_token: Option<String>,
        stop_on_transform_error: bool,
    ) -> Result<String, String> {
        let recipe: SigmaRecipe = serde_json::from_str(recipe_json)
            .map_err(|e| format!("Invalid recipe JSON: {e}"))?;
        let column_map: HashMap<String, String> = serde_json::from_str(column_map_json)
            .map_err(|e| format!("Invalid column map JSON: {e}"))?;
        let ext_tok = external_token.filter(|s| !s.trim().is_empty());
        let is_external = ext_tok.is_some();

        let mut work_ds = if let Some(ref tok) = ext_tok {
            self.external_files
                .get(tok)
                .ok_or_else(|| {
                    "Uploaded target dataset expired; please re-select the file.".to_string()
                })?
                .clone()
        } else {
            self.dataset.clone()
        };
        let mut work_split = if is_external {
            None
        } else {
            self.split_col.clone()
        };
        let mut work_filter = if is_external {
            None
        } else {
            self.active_filter.clone()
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
            return to_json(&ApplyRecipeDto {
                meta: self.meta_dto(),
                report,
            });
        }

        let prev_views = self.capture_views();
        self.split_col = work_split;
        self.active_filter = work_filter;
        self.sync_views_after_schema_change_for(&work_ds);

        if is_external {
            self.transform_history.clear();
            for rep in &report.step_reports {
                if rep.ok && rep.kind == "transform" {
                    self.transform_history.push(rep.message.clone());
                }
            }
            self.recipe_steps.clear();
            for step in &recipe.steps {
                if !matches!(step, RecipeStep::Analysis { .. }) {
                    self.recipe_steps.push(step.clone());
                }
            }
        } else {
            for rep in &report.step_reports {
                if rep.ok && rep.kind == "transform" {
                    self.transform_history.push(rep.message.clone());
                }
            }
            for step in &recipe.steps {
                if !matches!(step, RecipeStep::Analysis { .. }) {
                    self.recipe_steps.push(step.clone());
                }
            }
        }

        let old_ds = std::mem::replace(&mut self.dataset, work_ds);
        if is_external {
            self.push_undo_replaced(old_ds, prev_views);
        } else {
            self.push_undo_with_views(old_ds, prev_views);
        }

        to_json(&ApplyRecipeDto {
            meta: self.meta_dto(),
            report,
        })
    }

    pub fn inner_run_syntax_script(
        &mut self,
        script: &str,
        stop_on_transform_error: bool,
    ) -> Result<String, String> {
        let steps = parse_syntax_script(script)?;
        let recipe = SigmaRecipe {
            format: RECIPE_FORMAT.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            name: "Syntax Script".to_string(),
            description: String::new(),
            created_at: String::new(),
            steps: steps.clone(),
        };

        let mut work_ds = self.dataset.clone();
        let mut work_split = self.split_col.clone();
        let mut work_filter = self.active_filter.clone();

        let report = execute_recipe(
            &mut work_ds,
            &mut work_split,
            &mut work_filter,
            &recipe,
            &HashMap::new(),
            stop_on_transform_error,
        )?;

        if report.aborted {
            return to_json(&ApplyRecipeDto {
                meta: self.meta_dto(),
                report,
            });
        }

        let prev_views = self.capture_views();
        self.split_col = work_split;
        self.active_filter = work_filter;
        self.sync_views_after_schema_change_for(&work_ds);

        for rep in &report.step_reports {
            if rep.ok && rep.kind == "transform" {
                self.transform_history.push(rep.message.clone());
            }
        }
        for step in &steps {
            if !matches!(step, RecipeStep::Analysis { .. }) {
                self.recipe_steps.push(step.clone());
            }
        }

        let old_ds = std::mem::replace(&mut self.dataset, work_ds);
        self.push_undo_with_views(old_ds, prev_views);

        to_json(&ApplyRecipeDto {
            meta: self.meta_dto(),
            report,
        })
    }
}

#[wasm_bindgen]
impl WasmWorkspace {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        let initial = load_golden_grid_json(EMBEDDED_SAMPLE_JSON)
            .unwrap_or_else(|_| Dataset::new_empty());
        Self {
            dataset: initial,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            split_col: None,
            active_filter: None,
            transform_history: Vec::new(),
            recipe_steps: Vec::new(),
            external_files: HashMap::new(),
            external_order: Vec::new(),
        }
    }

    pub fn get_dataset_meta(&self) -> Result<String, JsValue> {
        self.inner_get_dataset_meta().map_err(to_js_err)
    }

    pub fn get_grid_slice(
        &self,
        row_start: usize,
        row_count: usize,
        show_labels: bool,
    ) -> Result<String, JsValue> {
        self.inner_get_grid_slice(row_start, row_count, show_labels)
            .map_err(to_js_err)
    }

    pub fn get_column_peek(&self, col: &str) -> Result<String, JsValue> {
        self.inner_get_column_peek(col).map_err(to_js_err)
    }

    pub fn set_split_file(&mut self, col: Option<String>) -> Result<String, JsValue> {
        self.inner_set_split_file(col).map_err(to_js_err)
    }

    pub fn set_select_cases(
        &mut self,
        col_name: Option<String>,
        operator: Option<String>,
        value: Option<String>,
    ) -> Result<String, JsValue> {
        self.inner_set_select_cases(col_name, operator, value)
            .map_err(to_js_err)
    }

    pub fn set_cell(&mut self, row: usize, col: usize, value: &str) -> Result<String, JsValue> {
        self.inner_set_cell(row, col, value).map_err(to_js_err)
    }

    pub fn paste_tsv(
        &mut self,
        start_row: usize,
        start_col: usize,
        tsv: &str,
    ) -> Result<String, JsValue> {
        self.inner_paste_tsv(start_row, start_col, tsv)
            .map_err(to_js_err)
    }

    pub fn clear_range(
        &mut self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
    ) -> Result<String, JsValue> {
        self.inner_clear_range(r1, c1, r2, c2).map_err(to_js_err)
    }

    pub fn clear_selection(
        &mut self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        scope: &str,
    ) -> Result<String, JsValue> {
        self.inner_clear_selection(r1, c1, r2, c2, scope).map_err(to_js_err)
    }

    pub fn copy_range_tsv(
        &self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        show_labels: bool,
    ) -> Result<String, JsValue> {
        self.inner_copy_range_tsv(r1, c1, r2, c2, show_labels)
            .map_err(to_js_err)
    }

    pub fn find_edge_cell(
        &self,
        row: usize,
        col: usize,
        dr: isize,
        dc: isize,
    ) -> Result<String, JsValue> {
        self.inner_find_edge_cell(row, col, dr, dc)
            .map_err(to_js_err)
    }

    pub fn add_rows(&mut self, count: usize) -> Result<String, JsValue> {
        self.inner_add_rows(count).map_err(to_js_err)
    }

    pub fn add_column(&mut self, name: &str, is_text: bool) -> Result<String, JsValue> {
        self.inner_add_column(name, is_text).map_err(to_js_err)
    }

    pub fn insert_row(&mut self, row: usize) -> Result<String, JsValue> {
        self.inner_insert_row(row).map_err(to_js_err)
    }

    pub fn insert_column(
        &mut self,
        col: usize,
        name: Option<String>,
        is_text: bool,
    ) -> Result<String, JsValue> {
        self.inner_insert_column(col, name, is_text).map_err(to_js_err)
    }

    pub fn delete_column(&mut self, col: usize) -> Result<String, JsValue> {
        self.inner_delete_column(col).map_err(to_js_err)
    }

    pub fn update_variable(&mut self, col: usize, meta_json: &str) -> Result<String, JsValue> {
        self.inner_update_variable(col, meta_json).map_err(to_js_err)
    }

    pub fn undo_action(&mut self) -> Result<String, JsValue> {
        self.inner_undo_action().map_err(to_js_err)
    }

    pub fn redo_action(&mut self) -> Result<String, JsValue> {
        self.inner_redo_action().map_err(to_js_err)
    }

    pub fn new_blank_dataset(&mut self) -> Result<String, JsValue> {
        self.inner_new_blank_dataset().map_err(to_js_err)
    }

    pub fn load_sample_dataset(&mut self, preset: &str) -> Result<String, JsValue> {
        self.inner_load_sample_dataset(preset).map_err(to_js_err)
    }

    pub fn open_data_bytes(&mut self, file_name: &str, bytes: &[u8]) -> Result<String, JsValue> {
        self.inner_open_data_bytes(file_name, bytes)
            .map_err(to_js_err)
    }

    pub fn open_sigma_project_str(&mut self, raw: &str) -> Result<String, JsValue> {
        self.inner_open_sigma_project_str(raw).map_err(to_js_err)
    }

    pub fn save_sigma_project_str(&self, outputs_json: &str) -> Result<String, JsValue> {
        self.inner_save_sigma_project_str(outputs_json)
            .map_err(to_js_err)
    }

    pub fn export_data_bytes(&self, ext: &str) -> Result<Vec<u8>, JsValue> {
        self.inner_export_data_bytes(ext).map_err(to_js_err)
    }

    pub fn export_report_bytes(&self, items_json: &str, ext: &str) -> Result<Vec<u8>, JsValue> {
        self.inner_export_report_bytes(items_json, ext)
            .map_err(to_js_err)
    }

    pub fn validate_chart_png(&self, raw_b64: &str) -> Result<Vec<u8>, JsValue> {
        self.inner_validate_chart_png(raw_b64).map_err(to_js_err)
    }

    pub fn validate_chart_svg(&self, svg_xml: &str) -> Result<String, JsValue> {
        self.inner_validate_chart_svg(svg_xml).map_err(to_js_err)
    }

    pub fn get_unique_groups(&self, col: &str) -> Result<String, JsValue> {
        self.inner_get_unique_groups(col).map_err(to_js_err)
    }

    pub fn run_transform(&mut self, request_json: &str) -> Result<String, JsValue> {
        self.inner_run_transform(request_json).map_err(to_js_err)
    }

    pub fn run_analysis(&mut self, request_json: &str) -> Result<String, JsValue> {
        self.inner_run_analysis(request_json).map_err(to_js_err)
    }

    pub fn register_external_bytes(
        &mut self,
        token: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String, JsValue> {
        self.inner_register_external_bytes(token, file_name, bytes)
            .map_err(to_js_err)
    }

    pub fn merge_external_token(
        &mut self,
        token: &str,
        mode: &str,
        left_key: Option<String>,
        right_key: Option<String>,
    ) -> Result<String, JsValue> {
        self.inner_merge_external_token(token, mode, left_key, right_key)
            .map_err(to_js_err)
    }

    pub fn get_session_recipe_steps(&self) -> Result<String, JsValue> {
        self.inner_get_session_recipe_steps().map_err(to_js_err)
    }

    pub fn clear_session_recipe_steps(&mut self) -> Result<(), JsValue> {
        self.inner_clear_session_recipe_steps();
        Ok(())
    }

    pub fn serialize_recipe(&self, recipe_json: &str) -> Result<String, JsValue> {
        self.inner_serialize_recipe(recipe_json).map_err(to_js_err)
    }

    pub fn load_recipe_str(&self, file_name: &str, raw: &str) -> Result<String, JsValue> {
        self.inner_load_recipe_str(file_name, raw).map_err(to_js_err)
    }

    pub fn inspect_recipe_compatibility(
        &self,
        recipe_json: &str,
        external_token: Option<String>,
    ) -> Result<String, JsValue> {
        self.inner_inspect_recipe_compatibility(recipe_json, external_token)
            .map_err(to_js_err)
    }

    pub fn apply_recipe(
        &mut self,
        recipe_json: &str,
        column_map_json: &str,
        external_token: Option<String>,
        stop_on_transform_error: bool,
    ) -> Result<String, JsValue> {
        self.inner_apply_recipe(
            recipe_json,
            column_map_json,
            external_token,
            stop_on_transform_error,
        )
        .map_err(to_js_err)
    }

    pub fn run_syntax_script(
        &mut self,
        script: &str,
        stop_on_transform_error: bool,
    ) -> Result<String, JsValue> {
        self.inner_run_syntax_script(script, stop_on_transform_error)
            .map_err(to_js_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sigma_core::stats::AnalysisResult;

    #[test]
    fn sample_loads_and_runs_anova_with_guard() {
        let mut ws = WasmWorkspace::new();
        let meta_raw = ws.inner_get_dataset_meta().unwrap();
        let meta: serde_json::Value = serde_json::from_str(&meta_raw).unwrap();
        assert_eq!(meta["total_rows"].as_u64(), Some(80));

        let req = serde_json::json!({
            "kind": "OneWayAnova",
            "val_col": "Claim_Amount",
            "grp_col": "Region",
            "alpha": 0.05
        });
        let res_raw = ws.inner_run_analysis(&req.to_string()).unwrap();
        let res: AnalysisResult = serde_json::from_str(&res_raw).unwrap();
        assert!(res.title.contains("ANOVA"));
        // Assumption Guard is populated whenever normality or variance homogeneity flags
        assert!(!res.decision.is_empty());
    }

    #[test]
    fn csv_and_sav_bytes_roundtrip() {
        let mut ws = WasmWorkspace::new();
        let sav_bytes = ws.inner_export_data_bytes("sav").unwrap();
        assert!(sav_bytes.starts_with(b"$FL2"));

        let csv_bytes = ws.inner_export_data_bytes("csv").unwrap();
        let meta_sav = ws.inner_open_data_bytes("roundtrip.sav", &sav_bytes).unwrap();
        let v_sav: serde_json::Value = serde_json::from_str(&meta_sav).unwrap();
        assert_eq!(v_sav["total_rows"].as_u64(), Some(80));

        let meta_csv = ws.inner_open_data_bytes("roundtrip.csv", &csv_bytes).unwrap();
        let v_csv: serde_json::Value = serde_json::from_str(&meta_csv).unwrap();
        assert_eq!(v_csv["total_rows"].as_u64(), Some(80));
    }

    #[test]
    fn docx_and_html_report_bytes_generate() {
        let mut ws = WasmWorkspace::new();
        let req = serde_json::json!({
            "kind": "Descriptives",
            "columns": ["Age", "Claim_Amount"]
        });
        let res_raw = ws.inner_run_analysis(&req.to_string()).unwrap();
        let res: AnalysisResult = serde_json::from_str(&res_raw).unwrap();
        let items_json = serde_json::to_string(&vec![serde_json::json!(res)]).unwrap();

        let docx = ws.inner_export_report_bytes(&items_json, "docx").unwrap();
        assert!(docx.starts_with(b"PK\x03\x04"));

        let html = ws.inner_export_report_bytes(&items_json, "html").unwrap();
        let html_str = String::from_utf8(html).unwrap();
        assert!(html_str.contains("SigmaStudio"));
    }

    #[test]
    fn recipe_serialize_inspect_apply_and_atomic_rollback() {
        let mut ws = WasmWorkspace::new();
        let tx = serde_json::json!({
            "kind": "Standardize",
            "columns": ["Age"]
        });
        ws.inner_run_transform(&tx.to_string()).unwrap();
        let steps_raw = ws.inner_get_session_recipe_steps().unwrap();
        let mut steps: Vec<RecipeStep> = serde_json::from_str(&steps_raw).unwrap();
        steps.push(RecipeStep::Analysis {
            label: "Descriptives".into(),
            request: AnalysisRequest::Descriptives {
                columns: vec!["Z_Age".into()],
                metrics: None,
                grp_col: None,
            },
            chart_styles: vec![],
        });
        let recipe = SigmaRecipe {
            format: RECIPE_FORMAT.into(),
            version: "0.3.0".into(),
            name: "Standardize And Describe".into(),
            description: "WASM test recipe".into(),
            created_at: String::new(),
            steps,
        };
        let serialized = ws
            .inner_serialize_recipe(&serde_json::to_string(&recipe).unwrap())
            .unwrap();
        let loaded = ws.inner_load_recipe_str("test.sigmarecipe", &serialized).unwrap();

        // Apply on fresh clinical CSV via external token
        ws.inner_load_sample_dataset("qc").unwrap();
        let clinical_csv = "patient_age,score\n31,10\n42,15\n53,20\n64,25\n".as_bytes();
        let ext_info_raw = ws
            .inner_register_external_bytes("mem://1/clinical.csv", "clinical.csv", clinical_csv)
            .unwrap();
        let ext_info: serde_json::Value = serde_json::from_str(&ext_info_raw).unwrap();
        assert_eq!(ext_info["n_rows"].as_u64(), Some(4));

        let compat_raw = ws
            .inner_inspect_recipe_compatibility(&loaded, Some("mem://1/clinical.csv".into()))
            .unwrap();
        let compat: serde_json::Value = serde_json::from_str(&compat_raw).unwrap();
        assert_eq!(compat["missing_columns"].as_array().map(|a| a.len()), Some(1));

        let map_json = serde_json::json!({ "Age": "patient_age" }).to_string();
        let applied_raw = ws
            .inner_apply_recipe(&loaded, &map_json, Some("mem://1/clinical.csv".into()), true)
            .unwrap();
        let applied: serde_json::Value = serde_json::from_str(&applied_raw).unwrap();
        assert_eq!(applied["report"]["aborted"].as_bool(), Some(false));
        assert_eq!(applied["report"]["failed_steps"].as_u64(), Some(0));
        assert_eq!(applied["report"]["succeeded_steps"].as_u64(), Some(2));
        assert_eq!(applied["meta"]["total_rows"].as_u64(), Some(4));

        // Atomic rollback test: missing column with stop_on_transform_error=true leaves dataset untouched
        let err_map = serde_json::json!({ "Age": "nonexistent_col" }).to_string();
        let aborted_raw = ws
            .inner_apply_recipe(&loaded, &err_map, None, true)
            .unwrap();
        let aborted: serde_json::Value = serde_json::from_str(&aborted_raw).unwrap();
        assert_eq!(aborted["report"]["aborted"].as_bool(), Some(true));
        let cur_meta: serde_json::Value =
            serde_json::from_str(&ws.inner_get_dataset_meta().unwrap()).unwrap();
        assert_eq!(cur_meta["total_rows"].as_u64(), Some(4));
    }

    #[test]
    fn xlsx_upload_and_export_return_helpful_message() {
        let mut ws = WasmWorkspace::new();
        let open_err = ws.inner_open_data_bytes("book.xlsx", b"PK\x03\x04").unwrap_err();
        assert!(open_err.contains("Desktop"));
        let export_err = ws.inner_export_data_bytes("xlsx").unwrap_err();
        assert!(export_err.contains("Desktop"));
    }

    #[test]
    fn syntax_script_executes_and_rolls_back_on_error() {
        let mut ws = WasmWorkspace::new();
        let script = "\
            # Sample WASM syntax workflow\n\
            COMPUTE Loss_Ratio = Claim_Amount / Premium\n\
            ANOVA Loss_Ratio BY Region\n\
            WEIBULL Age\n\
        ";
        let res_raw = ws.inner_run_syntax_script(script, true).unwrap();
        let res: serde_json::Value = serde_json::from_str(&res_raw).unwrap();
        assert_eq!(res["report"]["aborted"].as_bool(), Some(false));
        assert_eq!(res["report"]["succeeded_steps"].as_u64(), Some(3));
        assert_eq!(res["meta"]["total_cols"].as_u64(), Some(13));

        // Rollback check on nonexistent column
        let bad = "COMPUTE X = Missing_Col + 1\nDESCRIPTIVES X";
        let ab_raw = ws.inner_run_syntax_script(bad, true).unwrap();
        let ab: serde_json::Value = serde_json::from_str(&ab_raw).unwrap();
        assert_eq!(ab["report"]["aborted"].as_bool(), Some(true));
        let cur_meta: serde_json::Value =
            serde_json::from_str(&ws.inner_get_dataset_meta().unwrap()).unwrap();
        assert_eq!(cur_meta["total_cols"].as_u64(), Some(13));
    }
}

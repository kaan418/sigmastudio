use crate::dataset::Dataset;
use crate::pipeline::{
    apply_saved_columns, apply_transform_request, execute_analysis_with_views, ActiveFilter,
    AnalysisRequest, TransformRequest,
};
use crate::stats::AnalysisResult;
use crate::transform::filter_indices;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const RECIPE_FORMAT: &str = "sigmastudio-recipe-v1";
pub const MAX_RECIPE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_RECIPE_STEPS: usize = 500;

/// Single step in a reproducible SigmaStudio analysis recipe.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "step_type")]
pub enum RecipeStep {
    Transform {
        label: String,
        request: TransformRequest,
    },
    SetFilter {
        col_name: String,
        operator: String,
        value: String,
    },
    ClearFilter,
    SetSplit {
        col_name: Option<String>,
    },
    Analysis {
        label: String,
        request: AnalysisRequest,
        #[serde(default)]
        chart_styles: Vec<Option<serde_json::Value>>,
    },
}

/// Portable, dataset-agnostic SigmaStudio recipe (`.sigmarecipe`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SigmaRecipe {
    pub format: String,
    pub version: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub steps: Vec<RecipeStep>,
}

/// Column compatibility summary and suggested mappings for applying a recipe to a dataset.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipeCompatibility {
    pub required_columns: Vec<String>,
    pub matched_columns: Vec<String>,
    pub missing_columns: Vec<String>,
    pub suggested_map: HashMap<String, String>,
    pub available_columns: Vec<String>,
    pub transform_count: usize,
    pub view_step_count: usize,
    pub analysis_count: usize,
}

/// Per-step execution status emitted while running a recipe.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipeStepReport {
    pub step_index: usize,
    pub kind: String,
    pub label: String,
    pub ok: bool,
    pub message: String,
}

/// Output produced by an analysis step during recipe execution.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipeOutputEntry {
    pub step_index: usize,
    pub label: String,
    pub request: AnalysisRequest,
    pub result: AnalysisResult,
    #[serde(default)]
    pub chart_styles: Vec<Option<serde_json::Value>>,
}

/// Aggregate result returned by `execute_recipe`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipeRunResult {
    pub recipe_name: String,
    pub total_steps: usize,
    pub succeeded_steps: usize,
    pub failed_steps: usize,
    pub aborted: bool,
    pub step_reports: Vec<RecipeStepReport>,
    pub outputs: Vec<RecipeOutputEntry>,
}

/// Validate recipe schema header and step-count limits.
pub fn validate_recipe(recipe: &SigmaRecipe) -> Result<(), String> {
    if recipe.format != RECIPE_FORMAT {
        return Err(format!(
            "Unsupported recipe format '{}'. Expected '{RECIPE_FORMAT}'.",
            recipe.format
        ));
    }
    if recipe.steps.len() > MAX_RECIPE_STEPS {
        return Err(format!(
            "Recipe has {} steps, which exceeds the maximum of {MAX_RECIPE_STEPS} steps.",
            recipe.steps.len()
        ));
    }
    Ok(())
}

fn normalize_col_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn push_required_if_needed(
    col: &str,
    derived_cols: &HashSet<String>,
    required_columns: &mut Vec<String>,
) {
    let trimmed = col.trim();
    if trimmed.is_empty() {
        return;
    }
    if !derived_cols.contains(trimmed) && !required_columns.iter().any(|r| r == trimmed) {
        required_columns.push(trimmed.to_string());
    }
}

/// Inspect which columns a recipe expects against `ds`, accounting for columns created
/// by earlier transform or analysis steps (`Compute`, `Standardize`, `SplitColumn`, etc.).
pub fn inspect_recipe_against_dataset(
    recipe: &SigmaRecipe,
    ds: &Dataset,
) -> Result<RecipeCompatibility, String> {
    validate_recipe(recipe)?;

    let available_columns: Vec<String> = ds.variables.iter().map(|v| v.name.clone()).collect();
    let known_cols: HashSet<String> = available_columns.iter().cloned().collect();
    let mut derived_cols: HashSet<String> = HashSet::new();
    let mut required_columns: Vec<String> = Vec::new();
    let mut transform_count = 0usize;
    let mut view_step_count = 0usize;
    let mut analysis_count = 0usize;

    for step in &recipe.steps {
        match step {
            RecipeStep::Transform { request, .. } => {
                transform_count += 1;
                for col in request.referenced_input_columns() {
                    push_required_if_needed(&col, &derived_cols, &mut required_columns);
                }
                if matches!(
                    request,
                    TransformRequest::Unstack { .. } | TransformRequest::Aggregate { .. }
                ) {
                    derived_cols.clear();
                }
                for prod in request.produced_columns() {
                    derived_cols.insert(prod);
                }
            }
            RecipeStep::SetFilter { col_name, .. } => {
                view_step_count += 1;
                push_required_if_needed(col_name, &derived_cols, &mut required_columns);
            }
            RecipeStep::ClearFilter => {
                view_step_count += 1;
            }
            RecipeStep::SetSplit { col_name } => {
                view_step_count += 1;
                if let Some(col) = col_name.as_deref() {
                    push_required_if_needed(col, &derived_cols, &mut required_columns);
                }
            }
            RecipeStep::Analysis { request, .. } => {
                analysis_count += 1;
                for col in request.referenced_input_columns() {
                    push_required_if_needed(&col, &derived_cols, &mut required_columns);
                }
                for prod in request.produced_columns() {
                    derived_cols.insert(prod);
                }
            }
        }
    }

    let mut matched_columns = Vec::new();
    let mut missing_columns = Vec::new();
    for req in &required_columns {
        if known_cols.contains(req) {
            matched_columns.push(req.clone());
        } else {
            missing_columns.push(req.clone());
        }
    }

    let mut suggested_map = HashMap::new();
    for miss in &missing_columns {
        if let Some(exact_ci) = available_columns
            .iter()
            .find(|avail| avail.eq_ignore_ascii_case(miss))
        {
            suggested_map.insert(miss.clone(), exact_ci.clone());
            continue;
        }
        let norm_miss = normalize_col_key(miss);
        if !norm_miss.is_empty() {
            if let Some(norm_hit) = available_columns
                .iter()
                .find(|avail| normalize_col_key(avail) == norm_miss)
            {
                suggested_map.insert(miss.clone(), norm_hit.clone());
            }
        }
    }

    Ok(RecipeCompatibility {
        required_columns,
        matched_columns,
        missing_columns,
        suggested_map,
        available_columns,
        transform_count,
        view_step_count,
        analysis_count,
    })
}

/// Clone `recipe` and rewrite all referenced column names according to `column_map`.
pub fn remap_recipe_columns(
    recipe: &SigmaRecipe,
    column_map: &HashMap<String, String>,
) -> Result<SigmaRecipe, String> {
    validate_recipe(recipe)?;
    let mut clean_map = HashMap::with_capacity(column_map.len());
    for (src, dst) in column_map {
        let s = src.trim();
        let d = dst.trim();
        if s.is_empty() {
            continue;
        }
        if d.is_empty() {
            return Err(format!(
                "Invalid column mapping: '{s}' cannot be mapped to an empty column name."
            ));
        }
        clean_map.insert(s.to_string(), d.to_string());
    }

    let mut remapped = recipe.clone();
    if clean_map.is_empty() {
        return Ok(remapped);
    }

    for step in &mut remapped.steps {
        match step {
            RecipeStep::Transform { request, .. } => {
                let old_produced = request.produced_columns();
                request.remap_columns(&clean_map);
                let new_produced = request.produced_columns();
                for (old_col, new_col) in old_produced.into_iter().zip(new_produced) {
                    if old_col != new_col && !clean_map.contains_key(&old_col) {
                        clean_map.insert(old_col, new_col);
                    }
                }
            }
            RecipeStep::SetFilter { col_name, .. } => {
                if let Some(target) = clean_map.get(col_name.as_str()) {
                    *col_name = target.clone();
                }
            }
            RecipeStep::ClearFilter => {}
            RecipeStep::SetSplit { col_name } => {
                if let Some(c) = col_name.as_mut() {
                    if let Some(target) = clean_map.get(c.as_str()) {
                        *c = target.clone();
                    }
                }
            }
            RecipeStep::Analysis { request, .. } => {
                let old_produced = request.produced_columns();
                request.remap_columns(&clean_map);
                let new_produced = request.produced_columns();
                for (old_col, new_col) in old_produced.into_iter().zip(new_produced) {
                    if old_col != new_col && !clean_map.contains_key(&old_col) {
                        clean_map.insert(old_col, new_col);
                    }
                }
            }
        }
    }

    Ok(remapped)
}

fn sync_views(
    ds: &Dataset,
    split_col: &mut Option<String>,
    active_filter: &mut Option<ActiveFilter>,
) {
    if let Some(ref c) = *split_col {
        if ds.col_index(c).is_none() {
            *split_col = None;
        }
    }
    if let Some(ref f) = *active_filter {
        if ds.col_index(&f.col_name).is_none() {
            *active_filter = None;
        }
    }
}

/// Execute all steps of `recipe` against `ds` in order, tracking per-step status and outputs.
pub fn execute_recipe(
    ds: &mut Dataset,
    split_col: &mut Option<String>,
    active_filter: &mut Option<ActiveFilter>,
    recipe: &SigmaRecipe,
    column_map: &HashMap<String, String>,
    stop_on_transform_error: bool,
) -> Result<RecipeRunResult, String> {
    let remapped = remap_recipe_columns(recipe, column_map)?;
    if remapped.steps.is_empty() {
        return Err("Recipe contains no steps to run.".to_string());
    }

    let total_steps = remapped.steps.len();
    let mut succeeded_steps = 0usize;
    let mut failed_steps = 0usize;
    let mut aborted = false;
    let mut step_reports = Vec::with_capacity(total_steps);
    let mut outputs = Vec::new();

    for (idx, step) in remapped.steps.iter().enumerate() {
        match step {
            RecipeStep::Transform { label, request } => {
                match apply_transform_request(ds, request) {
                    Ok(msg) => {
                        sync_views(ds, split_col, active_filter);
                        succeeded_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "transform".to_string(),
                            label: label.clone(),
                            ok: true,
                            message: msg,
                        });
                    }
                    Err(err) => {
                        failed_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "transform".to_string(),
                            label: label.clone(),
                            ok: false,
                            message: err,
                        });
                        if stop_on_transform_error {
                            aborted = true;
                            break;
                        }
                    }
                }
            }
            RecipeStep::SetFilter {
                col_name,
                operator,
                value,
            } => {
                let lbl = ActiveFilter::new(col_name.clone(), operator.clone(), value.clone())
                    .label;
                let res = filter_indices(ds, col_name, operator, value).and_then(|idxs| {
                    if idxs.is_empty() {
                        Err(format!("Filter ({lbl}) matches 0 rows."))
                    } else {
                        Ok(idxs.len())
                    }
                });
                match res {
                    Ok(kept) => {
                        *active_filter = Some(ActiveFilter::new(
                            col_name.clone(),
                            operator.clone(),
                            value.clone(),
                        ));
                        succeeded_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "filter".to_string(),
                            label: format!("Filter: {lbl}"),
                            ok: true,
                            message: format!("Active filter set ({kept} matching rows)"),
                        });
                    }
                    Err(err) => {
                        failed_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "filter".to_string(),
                            label: format!("Filter: {lbl}"),
                            ok: false,
                            message: err,
                        });
                        if stop_on_transform_error {
                            aborted = true;
                            break;
                        }
                    }
                }
            }
            RecipeStep::ClearFilter => {
                *active_filter = None;
                succeeded_steps += 1;
                step_reports.push(RecipeStepReport {
                    step_index: idx,
                    kind: "filter".to_string(),
                    label: "Clear Filter".to_string(),
                    ok: true,
                    message: "Cleared active case filter".to_string(),
                });
            }
            RecipeStep::SetSplit { col_name } => {
                let cleaned = col_name
                    .as_ref()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                if let Some(ref col) = cleaned {
                    if ds.col_index(col).is_none() {
                        failed_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "split".to_string(),
                            label: format!("Split by {col}"),
                            ok: false,
                            message: format!("Split column not found: {col}"),
                        });
                        if stop_on_transform_error {
                            aborted = true;
                            break;
                        }
                        continue;
                    }
                }
                *split_col = cleaned.clone();
                succeeded_steps += 1;
                let (lbl, msg) = match cleaned {
                    Some(c) => (format!("Split by {c}"), format!("Split File set to '{c}'")),
                    None => ("Clear Split".to_string(), "Cleared Split File".to_string()),
                };
                step_reports.push(RecipeStepReport {
                    step_index: idx,
                    kind: "split".to_string(),
                    label: lbl,
                    ok: true,
                    message: msg,
                });
            }
            RecipeStep::Analysis {
                label,
                request,
                chart_styles,
            } => {
                match execute_analysis_with_views(
                    ds,
                    request,
                    split_col.as_deref(),
                    active_filter.as_ref(),
                ) {
                    Ok((mut result, filter_idxs)) => {
                        if let Some(cols) = result.save_columns.clone() {
                            if !cols.is_empty() && !apply_saved_columns(ds, &cols, filter_idxs.as_deref()) {
                                result.save_columns = None;
                            }
                        }
                        let msg = if result.tables.is_empty() && result.charts.is_empty() {
                            result.decision.clone()
                        } else {
                            format!(
                                "{} table(s), {} chart(s)",
                                result.tables.len(),
                                result.charts.len()
                            )
                        };
                        succeeded_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "analysis".to_string(),
                            label: label.clone(),
                            ok: true,
                            message: msg,
                        });
                        outputs.push(RecipeOutputEntry {
                            step_index: idx,
                            label: label.clone(),
                            request: request.clone(),
                            result,
                            chart_styles: chart_styles.clone(),
                        });
                    }
                    Err(err) => {
                        failed_steps += 1;
                        step_reports.push(RecipeStepReport {
                            step_index: idx,
                            kind: "analysis".to_string(),
                            label: label.clone(),
                            ok: false,
                            message: err,
                        });
                    }
                }
            }
        }
    }

    let recipe_name = if remapped.name.trim().is_empty() {
        "Untitled Recipe".to_string()
    } else {
        remapped.name
    };

    Ok(RecipeRunResult {
        recipe_name,
        total_steps,
        succeeded_steps,
        failed_steps,
        aborted,
        step_reports,
        outputs,
    })
}

/// Serialize and validate a `SigmaRecipe` into pretty JSON (capped at `MAX_RECIPE_BYTES`).
pub fn serialize_recipe_json(recipe: &SigmaRecipe) -> Result<String, String> {
    validate_recipe(recipe)?;
    if recipe.name.trim().is_empty() {
        return Err("Recipe name cannot be empty.".to_string());
    }
    let json = serde_json::to_string_pretty(recipe)
        .map_err(|e| format!("Failed to serialize recipe: {e}"))?;
    if json.len() > MAX_RECIPE_BYTES {
        return Err(format!(
            "Serialized recipe is {} bytes, exceeding the {MAX_RECIPE_BYTES}-byte limit.",
            json.len()
        ));
    }
    Ok(json)
}

/// Size-check (`<= MAX_RECIPE_BYTES`), parse, and validate a `.sigmarecipe` JSON string.
pub fn parse_recipe_json(raw: &str) -> Result<SigmaRecipe, String> {
    if raw.len() > MAX_RECIPE_BYTES {
        return Err(format!(
            "Recipe content is {} bytes, exceeding the maximum allowed {MAX_RECIPE_BYTES} bytes.",
            raw.len()
        ));
    }
    let recipe: SigmaRecipe =
        serde_json::from_str(raw).map_err(|e| format!("Invalid recipe JSON: {e}"))?;
    validate_recipe(&recipe)?;
    Ok(recipe)
}

/// Serialize and write a validated `SigmaRecipe` JSON file (capped at `MAX_RECIPE_BYTES`).
pub fn save_recipe_file(recipe: &SigmaRecipe, path: &Path) -> Result<usize, String> {
    let json = serialize_recipe_json(recipe)?;
    std::fs::write(path, json.as_bytes()).map_err(|e| format!("Failed to write recipe: {e}"))?;
    Ok(json.len())
}

/// Read, size-check (`<= MAX_RECIPE_BYTES`), and validate a `.sigmarecipe` file.
pub fn load_recipe_file(path: &Path) -> Result<SigmaRecipe, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Failed to inspect recipe file: {e}"))?;
    if meta.len() > MAX_RECIPE_BYTES as u64 {
        return Err(format!(
            "Recipe file is {} bytes, exceeding the maximum allowed {MAX_RECIPE_BYTES} bytes.",
            meta.len()
        ));
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("Failed to read recipe: {e}"))?;
    parse_recipe_json(&raw)
}

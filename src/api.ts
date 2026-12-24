import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { renderChartToPngBase64, renderChartToSvgString } from "./components/EChartBox";
import { isTauriRuntime, isWebDemoMode } from "./runtime";
import type {
  AnalysisResult,
  ApplyRecipeDto,
  ChartSpec,
  ClearScope,
  ColumnPeek,
  DatasetMetaDto,
  ExcelSheet,
  GridSlice,
  OutputItem,
  RecipeCompatibility,
  RecipeStep,
  SigmaRecipe,
  TransformResponse,
  VariableMeta,
} from "./types";

export interface OpenedProjectDto {
  meta: DatasetMetaDto;
  outputs: OutputItem[];
  transform_history: string[];
}

export interface ExternalFileInfo {
  path: string;
  file_name: string;
  n_rows: number;
  variables: string[];
}

export const isWebDemo = isWebDemoMode();

export type { WasmLoadState } from "./wasmApi";

export function subscribeWasmLoad(fn: (s: import("./wasmApi").WasmLoadState) => void): () => void {
  if (isTauriRuntime()) {
    fn({ status: "ready", loaded: 0, total: null, percent: 100 });
    return () => {};
  }
  let unsub: (() => void) | null = null;
  let cancelled = false;
  loadWasmModule().then((mod) => {
    if (!cancelled) {
      unsub = mod.subscribeWasmLoad(fn);
    }
  });
  return () => {
    cancelled = true;
    unsub?.();
  };
}

let wasmApiModulePromise: Promise<typeof import("./wasmApi")> | null = null;
function loadWasmModule() {
  if (!wasmApiModulePromise) {
    wasmApiModulePromise = import("./wasmApi");
  }
  return wasmApiModulePromise;
}

async function getWasmApi() {
  return (await loadWasmModule()).wasmApi;
}

export async function openBrowserFileObject(file: File) {
  const mod = await loadWasmModule();
  return mod.openFileObject(file);
}

export const api = {
  getDatasetMeta: async () =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("get_dataset_meta")
      : (await getWasmApi()).getDatasetMeta(),
  getGridSlice: async (rowStart: number, rowCount: number, showLabels: boolean) =>
    isTauriRuntime()
      ? invoke<GridSlice>("get_grid_slice", { rowStart, rowCount, showLabels })
      : (await getWasmApi()).getGridSlice(rowStart, rowCount, showLabels),
  getColumnPeek: async (col: string) =>
    isTauriRuntime()
      ? invoke<ColumnPeek>("get_column_peek", { col })
      : (await getWasmApi()).getColumnPeek(col),
  setSplitFile: async (col: string | null) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("set_split_file", { col })
      : (await getWasmApi()).setSplitFile(col),
  setSelectCases: async (colName: string | null, operator: string | null, value: string | null) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("set_select_cases", { colName, operator, value })
      : (await getWasmApi()).setSelectCases(colName, operator, value),
  setCell: async (row: number, col: number, value: string) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("set_cell", { row, col, value })
      : (await getWasmApi()).setCell(row, col, value),
  pasteTsv: async (startRow: number, startCol: number, tsv: string) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("paste_tsv", { startRow, startCol, tsv })
      : (await getWasmApi()).pasteTsv(startRow, startCol, tsv),
  clearRange: async (r1: number, c1: number, r2: number, c2: number) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("clear_range", { r1, c1, r2, c2 })
      : (await getWasmApi()).clearRange(r1, c1, r2, c2),
  clearSelection: async (r1: number, c1: number, r2: number, c2: number, scope: ClearScope) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("clear_selection", { r1, c1, r2, c2, scope })
      : (await getWasmApi()).clearSelection(r1, c1, r2, c2, scope),
  copyRangeTsv: async (r1: number, c1: number, r2: number, c2: number, showLabels: boolean) =>
    isTauriRuntime()
      ? invoke<string>("copy_range_tsv", { r1, c1, r2, c2, showLabels })
      : (await getWasmApi()).copyRangeTsv(r1, c1, r2, c2, showLabels),
  findEdgeCell: async (row: number, col: number, dr: number, dc: number) =>
    isTauriRuntime()
      ? invoke<[number, number]>("find_edge_cell", { row, col, dr, dc })
      : (await getWasmApi()).findEdgeCell(row, col, dr, dc),
  addRows: async (count: number) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("add_rows", { count })
      : (await getWasmApi()).addRows(count),
  addColumn: async (name: string, isText: boolean) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("add_column", { name, isText })
      : (await getWasmApi()).addColumn(name, isText),
  insertRow: async (row: number) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("insert_row", { row })
      : (await getWasmApi()).insertRow(row),
  insertColumn: async (col: number, name: string | null, isText: boolean) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("insert_column", { col, name, isText })
      : (await getWasmApi()).insertColumn(col, name, isText),
  deleteColumn: async (col: number) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("delete_column", { col })
      : (await getWasmApi()).deleteColumn(col),
  updateVariable: async (col: number, meta: VariableMeta) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("update_variable", { col, meta })
      : (await getWasmApi()).updateVariable(col, meta),
  undo: async () =>
    isTauriRuntime() ? invoke<DatasetMetaDto>("undo_action") : (await getWasmApi()).undo(),
  redo: async () =>
    isTauriRuntime() ? invoke<DatasetMetaDto>("redo_action") : (await getWasmApi()).redo(),
  newBlank: async () =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("new_blank_dataset")
      : (await getWasmApi()).newBlank(),
  loadSample: async (preset: "insurance" | "qc" | "clinical" = "insurance") =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("load_sample_dataset", { preset })
      : (await getWasmApi()).loadSample(preset),
  /** Desktop only: the browser version cannot open Excel files. */
  excelSheets: async (path: string) => invoke<ExcelSheet[]>("excel_sheets", { path }),
  openDataFilePath: async (path: string, sheet: string | null = null) =>
    isTauriRuntime()
      ? invoke<DatasetMetaDto>("open_data_file", { path, sheet })
      : (await getWasmApi()).openDataFilePath(path),
  openSigmaProjectPath: async (path: string) =>
    isTauriRuntime()
      ? invoke<OpenedProjectDto>("open_sigma_project", { path })
      : (await getWasmApi()).openSigmaProjectPath(path),
  getUniqueGroups: async (col: string) =>
    isTauriRuntime()
      ? invoke<[string, string][]>("get_unique_groups", { col })
      : (await getWasmApi()).getUniqueGroups(col),
  runTransform: async (request: Record<string, unknown>) =>
    isTauriRuntime()
      ? invoke<TransformResponse>("run_transform", { request })
      : (await getWasmApi()).runTransform(request),
  runAnalysis: async (request: Record<string, unknown>) =>
    isTauriRuntime()
      ? invoke<AnalysisResult>("run_analysis", { request })
      : (await getWasmApi()).runAnalysis(request),
  pickExternalFileForMerge: async (): Promise<ExternalFileInfo | null> => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).pickExternalFileForMerge();
    }
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Data Files", extensions: ["csv", "tsv", "tab", "txt", "xlsx", "xls", "sav", "sigma", "sigmastudio", "json"] },
      ],
    });
    if (typeof selected === "string") {
      return invoke<ExternalFileInfo>("inspect_external_file", { path: selected });
    }
    return null;
  },
  mergeExternalFile: async (
    path: string,
    mode: "left_join" | "inner_join" | "append",
    leftKey: string | null,
    rightKey: string | null
  ) =>
    isTauriRuntime()
      ? invoke<TransformResponse>("merge_external_file", {
          path,
          mode,
          leftKey,
          rightKey,
        })
      : (await getWasmApi()).mergeExternalFile(path, mode, leftKey, rightKey),

  /** Lets the user choose a file without loading it: a path on the desktop, a File in the browser. */
  pickOpenFile: async (): Promise<string | File | null> => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).pickOpenFile();
    }
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Data & Sigma Projects", extensions: ["sigma", "sav", "csv", "tsv", "tab", "txt", "xlsx", "xls", "sigmastudio", "json"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  /** Opens a separate window with its own data; the browser version opens another tab. */
  openInNewWindow: async (path: string | null = null) => {
    if (isTauriRuntime()) {
      await invoke<void>("open_in_new_window", { path });
    } else {
      window.open(window.location.href, "_blank", "noopener");
    }
  },

  /** File passed on the command line of this window, available once. */
  takeStartupFile: async () => (isTauriRuntime() ? invoke<string | null>("take_startup_file") : null),

  saveProjectDialog: async (outputs: OutputItem[]) => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).saveProjectDialog(outputs);
    }
    const target = await save({
      defaultPath: "analysis.sigma",
      filters: [{ name: "SigmaStudio Reproducible Project (.sigma)", extensions: ["sigma", "sigmastudio"] }],
    });
    if (target) {
      return invoke<string>("save_sigma_project", { outputs, path: target });
    }
    return null;
  },

  saveFileDialog: async (ext: "csv" | "xlsx" | "sav" | "sigmastudio") => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).saveFileDialog(ext);
    }
    const target = await save({
      defaultPath: `sigmastudio_data.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    if (target) {
      return invoke<string>("save_data_file", { path: target });
    }
    return null;
  },

  exportReportDialog: async (items: AnalysisResult[], ext: "docx" | "html") => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).exportReportDialog(items, ext);
    }
    const target = await save({
      defaultPath: `sigmastudio_report.${ext}`,
      filters: [{ name: ext === "docx" ? "Word Document (.docx)" : "HTML Report (.html)", extensions: [ext] }],
    });
    if (target) {
      const richItems = items.map((item) => ({
        ...item,
        chart_images: (item.charts ?? []).map((ch) => renderChartToPngBase64(ch)),
      }));
      return invoke<string>("export_report_file", { items: richItems, path: target });
    }
    return null;
  },

  saveChartPngDialog: async (spec: ChartSpec) => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).saveChartPngDialog(spec);
    }
    const dataUrl = renderChartToPngBase64(spec, 3);
    if (!dataUrl) throw new Error("Failed to render 300 DPI PNG from chart.");
    const rawName = (spec.style?.title?.trim() || spec.title || "chart")
      .replace(/[^a-zA-Z0-9_-]+/g, "_")
      .replace(/^_+|_+$/g, "")
      .slice(0, 48) || "chart";
    const target = await save({
      defaultPath: `${rawName}_300dpi.png`,
      filters: [{ name: "PNG Image (300 DPI)", extensions: ["png"] }],
    });
    if (target) {
      return invoke<string>("save_chart_export", { path: target, format: "png", data: dataUrl });
    }
    return null;
  },

  saveChartSvgDialog: async (spec: ChartSpec) => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).saveChartSvgDialog(spec);
    }
    const svg = renderChartToSvgString(spec);
    if (!svg) throw new Error("Failed to render vector SVG from chart.");
    const rawName = (spec.style?.title?.trim() || spec.title || "chart")
      .replace(/[^a-zA-Z0-9_-]+/g, "_")
      .replace(/^_+|_+$/g, "")
      .slice(0, 48) || "chart";
    const target = await save({
      defaultPath: `${rawName}.svg`,
      filters: [{ name: "Vector SVG (.svg)", extensions: ["svg"] }],
    });
    if (target) {
      return invoke<string>("save_chart_export", { path: target, format: "svg", data: svg });
    }
    return null;
  },

  getSessionRecipeSteps: async () =>
    isTauriRuntime()
      ? invoke<RecipeStep[]>("get_session_recipe_steps")
      : (await getWasmApi()).getSessionRecipeSteps(),
  clearSessionRecipeSteps: async () =>
    isTauriRuntime()
      ? invoke<void>("clear_session_recipe_steps")
      : (await getWasmApi()).clearSessionRecipeSteps(),

  saveRecipeDialog: async (recipe: SigmaRecipe) => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).saveRecipeDialog(recipe);
    }
    const rawName = (recipe.name || "workflow")
      .trim()
      .replace(/[^a-zA-Z0-9_-]+/g, "_")
      .replace(/^_+|_+$/g, "")
      .slice(0, 48) || "workflow";
    const target = await save({
      defaultPath: `${rawName}.sigmarecipe`,
      filters: [{ name: "SigmaStudio Recipe (.sigmarecipe)", extensions: ["sigmarecipe", "json"] }],
    });
    if (target) {
      return invoke<string>("save_recipe_file_cmd", { recipe, path: target });
    }
    return null;
  },

  loadRecipeDialog: async (): Promise<SigmaRecipe | null> => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).loadRecipeDialog();
    }
    const selected = await open({
      multiple: false,
      filters: [
        { name: "SigmaStudio Recipes & Projects", extensions: ["sigmarecipe", "sigma", "sigmastudio", "json"] },
      ],
    });
    if (typeof selected === "string") {
      return invoke<SigmaRecipe>("load_recipe_file_cmd", { path: selected });
    }
    return null;
  },

  loadRecipePath: async (path: string) =>
    isTauriRuntime()
      ? invoke<SigmaRecipe>("load_recipe_file_cmd", { path })
      : (await getWasmApi()).loadRecipePath(path),

  pickDataFileForRecipe: async (): Promise<ExternalFileInfo | null> => {
    if (!isTauriRuntime()) {
      return (await getWasmApi()).pickDataFileForRecipe();
    }
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Data Files", extensions: ["csv", "tsv", "tab", "txt", "xlsx", "xls", "sav", "sigma", "sigmastudio", "json"] },
      ],
    });
    if (typeof selected === "string") {
      return invoke<ExternalFileInfo>("inspect_external_file", { path: selected });
    }
    return null;
  },

  inspectRecipeCompatibility: async (recipe: SigmaRecipe, externalDataPath: string | null) =>
    isTauriRuntime()
      ? invoke<RecipeCompatibility>("inspect_recipe_compatibility", {
          recipe,
          externalDataPath,
        })
      : (await getWasmApi()).inspectRecipeCompatibility(recipe, externalDataPath),

  applyRecipe: async (
    recipe: SigmaRecipe,
    columnMap: Record<string, string>,
    externalDataPath: string | null,
    stopOnTransformError: boolean
  ) =>
    isTauriRuntime()
      ? invoke<ApplyRecipeDto>("apply_recipe_cmd", {
          recipe,
          columnMap,
          externalDataPath,
          stopOnTransformError,
        })
      : (await getWasmApi()).applyRecipe(recipe, columnMap, externalDataPath, stopOnTransformError),

  runSyntaxScript: async (script: string, stopOnTransformError: boolean) =>
    isTauriRuntime()
      ? invoke<ApplyRecipeDto>("run_syntax_script_cmd", {
          script,
          stopOnTransformError,
        })
      : (await getWasmApi()).runSyntaxScript(script, stopOnTransformError),
};

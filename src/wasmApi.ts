/// <reference types="vite/client" />
import { renderChartToPngBase64, renderChartToSvgString } from "./components/EChartBox";
import type {
  AnalysisResult,
  ApplyRecipeDto,
  ChartSpec,
  ColumnPeek,
  DatasetMetaDto,
  GridSlice,
  OutputItem,
  RecipeCompatibility,
  RecipeStep,
  SigmaRecipe,
  TransformResponse,
  VariableMeta,
} from "./types";
import type { ExternalFileInfo, OpenedProjectDto } from "./api";

const MAX_BROWSER_UPLOAD_BYTES = 50 * 1024 * 1024;

interface RawWasmWorkspace {
  get_dataset_meta(): string;
  get_grid_slice(rowStart: number, rowCount: number, showLabels: boolean): string;
  get_column_peek(col: string): string;
  set_split_file(col?: string | null): string;
  set_select_cases(colName?: string | null, operator?: string | null, value?: string | null): string;
  set_cell(row: number, col: number, value: string): string;
  paste_tsv(startRow: number, startCol: number, tsv: string): string;
  add_rows(count: number): string;
  add_column(name: string, isText: boolean): string;
  delete_column(col: number): string;
  update_variable(col: number, metaJson: string): string;
  undo_action(): string;
  redo_action(): string;
  new_blank_dataset(): string;
  load_sample_dataset(preset: string): string;
  open_data_bytes(fileName: string, bytes: Uint8Array): string;
  open_sigma_project_str(raw: string): string;
  save_sigma_project_str(outputsJson: string): string;
  export_data_bytes(ext: string): Uint8Array;
  export_report_bytes(itemsJson: string, ext: string): Uint8Array;
  validate_chart_png(rawB64: string): Uint8Array;
  validate_chart_svg(svgXml: string): string;
  get_unique_groups(col: string): string;
  run_transform(requestJson: string): string;
  run_analysis(requestJson: string): string;
  register_external_bytes(token: string, fileName: string, bytes: Uint8Array): string;
  merge_external_token(token: string, mode: string, leftKey?: string | null, rightKey?: string | null): string;
  get_session_recipe_steps(): string;
  clear_session_recipe_steps(): void;
  run_syntax_script(script: string, stopOnTransformError: boolean): string;
  serialize_recipe(recipeJson: string): string;
  load_recipe_str(fileName: string, raw: string): string;
  inspect_recipe_compatibility(recipeJson: string, externalToken?: string | null): string;
  apply_recipe(
    recipeJson: string,
    columnMapJson: string,
    externalToken?: string | null,
    stopOnTransformError?: boolean
  ): string;
}

interface RawWasmModule {
  default(moduleOrPath?: string | URL): Promise<unknown>;
  WasmWorkspace: new () => RawWasmWorkspace;
}

let workspacePromise: Promise<RawWasmWorkspace> | null = null;
let extSeq = 0;

function baseUrl(): string {
  const base = import.meta.env.BASE_URL || "/";
  return base.endsWith("/") ? base : `${base}/`;
}

async function getWorkspace(): Promise<RawWasmWorkspace> {
  if (!workspacePromise) {
    workspacePromise = (async () => {
      const root = baseUrl();
      const jsUrl = `${root}wasm/sigma_wasm.js`;
      const wasmUrl = `${root}wasm/sigma_wasm_bg.wasm`;
      const mod = (await import(/* @vite-ignore */ jsUrl)) as RawWasmModule;
      await mod.default(wasmUrl);
      return new mod.WasmWorkspace();
    })().catch((err) => {
      workspacePromise = null;
      throw err;
    });
  }
  return workspacePromise;
}

function parseJson<T>(raw: string): T {
  return JSON.parse(raw) as T;
}

function sanitizeBaseName(raw: string | undefined, fallback: string): string {
  return (
    (raw || fallback)
      .trim()
      .replace(/[^a-zA-Z0-9_-]+/g, "_")
      .replace(/^_+|_+$/g, "")
      .slice(0, 48) || fallback
  );
}

function downloadBlob(data: Uint8Array | string, fileName: string, mime: string) {
  const part: BlobPart = data instanceof Uint8Array ? data.slice() : data;
  const blob = new Blob([part], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 1500);
}

function pickBrowserFile(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.style.display = "none";
    let settled = false;

    const finish = (file: File | null) => {
      if (settled) return;
      settled = true;
      window.removeEventListener("focus", onFocus);
      input.remove();
      resolve(file);
    };

    const onFocus = () => {
      window.setTimeout(() => {
        if (!settled && (!input.files || input.files.length === 0)) {
          finish(null);
        }
      }, 350);
    };

    input.addEventListener("change", () => finish(input.files?.[0] ?? null), { once: true });
    input.addEventListener("cancel", () => finish(null), { once: true });
    window.addEventListener("focus", onFocus, { once: true });
    document.body.appendChild(input);
    input.click();
  });
}

async function readFileBytesChecked(file: File): Promise<Uint8Array> {
  if (file.size > MAX_BROWSER_UPLOAD_BYTES) {
    throw new Error(`File "${file.name}" exceeds the 50 MB browser demo upload limit.`);
  }
  const buf = await file.arrayBuffer();
  return new Uint8Array(buf);
}

export async function openFileObject(
  file: File
): Promise<
  | { kind: "project"; project: OpenedProjectDto }
  | { kind: "data"; meta: DatasetMetaDto }
  | { kind: "recipe"; recipe: SigmaRecipe }
> {
  const ws = await getWorkspace();
  const lower = file.name.toLowerCase();
  if (lower.endsWith(".sigmarecipe")) {
    if (file.size > MAX_BROWSER_UPLOAD_BYTES) {
      throw new Error(`File "${file.name}" exceeds the size limit.`);
    }
    const text = await file.text();
    const recipe = parseJson<SigmaRecipe>(ws.load_recipe_str(file.name, text));
    return { kind: "recipe", recipe };
  }
  if (lower.endsWith(".sigma") || lower.endsWith(".sigmastudio")) {
    if (file.size > MAX_BROWSER_UPLOAD_BYTES) {
      throw new Error(`File "${file.name}" exceeds the 50 MB browser demo limit.`);
    }
    const text = await file.text();
    const project = parseJson<OpenedProjectDto>(ws.open_sigma_project_str(text));
    return { kind: "project", project };
  }
  const bytes = await readFileBytesChecked(file);
  const meta = parseJson<DatasetMetaDto>(ws.open_data_bytes(file.name, bytes));
  return { kind: "data", meta };
}

export const wasmApi = {
  getDatasetMeta: async () => parseJson<DatasetMetaDto>((await getWorkspace()).get_dataset_meta()),
  getGridSlice: async (rowStart: number, rowCount: number, showLabels: boolean) =>
    parseJson<GridSlice>((await getWorkspace()).get_grid_slice(rowStart, rowCount, showLabels)),
  getColumnPeek: async (col: string) =>
    parseJson<ColumnPeek>((await getWorkspace()).get_column_peek(col)),
  setSplitFile: async (col: string | null) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).set_split_file(col)),
  setSelectCases: async (colName: string | null, operator: string | null, value: string | null) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).set_select_cases(colName, operator, value)),
  setCell: async (row: number, col: number, value: string) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).set_cell(row, col, value)),
  pasteTsv: async (startRow: number, startCol: number, tsv: string) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).paste_tsv(startRow, startCol, tsv)),
  addRows: async (count: number) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).add_rows(count)),
  addColumn: async (name: string, isText: boolean) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).add_column(name, isText)),
  deleteColumn: async (col: number) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).delete_column(col)),
  updateVariable: async (col: number, meta: VariableMeta) =>
    parseJson<DatasetMetaDto>((await getWorkspace()).update_variable(col, JSON.stringify(meta))),
  undo: async () => parseJson<DatasetMetaDto>((await getWorkspace()).undo_action()),
  redo: async () => parseJson<DatasetMetaDto>((await getWorkspace()).redo_action()),
  newBlank: async () => parseJson<DatasetMetaDto>((await getWorkspace()).new_blank_dataset()),
  loadSample: async (preset: "insurance" | "qc" | "clinical" = "insurance") =>
    parseJson<DatasetMetaDto>((await getWorkspace()).load_sample_dataset(preset)),
  openDataFilePath: async (_path: string): Promise<DatasetMetaDto> => {
    throw new Error("Path-based file loading is only supported in the native Desktop app.");
  },
  openSigmaProjectPath: async (_path: string): Promise<OpenedProjectDto> => {
    throw new Error("Path-based project loading is only supported in the native Desktop app.");
  },
  getUniqueGroups: async (col: string) =>
    parseJson<[string, string][]>((await getWorkspace()).get_unique_groups(col)),
  runTransform: async (request: Record<string, unknown>) =>
    parseJson<TransformResponse>((await getWorkspace()).run_transform(JSON.stringify(request))),
  runAnalysis: async (request: Record<string, unknown>) =>
    parseJson<AnalysisResult>((await getWorkspace()).run_analysis(JSON.stringify(request))),

  pickExternalFileForMerge: async (): Promise<ExternalFileInfo | null> => {
    const file = await pickBrowserFile(".csv,.txt,.tsv,.sav,.sigma,.sigmastudio,.json");
    if (!file) return null;
    const ws = await getWorkspace();
    const bytes = await readFileBytesChecked(file);
    const token = `mem://${++extSeq}/${file.name}`;
    return parseJson<ExternalFileInfo>(ws.register_external_bytes(token, file.name, bytes));
  },

  mergeExternalFile: async (
    path: string,
    mode: "left_join" | "inner_join" | "append",
    leftKey: string | null,
    rightKey: string | null
  ) => {
    const ws = await getWorkspace();
    return parseJson<TransformResponse>(
      ws.merge_external_token(path, mode, leftKey, rightKey)
    );
  },

  openFileDialog: async (): Promise<
    { kind: "project"; project: OpenedProjectDto } | { kind: "data"; meta: DatasetMetaDto } | null
  > => {
    const file = await pickBrowserFile(".sigma,.sigmastudio,.sav,.csv,.txt,.tsv,.json,.xlsx,.xls");
    if (!file) return null;
    const opened = await openFileObject(file);
    if (opened.kind === "recipe") {
      throw new Error("Open .sigmarecipe files via Recipes or drag & drop.");
    }
    return opened;
  },

  saveProjectDialog: async (outputs: OutputItem[]) => {
    const ws = await getWorkspace();
    const raw = ws.save_sigma_project_str(JSON.stringify(outputs));
    downloadBlob(raw, "analysis.sigma", "application/json;charset=utf-8");
    return "Downloaded analysis.sigma";
  },

  saveFileDialog: async (ext: "csv" | "xlsx" | "sav" | "sigmastudio") => {
    const ws = await getWorkspace();
    const bytes = ws.export_data_bytes(ext);
    const mime =
      ext === "csv"
        ? "text/csv;charset=utf-8"
        : ext === "sigmastudio"
          ? "application/json;charset=utf-8"
          : "application/octet-stream";
    downloadBlob(bytes, `sigmastudio_data.${ext}`, mime);
    return `Downloaded sigmastudio_data.${ext}`;
  },

  exportReportDialog: async (items: AnalysisResult[], ext: "docx" | "html") => {
    const ws = await getWorkspace();
    const richItems = items.map((item) => ({
      ...item,
      chart_images: (item.charts ?? []).map((ch) => renderChartToPngBase64(ch)),
    }));
    const bytes = ws.export_report_bytes(JSON.stringify(richItems), ext);
    const mime =
      ext === "docx"
        ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        : "text/html;charset=utf-8";
    downloadBlob(bytes, `sigmastudio_report.${ext}`, mime);
    return `Downloaded sigmastudio_report.${ext}`;
  },

  saveChartPngDialog: async (spec: ChartSpec) => {
    const dataUrl = renderChartToPngBase64(spec, 3);
    if (!dataUrl) throw new Error("Failed to render 300 DPI PNG from chart.");
    const ws = await getWorkspace();
    const bytes = ws.validate_chart_png(dataUrl);
    const base = sanitizeBaseName(spec.style?.title?.trim() || spec.title, "chart");
    downloadBlob(bytes, `${base}_300dpi.png`, "image/png");
    return `Downloaded ${base}_300dpi.png (300 DPI)`;
  },

  saveChartSvgDialog: async (spec: ChartSpec) => {
    const svg = renderChartToSvgString(spec);
    if (!svg) throw new Error("Failed to render vector SVG from chart.");
    const ws = await getWorkspace();
    const validSvg = ws.validate_chart_svg(svg);
    const base = sanitizeBaseName(spec.style?.title?.trim() || spec.title, "chart");
    downloadBlob(validSvg, `${base}.svg`, "image/svg+xml;charset=utf-8");
    return `Downloaded ${base}.svg`;
  },

  getSessionRecipeSteps: async () =>
    parseJson<RecipeStep[]>((await getWorkspace()).get_session_recipe_steps()),

  clearSessionRecipeSteps: async () => {
    (await getWorkspace()).clear_session_recipe_steps();
  },

  saveRecipeDialog: async (recipe: SigmaRecipe) => {
    const ws = await getWorkspace();
    const json = ws.serialize_recipe(JSON.stringify(recipe));
    const base = sanitizeBaseName(recipe.name, "workflow");
    downloadBlob(json, `${base}.sigmarecipe`, "application/json;charset=utf-8");
    return `Downloaded ${base}.sigmarecipe (${recipe.steps.length} steps)`;
  },

  loadRecipeDialog: async (): Promise<SigmaRecipe | null> => {
    const file = await pickBrowserFile(".sigmarecipe,.sigma,.sigmastudio,.json");
    if (!file) return null;
    if (file.size > MAX_BROWSER_UPLOAD_BYTES) {
      throw new Error(`File "${file.name}" exceeds the size limit.`);
    }
    const ws = await getWorkspace();
    const raw = await file.text();
    return parseJson<SigmaRecipe>(ws.load_recipe_str(file.name, raw));
  },

  loadRecipePath: async (_path: string): Promise<SigmaRecipe> => {
    throw new Error("Path-based recipe loading is only supported in the native Desktop app.");
  },

  pickDataFileForRecipe: async (): Promise<ExternalFileInfo | null> => {
    const file = await pickBrowserFile(".csv,.txt,.tsv,.sav,.sigma,.sigmastudio,.json");
    if (!file) return null;
    const ws = await getWorkspace();
    const bytes = await readFileBytesChecked(file);
    const token = `mem://${++extSeq}/${file.name}`;
    return parseJson<ExternalFileInfo>(ws.register_external_bytes(token, file.name, bytes));
  },

  inspectRecipeCompatibility: async (recipe: SigmaRecipe, externalDataPath: string | null) => {
    const ws = await getWorkspace();
    return parseJson<RecipeCompatibility>(
      ws.inspect_recipe_compatibility(JSON.stringify(recipe), externalDataPath)
    );
  },

  applyRecipe: async (
    recipe: SigmaRecipe,
    columnMap: Record<string, string>,
    externalDataPath: string | null,
    stopOnTransformError: boolean
  ) => {
    const ws = await getWorkspace();
    return parseJson<ApplyRecipeDto>(
      ws.apply_recipe(
        JSON.stringify(recipe),
        JSON.stringify(columnMap),
        externalDataPath,
        stopOnTransformError
      )
    );
  },

  runSyntaxScript: async (script: string, stopOnTransformError: boolean) => {
    const ws = await getWorkspace();
    return parseJson<ApplyRecipeDto>(ws.run_syntax_script(script, stopOnTransformError));
  },
};

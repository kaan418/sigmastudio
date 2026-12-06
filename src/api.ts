import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { renderChartToPngBase64 } from "./components/EChartBox";
import type {
  AnalysisResult,
  ColumnPeek,
  DatasetMetaDto,
  GridSlice,
  OutputItem,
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

export const api = {
  getDatasetMeta: () => invoke<DatasetMetaDto>("get_dataset_meta"),
  getGridSlice: (rowStart: number, rowCount: number, showLabels: boolean) =>
    invoke<GridSlice>("get_grid_slice", { rowStart, rowCount, showLabels }),
  getColumnPeek: (col: string) => invoke<ColumnPeek>("get_column_peek", { col }),
  setSplitFile: (col: string | null) => invoke<DatasetMetaDto>("set_split_file", { col }),
  setSelectCases: (colName: string | null, operator: string | null, value: string | null) =>
    invoke<DatasetMetaDto>("set_select_cases", { colName, operator, value }),
  setCell: (row: number, col: number, value: string) =>
    invoke<DatasetMetaDto>("set_cell", { row, col, value }),
  pasteTsv: (startRow: number, startCol: number, tsv: string) =>
    invoke<DatasetMetaDto>("paste_tsv", { startRow, startCol, tsv }),
  addRows: (count: number) => invoke<DatasetMetaDto>("add_rows", { count }),
  addColumn: (name: string, isText: boolean) =>
    invoke<DatasetMetaDto>("add_column", { name, isText }),
  deleteColumn: (col: number) => invoke<DatasetMetaDto>("delete_column", { col }),
  updateVariable: (col: number, meta: VariableMeta) =>
    invoke<DatasetMetaDto>("update_variable", { col, meta }),
  undo: () => invoke<DatasetMetaDto>("undo_action"),
  redo: () => invoke<DatasetMetaDto>("redo_action"),
  newBlank: () => invoke<DatasetMetaDto>("new_blank_dataset"),
  loadSample: (preset: "insurance" | "qc" | "clinical" = "insurance") =>
    invoke<DatasetMetaDto>("load_sample_dataset", { preset }),
  openDataFilePath: (path: string) => invoke<DatasetMetaDto>("open_data_file", { path }),
  openSigmaProjectPath: (path: string) => invoke<OpenedProjectDto>("open_sigma_project", { path }),
  getUniqueGroups: (col: string) => invoke<[string, string][]>("get_unique_groups", { col }),
  runTransform: (request: Record<string, unknown>) =>
    invoke<TransformResponse>("run_transform", { request }),
  runAnalysis: (request: Record<string, unknown>) =>
    invoke<AnalysisResult>("run_analysis", { request }),
  pickExternalFileForMerge: async (): Promise<ExternalFileInfo | null> => {
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Data Files", extensions: ["csv", "xlsx", "xls", "sav", "sigma", "sigmastudio", "json"] },
      ],
    });
    if (typeof selected === "string") {
      return invoke<ExternalFileInfo>("inspect_external_file", { path: selected });
    }
    return null;
  },
  mergeExternalFile: (
    path: string,
    mode: "left_join" | "inner_join" | "append",
    leftKey: string | null,
    rightKey: string | null
  ) =>
    invoke<TransformResponse>("merge_external_file", {
      path,
      mode,
      leftKey,
      rightKey,
    }),

  openFileDialog: async (): Promise<{ kind: "project"; project: OpenedProjectDto } | { kind: "data"; meta: DatasetMetaDto } | null> => {
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Data & Sigma Projects", extensions: ["sigma", "sav", "csv", "xlsx", "xls", "sigmastudio", "json"] },
      ],
    });
    if (typeof selected === "string") {
      const lower = selected.toLowerCase();
      if (lower.endsWith(".sigma") || lower.endsWith(".sigmastudio")) {
        const project = await invoke<OpenedProjectDto>("open_sigma_project", { path: selected });
        return { kind: "project", project };
      }
      const meta = await invoke<DatasetMetaDto>("open_data_file", { path: selected });
      return { kind: "data", meta };
    }
    return null;
  },

  saveProjectDialog: async (outputs: OutputItem[]) => {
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
};

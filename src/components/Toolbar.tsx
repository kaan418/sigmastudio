import {
  Columns2,
  Compass,
  FileSpreadsheet,
  Filter,
  FolderOpen,
  ListChecks,
  Redo2,
  RotateCw,
  Split,
  Tag,
  Terminal,
  Undo2,
  X,
} from "lucide-react";
import type { DatasetMetaDto, DialogKind } from "../types";

interface ToolbarProps {
  meta: DatasetMetaDto | null;
  showLabels: boolean;
  view: "data" | "variable" | "split" | "output";
  hasRerunnableOutputs: boolean;
  onOpenFile: () => void;
  onExportData: (ext: "sav" | "xlsx") => void;
  onUndo: () => void;
  onRedo: () => void;
  onToggleLabels: () => void;
  onClearSplit: () => void;
  onClearFilter: () => void;
  onOpenWizard: () => void;
  onOpenDialog: (kind: DialogKind) => void;
  onRerunAll: () => void;
  onOpenRecipes: () => void;
  onOpenSyntax: () => void;
  onToggleSplitView: () => void;
}

export function Toolbar({
  meta,
  showLabels,
  view,
  hasRerunnableOutputs,
  onOpenFile,
  onExportData,
  onUndo,
  onRedo,
  onToggleLabels,
  onClearSplit,
  onClearFilter,
  onOpenWizard,
  onOpenDialog,
  onRerunAll,
  onOpenRecipes,
  onOpenSyntax,
  onToggleSplitView,
}: ToolbarProps) {
  return (
    <div className="toolbar" role="toolbar" aria-label="Quick Actions">
      <div className="tb-group">
        <button className="tb-btn" onClick={onOpenFile}>
          <FolderOpen size={13} /> Open
        </button>
        <button className="tb-btn" onClick={() => onExportData("sav")} title="Export SPSS .sav">
          <FileSpreadsheet size={13} /> .sav
        </button>
        <button className="tb-btn" onClick={() => onExportData("xlsx")} title="Export Excel .xlsx">
          .xlsx
        </button>
        <div className="tb-sep" />
        <button className="tb-btn ghost" disabled={!meta?.can_undo} onClick={onUndo} title="Undo" aria-label="Undo">
          <Undo2 size={14} />
        </button>
        <button className="tb-btn ghost" disabled={!meta?.can_redo} onClick={onRedo} title="Redo" aria-label="Redo">
          <Redo2 size={14} />
        </button>
        <div className="tb-sep" />
        <button
          className={`tb-btn ${showLabels ? "active" : ""}`}
          aria-pressed={showLabels}
          onClick={onToggleLabels}
          title="Toggle 1 ⇄ A Value Labels"
        >
          <Tag size={13} /> Labels
        </button>
        <button className={`tb-btn ${meta?.split_col ? "active" : ""}`} aria-pressed={Boolean(meta?.split_col)} onClick={() => onOpenDialog("d_split_file")}>
          <Split size={13} /> Split
        </button>
        <button className={`tb-btn ${meta?.active_filter_label ? "active" : ""}`} aria-pressed={Boolean(meta?.active_filter_label)} onClick={() => onOpenDialog("d_select_cases")}>
          <Filter size={13} /> Filter
        </button>
        {meta?.split_col && (
          <button className="badge-pill" onClick={onClearSplit} aria-label={`Clear split ${meta.split_col}`}>
            Split: {meta.split_col} <X size={11} />
          </button>
        )}
        {meta?.active_filter_label && (
          <button className="badge-pill" onClick={onClearFilter} aria-label="Clear active filter">
            {meta.active_filter_label} ({meta.active_rows}/{meta.total_rows}) <X size={11} />
          </button>
        )}
        <div className="tb-sep" />
        <button className="tb-btn" onClick={onOpenWizard}>
          <Compass size={13} /> Which Test?
        </button>
        <button className="tb-btn" onClick={() => onOpenDialog("descriptives")}>Descriptives</button>
        <button className="tb-btn" onClick={() => onOpenDialog("two_sample_t")}>t-Test</button>
        <button className="tb-btn" onClick={() => onOpenDialog("one_way_anova")}>ANOVA</button>
        <button className="tb-btn" onClick={() => onOpenDialog("regression")}>Regression</button>
      </div>
      <div className="tb-group">
        {hasRerunnableOutputs && (
          <button className="tb-btn" onClick={onRerunAll} title="Re-run all analyses on latest data">
            <RotateCw size={13} /> Re-run All
          </button>
        )}
        <button className="tb-btn" onClick={onOpenRecipes} title="Build, Save, or Apply Analysis Recipe">
          <ListChecks size={13} /> Recipes
        </button>
        <button className="tb-btn" onClick={onOpenSyntax} title="Run SPSS/Minitab-style Syntax Script">
          <Terminal size={13} /> Syntax
        </button>
        <button className={`tb-btn ${view === "split" ? "active" : ""}`} aria-pressed={view === "split"} onClick={onToggleSplitView} title="Side-by-side Data & Output">
          <Columns2 size={13} /> Split View
        </button>
      </div>
    </div>
  );
}

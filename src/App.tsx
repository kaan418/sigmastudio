import { useCallback, useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  BarChart3,
  Columns2,
  Compass,
  Info,
  Lightbulb,
  Moon,
  SlidersHorizontal,
  Sun,
  Table2,
  Upload,
} from "lucide-react";
import { api, isWebDemo, openBrowserFileObject, subscribeWasmLoad, type WasmLoadState } from "./api";
import { fillSelection, putOnClipboard, rememberCopy, resultTable, sheetTable } from "./clipboard";
import { usableOutputs } from "./outputs";
import { isTauriRuntime } from "./runtime";
import { AnalysisDialogModal, CommandPalette } from "./components/AnalysisDialogs";
import {
  AboutModal,
  AddVariableModal,
  CloseConfirmModal,
  ConfirmModal,
  SheetPickerModal,
  type ConfirmRequest,
  type SheetChoice,
} from "./components/AppModals";
import { DataGridPane, selectionBounds, type CellCoord, type CellEditing, type GridSelection } from "./components/DataGridPane";
import { MenuBar } from "./components/MenuBar";
import { OutputViewerPane } from "./components/OutputViewerPane";
import { PlotStudioModal } from "./components/PlotStudioModal";
import { RecipeModal } from "./components/RecipeModal";
import { SigmaLogo } from "./components/SigmaLogo";
import { WhichTestWizard } from "./components/StudyTools";
import { SyntaxModal } from "./components/SyntaxModal";
import { Toolbar } from "./components/Toolbar";
import { UpdaterModal } from "./components/UpdaterModal";
import { VariableViewPane } from "./components/VariableViewPane";
import type {
  AnalysisResult,
  ApplyRecipeDto,
  ColumnPeek,
  DatasetMetaDto,
  DialogKind,
  GridSlice,
  OutputItem,
  PlotStyle,
  SigmaRecipe,
  VariableMeta,
} from "./types";

type ViewMode = "data" | "variable" | "split" | "output";

const GRID_WINDOW_SIZE = 400;
const GRID_WINDOW_BUFFER = 80;
const PASSIVE_BLOCK = 40;

/** Says so when a pasted first row became the column names. */
function pasteMessage(before: DatasetMetaDto | null, after: DatasetMetaDto, r: number, c: number): string {
  const name = after.variables[0]?.name ?? "";
  const named = r === 0 && c === 0 && name !== before?.variables[0]?.name && !/^VAR\d+$/.test(name);
  return named
    ? "Pasted; the first row became the column names. If it is data, press Ctrl+Z and add a row of names above it"
    : `Pasted clipboard block at R${r + 1}C${c + 1}`;
}

export default function App() {
  const [view, setView] = useState<ViewMode>("data");
  const [dark, setDark] = useState(false);
  const [showHints, setShowHints] = useState(true);
  const [defaultAlpha, setDefaultAlpha] = useState(0.05);
  const [showLabels, setShowLabels] = useState(true);
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [wizardOpen, setWizardOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [updaterOpen, setUpdaterOpen] = useState(false);
  const [recipeOpen, setRecipeOpen] = useState(false);
  const [syntaxOpen, setSyntaxOpen] = useState(false);
  const [droppedRecipe, setDroppedRecipe] = useState<SigmaRecipe | null>(null);
  const [plotStudioTarget, setPlotStudioTarget] = useState<{ outputId: string; chartIdx: number } | null>(null);
  const [addVarModal, setAddVarModal] = useState<{ isText: boolean; name: string } | null>(null);
  const [closeConfirmOpen, setCloseConfirmOpen] = useState(false);
  const [confirmReq, setConfirmReq] = useState<ConfirmRequest | null>(null);
  const [sheetChoice, setSheetChoice] = useState<SheetChoice | null>(null);
  const [isDirty, setIsDirty] = useState(false);
  const [isDraggingFile, setIsDraggingFile] = useState(false);
  const [wasmLoad, setWasmLoad] = useState<WasmLoadState>({
    status: isTauriRuntime() ? "ready" : "idle",
    loaded: 0,
    total: null,
    percent: null,
  });
  const [queuedSampleLabel, setQueuedSampleLabel] = useState<string | null>(null);

  const [meta, setMeta] = useState<DatasetMetaDto | null>(null);
  const [slice, setSlice] = useState<GridSlice | null>(null);
  const [dataRev, setDataRev] = useState(0);
  const [rowBlockFloor, setRowBlockFloor] = useState(PASSIVE_BLOCK);
  const [colBlockFloor, setColBlockFloor] = useState(PASSIVE_BLOCK);
  const [peek, setPeek] = useState<ColumnPeek | null>(null);
  const [selection, setSelection] = useState<GridSelection>({
    anchor: { r: 0, c: 0 },
    focus: { r: 0, c: 0 },
  });
  const [editing, setEditing] = useState<CellEditing | null>(null);
  const [fileName, setFileName] = useState<string | null>(null);
  const [outputs, setOutputs] = useState<OutputItem[]>([]);
  const [toast, setToast] = useState<{ msg: string; err?: boolean } | null>(null);
  const [dialog, setDialog] = useState<DialogKind>(null);
  const [vlIdx, setVlIdx] = useState<number>(0);

  const setSelectedCell = useCallback((cell: CellCoord | ((prev: CellCoord) => CellCoord)) => {
    setSelection((prev) => {
      const next = typeof cell === "function" ? cell(prev.anchor) : cell;
      return { anchor: next, focus: next };
    });
  }, []);

  const scrollRef = useRef<HTMLDivElement>(null);
  const sliceStartRef = useRef(0);
  const fetchingWindowRef = useRef(false);
  const pendingWindowStartRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const isDirtyRef = useRef(false);
  const hasOutputsRef = useRef(false);
  const openingRef = useRef(false);
  const sizeRef = useRef({ r: 0, c: 0 });
  const allowCloseRef = useRef(false);
  const loadGenRef = useRef(0);
  const dragModeRef = useRef<null | "cell" | "row" | "col">(null);
  const headerDraggedRef = useRef(false);
  const focusFromKeysRef = useRef(false);

  useEffect(() => {
    let keysLast = false;
    const onPointer = () => {
      keysLast = false;
      focusFromKeysRef.current = false;
    };
    const onKey = () => {
      keysLast = true;
    };
    const onFocus = () => {
      focusFromKeysRef.current = keysLast;
    };
    window.addEventListener("pointerdown", onPointer, true);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("focusin", onFocus);
    return () => {
      window.removeEventListener("pointerdown", onPointer, true);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("focusin", onFocus);
    };
  }, []);

  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);

  useEffect(() => {
    hasOutputsRef.current = outputs.length > 0;
  }, [outputs]);

  // Several windows can be open: show which file each one holds in the title bar and taskbar.
  useEffect(() => {
    const title = fileName ? `${fileName} — SigmaStudio` : "SigmaStudio — Statistical Workbench";
    if (isTauriRuntime()) {
      getCurrentWindow().setTitle(title).catch(() => {});
    } else {
      document.title = title;
    }
  }, [fileName]);

  useEffect(() => {
    const endDrag = () => {
      dragModeRef.current = null;
    };
    window.addEventListener("mouseup", endDrag);
    return () => window.removeEventListener("mouseup", endDrag);
  }, []);

  useEffect(() => {
    return subscribeWasmLoad((st) => setWasmLoad(st));
  }, []);

  useEffect(() => {
    if (isTauriRuntime()) {
      let unlisten: (() => void) | null = null;
      getCurrentWindow()
        .onCloseRequested((event) => {
          if (isDirtyRef.current && !allowCloseRef.current) {
            event.preventDefault();
            setCloseConfirmOpen(true);
          }
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
      return () => {
        if (unlisten) unlisten();
      };
    }

    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      if (isDirtyRef.current) {
        e.preventDefault();
        e.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, []);

  const notify = useCallback((msg: string, err = false, ms = 3600) => {
    setToast({ msg, err });
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, ms);
  }, []);

  const safeRun = useCallback(
    async (fn: () => Promise<void>) => {
      try {
        await fn();
      } catch (e) {
        notify(String(e), true);
      }
    },
    [notify]
  );

  const refreshData = useCallback(
    async (labelsFlag = showLabels, keepWindow = true) => {
      const myGen = ++loadGenRef.current;
      try {
        const m = await api.getDatasetMeta();
        if (myGen !== loadGenRef.current) return;
        setMeta(m);
        const sameSize = sizeRef.current.r === m.total_rows && sizeRef.current.c === m.total_cols;
        sizeRef.current = { r: m.total_rows, c: m.total_cols };
        if (!keepWindow) {
          setRowBlockFloor(PASSIVE_BLOCK);
          setColBlockFloor(PASSIVE_BLOCK);
        }
        const dispR = Math.max(keepWindow ? rowBlockFloor : PASSIVE_BLOCK, m.total_rows + PASSIVE_BLOCK);
        const dispC = Math.max(keepWindow ? colBlockFloor : PASSIVE_BLOCK, m.total_cols + 16);
        setSelection((prev) => {
          const maxR = Math.max(0, dispR - 1);
          const maxC = Math.max(0, dispC - 1);
          return {
            anchor: { r: Math.min(prev.anchor.r, maxR), c: Math.min(prev.anchor.c, maxC) },
            focus: { r: Math.min(prev.focus.r, maxR), c: Math.min(prev.focus.c, maxC) },
            // The marked range no longer spans whole rows/columns once the sheet changed size.
            kind: sameSize ? prev.kind : undefined,
          };
        });
        const maxStart = Math.max(0, m.total_rows - GRID_WINDOW_SIZE);
        const start = keepWindow ? Math.min(sliceStartRef.current, maxStart) : 0;
        sliceStartRef.current = start;
        const count = Math.min(m.total_rows - start, GRID_WINDOW_SIZE);
        const s = await api.getGridSlice(start, count, labelsFlag);
        if (myGen !== loadGenRef.current) return;
        setSlice(s);
        setDataRev((r) => r + 1);
      } catch (e) {
        if (myGen === loadGenRef.current) notify(String(e), true);
      }
    },
    [showLabels, notify]
  );

  useEffect(() => {
    refreshData(showLabels, false);
  }, [refreshData, showLabels]);

  // Keep the open column summary in step with the data
  useEffect(() => {
    if (!peek) return;
    const name = peek.name;
    api.getColumnPeek(name).then(
      (fresh) => setPeek((cur) => (cur?.name === name ? fresh : cur)),
      () => setPeek((cur) => (cur?.name === name ? null : cur))
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dataRev]);

  useEffect(() => {
    document.body.classList.toggle("dark", dark);
  }, [dark]);

  /** Shows a sheet that replaced the previous one, from its first cell. */
  const showNewSheet = useCallback(async () => {
    setPeek(null);
    setSelection({ anchor: { r: 0, c: 0 }, focus: { r: 0, c: 0 } });
    scrollRef.current?.scrollTo(0, 0);
    await refreshData(showLabels, false);
  }, [refreshData, showLabels]);

  const showOpened = useCallback(
    async (name: string, savedOutputs: OutputItem[] | null, notice?: string) => {
      const saved = savedOutputs && usableOutputs(savedOutputs);
      const projectOutputs = saved && saved.items;
      if (saved?.skipped) {
        notice = `${saved.skipped} saved ${saved.skipped === 1 ? "analysis was" : "analyses were"} damaged and left out: run ${saved.skipped === 1 ? "it" : "them"} again.`;
      }
      if (projectOutputs) setOutputs(projectOutputs);
      await showNewSheet();
      // Analyses made before this data file was opened may still be unsaved.
      if (projectOutputs || !hasOutputsRef.current) setIsDirty(false);
      setFileName(name);
      if (notice) notify(`Loaded ${name}. ${notice}`, false, 9000);
      else notify(projectOutputs ? `Loaded project ${name} (${projectOutputs.length} analyses)` : `Loaded ${name}`);
    },
    [showNewSheet, notify]
  );

  /** Desktop: load `path` here if this window is empty, otherwise in a window of its own. */
  const openPath = useCallback(
    async (path: string, sheet: string | null = null) => {
      const lower = path.toLowerCase();
      const name = path.split(/[\\/]/).pop() ?? path;
      if (lower.endsWith(".sigmarecipe")) {
        const recipe = await api.loadRecipePath(path);
        setDroppedRecipe(recipe);
        setRecipeOpen(true);
        notify(`Loaded recipe "${recipe.name}" (${recipe.steps.length} steps)`);
        return;
      }
      const isProject = lower.endsWith(".sigma") || lower.endsWith(".sigmastudio");
      const cur = await api.getDatasetMeta();
      if (openingRef.current || cur.total_rows > 0 || cur.total_cols > 0 || (isProject && hasOutputsRef.current)) {
        await api.openInNewWindow(path);
        notify(`Opening ${name} in a new window`);
        return;
      }
      openingRef.current = true;
      try {
        if (isProject) {
          const proj = await api.openSigmaProjectPath(path);
          await showOpened(name, proj.outputs ?? []);
        } else {
          if (!sheet && /\.xlsx?$/.test(lower)) {
            const sheets = await api.excelSheets(path);
            if (sheets.length > 1) {
              setSheetChoice({ path, fileName: name, sheets });
              return;
            }
            sheet = sheets[0]?.name ?? null;
          }
          const opened = await api.openDataFilePath(path, sheet);
          await showOpened(name, null, opened.notice);
        }
      } finally {
        openingRef.current = false;
      }
    },
    [showOpened, notify]
  );

  /** Browser version: one dataset per tab, so ask before replacing unsaved work. */
  const openBrowserFile = useCallback(
    async (file: File) => {
      const isRecipe = file.name.toLowerCase().endsWith(".sigmarecipe");
      if (
        !isRecipe &&
        isDirtyRef.current &&
        !window.confirm(`Open "${file.name}" and replace the unsaved data in this tab?`)
      ) {
        return;
      }
      const opened = await openBrowserFileObject(file);
      if (opened.kind === "recipe") {
        setDroppedRecipe(opened.recipe);
        setRecipeOpen(true);
        notify(`Loaded recipe "${opened.recipe.name}" (${opened.recipe.steps.length} steps)`);
      } else {
        const isProject = opened.kind === "project";
        await showOpened(
          file.name,
          isProject ? opened.project.outputs ?? [] : null,
          isProject ? undefined : opened.meta.notice
        );
      }
    },
    [showOpened, notify]
  );

  // File this window was started with (Open in new window, or "Open with" in the file manager)
  useEffect(() => {
    safeRun(async () => {
      const path = await api.takeStartupFile();
      if (path) await openPath(path);
    });
    // Only once, when the window starts.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Native Tauri window file Drag & Drop or Browser HTML5 Drag & Drop
  useEffect(() => {
    if (isTauriRuntime()) {
      let unlisten: (() => void) | null = null;
      getCurrentWebview()
        .onDragDropEvent(async (event) => {
          if (event.payload.type === "enter" || event.payload.type === "over") {
            setIsDraggingFile(true);
          } else if (event.payload.type === "leave") {
            setIsDraggingFile(false);
          } else if (event.payload.type === "drop") {
            setIsDraggingFile(false);
            const first = event.payload.paths?.[0];
            if (first) {
              try {
                await openPath(first);
              } catch (err) {
                notify(String(err), true);
              }
            }
          }
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
      return () => {
        if (unlisten) unlisten();
      };
    }

    const onDragOver = (e: DragEvent) => {
      e.preventDefault();
      setIsDraggingFile(true);
    };
    const onDragLeave = (e: DragEvent) => {
      if (e.relatedTarget === null) {
        setIsDraggingFile(false);
      }
    };
    const onDrop = async (e: DragEvent) => {
      e.preventDefault();
      setIsDraggingFile(false);
      const file = e.dataTransfer?.files?.[0];
      if (!file) return;
      try {
        await openBrowserFile(file);
      } catch (err) {
        notify(String(err), true);
      }
    };
    window.addEventListener("dragover", onDragOver);
    window.addEventListener("dragleave", onDragLeave);
    window.addEventListener("drop", onDrop);
    return () => {
      window.removeEventListener("dragover", onDragOver);
      window.removeEventListener("dragleave", onDragLeave);
      window.removeEventListener("drop", onDrop);
    };
  }, [openPath, openBrowserFile, notify]);

  const activeRows = meta?.total_rows ?? 0;
  const activeCols = meta?.total_cols ?? 0;
  const displayRows = Math.max(rowBlockFloor, activeRows + PASSIVE_BLOCK);
  const displayCols = Math.max(colBlockFloor, activeCols + 16);
  const rowVirtualizer = useVirtualizer({
    count: displayRows,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 28,
    overscan: 12,
  });

  // Scroll-driven windowed IPC loading (supports 100k+ rows without freezing IPC)
  const virtualItems = rowVirtualizer.getVirtualItems();
  const firstVis = virtualItems[0]?.index ?? 0;
  const lastVis = virtualItems[virtualItems.length - 1]?.index ?? 0;

  useEffect(() => {
    if (!meta || !slice || meta.total_rows <= GRID_WINDOW_SIZE) return;
    const winStart = slice.row_start;
    const winEnd = slice.row_start + slice.rows.length;
    const nearTop = firstVis < winStart + GRID_WINDOW_BUFFER && winStart > 0;
    const nearBottom = lastVis > winEnd - GRID_WINDOW_BUFFER && winEnd < meta.total_rows;
    if (!nearTop && !nearBottom) return;

    const nextStart = Math.max(0, Math.min(meta.total_rows - GRID_WINDOW_SIZE, firstVis - GRID_WINDOW_BUFFER));
    if (fetchingWindowRef.current) {
      pendingWindowStartRef.current = nextStart;
      return;
    }

    const total = meta.total_rows;
    const fetchWindow = (start: number) => {
      fetchingWindowRef.current = true;
      sliceStartRef.current = start;
      api
        .getGridSlice(start, Math.min(GRID_WINDOW_SIZE, total - start), showLabels)
        .then((s) => setSlice(s))
        .catch((e) => notify(String(e), true))
        .finally(() => {
          const queued = pendingWindowStartRef.current;
          pendingWindowStartRef.current = null;
          if (queued !== null && queued !== start) {
            fetchWindow(queued);
          } else {
            fetchingWindowRef.current = false;
          }
        });
    };

    fetchWindow(nextStart);
  }, [firstVis, lastVis, meta, slice, showLabels, notify]);

  /** Copies cells as plain text, and as real numbers for Excel. */
  const copyCells = useCallback(
    async (r1: number, c1: number, r2: number, c2: number) => {
      const tsv = await api.copyRangeTsv(r1, c1, r2, c2, showLabels);
      const cols = Array.from({ length: Math.abs(c2 - c1) + 1 }, (_, i) => meta?.variables[Math.min(c1, c2) + i]);
      await putOnClipboard(tsv, sheetTable(tsv, cols.map((v) => v?.var_type === "Numeric")));
      rememberCopy(tsv);
    },
    [showLabels, meta]
  );

  const getRowAt = useCallback(
    (absRow: number) => {
      if (!slice) return null;
      const local = absRow - slice.row_start;
      if (local < 0 || local >= slice.rows.length) return null;
      return slice.rows[local];
    },
    [slice]
  );

  /** Clear by what is selected: whole rows/columns are removed, loose cells are emptied. */
  const clearSelected = useCallback(
    async (r1: number, c1: number, r2: number, c2: number) => {
      // Whole columns can be cleared even while the sheet has no rows yet, and the reverse.
      const kind = selection.kind ?? "cells";
      const rowsHit = r1 < activeRows || kind === "cols" || kind === "all";
      const colsHit = c1 < activeCols || kind === "rows";
      if (!rowsHit || !colsHit) return;
      const before = await api.getDatasetMeta();
      const after = await api.clearSelection(r1, c1, r2, c2, kind);
      await refreshData();
      setIsDirty(true);
      const rows = before.total_rows - after.total_rows;
      const cols = before.total_cols - after.total_cols;
      if (kind === "all") {
        notify("Cleared the whole sheet · Ctrl+Z to undo");
      } else if (cols > 0) {
        notify(`Cleared ${cols} variable${cols === 1 ? "" : "s"} · Ctrl+Z to undo`);
      } else if (rows > 0) {
        notify(`Cleared ${rows} row${rows === 1 ? "" : "s"} · Ctrl+Z to undo`);
      }
    },
    [selection.kind, activeRows, activeCols, refreshData, notify]
  );

  // Global keyboard shortcuts: Ctrl+K, Ctrl+H, Ctrl+Z/Y, and spreadsheet navigation in Data View
  useEffect(() => {
    const onKeyDown = async (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const keyLower = e.key.toLowerCase();

      if (e.key === "Escape") {
        if (confirmReq) { setConfirmReq(null); return; }
        if (sheetChoice) { setSheetChoice(null); return; }
        if (openMenu) { setOpenMenu(null); return; }
        if (paletteOpen) { setPaletteOpen(false); return; }
        if (wizardOpen) { setWizardOpen(false); return; }
        if (plotStudioTarget) { setPlotStudioTarget(null); return; }
        if (recipeOpen) { setRecipeOpen(false); setDroppedRecipe(null); return; }
        if (syntaxOpen) { setSyntaxOpen(false); return; }
        if (aboutOpen) { setAboutOpen(false); return; }
        if (addVarModal) { setAddVarModal(null); return; }
        if (closeConfirmOpen) { setCloseConfirmOpen(false); return; }
        if (dialog) { setDialog(null); return; }
      }
      if (updaterOpen || closeConfirmOpen || confirmReq || sheetChoice) return;
      if (mod && keyLower === "k") {
        if (dialog || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || addVarModal) return;
        e.preventDefault();
        setOpenMenu(null);
        setPaletteOpen((p) => !p);
        return;
      }
      if (mod && keyLower === "h") {
        if (paletteOpen || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || addVarModal) return;
        e.preventDefault();
        setOpenMenu(null);
        setDialog("t_find_replace");
        return;
      }

      const targetEl = e.target as HTMLElement | null;
      const tag = targetEl?.tagName?.toLowerCase();
      const inInput = tag === "input" || tag === "textarea" || tag === "select";
      // A button reached with the keyboard keeps its own keys. After a mouse click on one, Enter belongs
      // to the sheet: pressing it must not undo or run something a second time.
      if (focusFromKeysRef.current && targetEl?.closest?.("button, a, summary") && ["Enter", " ", "Tab"].includes(e.key)) return;
      if (inInput || openMenu || dialog || paletteOpen || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || updaterOpen || addVarModal) return;

      // Global Undo / Redo
      if (mod && keyLower === "z" && !e.shiftKey) {
        if (meta?.can_undo) {
          e.preventDefault();
          await safeRun(async () => {
            await api.undo();
            await refreshData();
            setIsDirty(true);
            notify("Undone");
          });
        }
        return;
      }
      if (mod && (keyLower === "y" || (keyLower === "z" && e.shiftKey))) {
        if (meta?.can_redo) {
          e.preventDefault();
          await safeRun(async () => {
            await api.redo();
            await refreshData();
            setIsDirty(true);
            notify("Redone");
          });
        }
        return;
      }

      // Data View / Split View spreadsheet keyboard navigation & multi-cell selection
      if ((view !== "data" && view !== "split") || editing || !meta) return;
      const inOutput =
        Boolean(targetEl?.closest?.(".output-layout")) ||
        Boolean((document.activeElement as HTMLElement | null)?.closest?.(".output-layout"));
      const winSel = window.getSelection();
      const hasTextSelection = Boolean(winSel && !winSel.isCollapsed && winSel.toString().length > 0);
      const selAnchor = winSel?.anchorNode ?? null;
      const selInOutput = Boolean(
        selAnchor &&
          (selAnchor.nodeType === Node.ELEMENT_NODE
            ? (selAnchor as HTMLElement).closest?.(".output-layout")
            : selAnchor.parentElement?.closest?.(".output-layout"))
      );
      if (inOutput || selInOutput) return;
      const maxR = Math.max(0, displayRows - 1);
      const maxC = Math.max(0, displayCols - 1);

      const moveFocusOrCollapse = (nr: number, nc: number, extend: boolean) => {
        if (nr >= displayRows - 5) {
          setRowBlockFloor((f) => Math.max(f, nr + PASSIVE_BLOCK));
        }
        if (nc >= displayCols - 3) {
          setColBlockFloor((f) => Math.max(f, nc + PASSIVE_BLOCK));
        }
        const cr = Math.max(0, nr);
        const cc = Math.max(0, nc);
        setSelection((prev) =>
          extend ? { anchor: prev.anchor, focus: { r: cr, c: cc } } : { anchor: { r: cr, c: cc }, focus: { r: cr, c: cc } }
        );
        rowVirtualizer.scrollToIndex(cr, { align: "auto" });
      };

      if (mod && keyLower === "a") {
        e.preventDefault();
        const selMaxR = activeRows > 0 ? activeRows - 1 : maxR;
        const selMaxC = activeCols > 0 ? activeCols - 1 : maxC;
        setSelection({ anchor: { r: 0, c: 0 }, focus: { r: selMaxR, c: selMaxC }, kind: "all" });
        return;
      }

      if (mod && keyLower === "x") {
        if (hasTextSelection) return;
        e.preventDefault();
        const b = selectionBounds(selection);
        await safeRun(async () => {
          await copyCells(b.r1, b.c1, b.r2, b.c2);
          if (b.r1 < activeRows && b.c1 < activeCols) {
            await api.clearRange(b.r1, b.c1, b.r2, b.c2);
            await refreshData();
            setIsDirty(true);
          }
          notify(b.isSingle ? `Cut R${b.r1 + 1}C${b.c1 + 1}` : `Cut ${b.rows}×${b.cols} cells`);
        });
        return;
      }

      if (mod && keyLower === "c") {
        if (hasTextSelection) return;
        e.preventDefault();
        const b = selectionBounds(selection);
        await safeRun(async () => {
          await copyCells(b.r1, b.c1, b.r2, b.c2);
          notify(b.isSingle ? `Copied R${b.r1 + 1}C${b.c1 + 1}` : `Copied ${b.rows}×${b.cols} cells`);
        });
        return;
      }

      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        const dr = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
        const dc = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
        if (mod) {
          const cur = selection.focus;
          await safeRun(async () => {
            const [er, ec] = await api.findEdgeCell(cur.r, cur.c, dr, dc);
            moveFocusOrCollapse(er, ec, e.shiftKey);
          });
        } else {
          moveFocusOrCollapse(selection.focus.r + dr, selection.focus.c + dc, e.shiftKey);
        }
        return;
      }
      if (e.key === "Tab") {
        e.preventDefault();
        moveFocusOrCollapse(selection.anchor.r, selection.anchor.c + (e.shiftKey ? -1 : 1), false);
        return;
      }
      if (e.key === "Enter" || e.key === "F2") {
        e.preventDefault();
        const loadedRow = getRowAt(selection.anchor.r);
        const curRaw = loadedRow?.[selection.anchor.c]?.raw ?? "";
        setEditing({ r: selection.anchor.r, c: selection.anchor.c, val: curRaw, selectAll: true });
        return;
      }
      if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        // Holding the key down must not keep removing the rows that move up.
        if (e.repeat) return;
        const b = selectionBounds(selection);
        await safeRun(() => clearSelected(b.r1, b.c1, b.r2, b.c2));
        return;
      }
      // AltGr characters such as @ or € arrive as Ctrl+Alt
      const altGr = e.getModifierState("AltGraph") || (e.ctrlKey && e.altKey && !/[a-z0-9]/i.test(e.key));
      if ((altGr || (!mod && !e.altKey)) && e.key.length === 1) {
        e.preventDefault();
        setEditing({ r: selection.anchor.r, c: selection.anchor.c, val: e.key });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [view, openMenu, dialog, paletteOpen, wizardOpen, plotStudioTarget, recipeOpen, syntaxOpen, aboutOpen, updaterOpen, closeConfirmOpen, confirmReq, sheetChoice, addVarModal, editing, selection, copyCells, getRowAt, meta, activeRows, activeCols, displayRows, displayCols, refreshData, clearSelected, notify, safeRun, rowVirtualizer]);

  const pasteBlock = useCallback(
    async (r: number, c: number, text: string, filled?: string) => {
      const pasted = await api.pasteTsv(r, c, text);
      await refreshData();
      setIsDirty(true);
      notify(filled ?? pasteMessage(meta, pasted, r, c));
    },
    [meta, refreshData, notify]
  );

  const pasteIntoSelection = useCallback(
    (text: string) =>
      safeRun(async () => {
        const b = selectionBounds(selection);
        const block = fillSelection(text, b.rows, b.cols, (selection.kind ?? "cells") !== "cells");
        await pasteBlock(b.r1, b.c1, block, block === text ? undefined : "Filled the selected cells");
      }),
    [selection, pasteBlock, safeRun]
  );

  // Multi-cell Ctrl+V paste in Data View / Split View
  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      if ((view !== "data" && view !== "split") || openMenu || dialog || paletteOpen || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || updaterOpen || closeConfirmOpen || confirmReq || sheetChoice || addVarModal || editing) return;
      const targetEl = e.target as HTMLElement | null;
      const tag = targetEl?.tagName?.toLowerCase();
      if (tag === "input" || tag === "textarea" || tag === "select" || targetEl?.closest?.(".output-layout")) return;
      const text = e.clipboardData?.getData("text/plain");
      if (!text) return;
      e.preventDefault();
      await pasteIntoSelection(text);
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [view, openMenu, dialog, paletteOpen, wizardOpen, plotStudioTarget, recipeOpen, syntaxOpen, aboutOpen, updaterOpen, closeConfirmOpen, confirmReq, sheetChoice, addVarModal, editing, pasteIntoSelection]);

  const allVars = meta?.variables ?? [];
  const openDialog = (kind: DialogKind) => {
    setOpenMenu(null);
    setDialog(kind);
  };

  const handlePeekColumn = async (colName: string) => {
    if (peek?.name === colName) {
      setPeek(null);
      return;
    }
    try {
      const p = await api.getColumnPeek(colName);
      setPeek(p);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handleAnalysisResult = async (res: AnalysisResult, request: Record<string, unknown>) => {
    const item: OutputItem = {
      id: `out_${Date.now()}`,
      time: new Date().toLocaleTimeString(),
      result: res,
      request,
    };
    setOutputs((prev) => [item, ...prev]);
    setIsDirty(true);
    if (res.save_columns && res.save_columns.length > 0) {
      await refreshData();
      notify(`Saved ${res.save_columns.map((c) => c[0]).join(", ")} to Data View`);
    }
    if (view !== "split") setView("output");
  };

  const rerunOutput = async (item: OutputItem) => {
    if (!item.request) return;
    try {
      const fresh = await api.runAnalysis(item.request);
      setOutputs((prev) =>
        prev.map((o) =>
          o.id === item.id ? { ...o, result: fresh, time: new Date().toLocaleTimeString() } : o
        )
      );
      if (fresh.save_columns && fresh.save_columns.length > 0) {
        await refreshData();
      }
      notify(`Re-ran "${fresh.title}" on latest data`);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const rerunAllOutputs = async () => {
    const targets = outputs.filter((o) => o.request);
    if (targets.length === 0) {
      notify("No re-runnable analyses in Output Viewer", true);
      return;
    }
    let okCount = 0;
    let errCount = 0;
    let anySaved = false;
    const updatedMap = new Map<string, OutputItem>();
    for (const item of targets) {
      try {
        const fresh = await api.runAnalysis(item.request!);
        if (fresh.save_columns && fresh.save_columns.length > 0) anySaved = true;
        updatedMap.set(item.id, { ...item, result: fresh, time: new Date().toLocaleTimeString() });
        okCount++;
      } catch {
        errCount++;
      }
    }
    setOutputs((prev) => prev.map((o) => updatedMap.get(o.id) ?? o));
    if (anySaved) await refreshData();
    if (errCount === 0) {
      notify(`Re-ran all ${okCount} analyses on latest data`);
    } else {
      notify(`Re-ran ${okCount} analyses (${errCount} skipped due to data changes)`, true);
    }
  };

  /** The sheet is about to be replaced: ask first when something here is not saved. */
  const beforeReplacing = (what: string, go: () => void) => {
    if (!isDirty) {
      go();
      return;
    }
    setConfirmReq({
      title: "Unsaved Changes",
      text: `This window has unsaved work. ${what} replaces the data on screen; analyses stay in the Output Viewer.`,
      action: "Replace Data",
      onConfirm: go,
    });
  };

  const handleLoadSample = (preset: "insurance" | "qc" | "clinical", label: string) => {
    setOpenMenu(null);
    beforeReplacing(label, () => loadSample(preset, label));
  };

  const loadSample = (preset: "insurance" | "qc" | "clinical", label: string) => {
    if (isWebDemo && wasmLoad.status === "loading") {
      setQueuedSampleLabel(label);
      notify(`Queued ${label} — will load once WASM engine finishes...`);
    }
    loadGenRef.current++;
    safeRun(async () => {
      try {
        await api.loadSample(preset);
        await showNewSheet();
        markDataReplaced();
        setFileName(label);
        notify(`Loaded ${label}`);
      } finally {
        setQueuedSampleLabel(null);
      }
    });
  };

  /** A new sheet replaced the data, but analyses still in the Output Viewer may be unsaved. */
  const markDataReplaced = () => {
    if (outputs.length === 0) setIsDirty(false);
  };

  const exportData = (ext: "sav" | "xlsx" | "csv") =>
    safeRun(async () => {
      const m = await api.saveFileDialog(ext);
      if (!m) return;
      // A data file has no room for analyses, so they still count as unsaved.
      if (isDirty && outputs.length > 0) {
        notify(`${m}. Your outputs are not in this file: use Save Project to keep them.`, false, 7000);
      } else {
        setIsDirty(false);
        notify(m);
      }
    });

  const handleOpenAnyFile = () =>
    safeRun(async () => {
      const picked = await api.pickOpenFile();
      if (!picked) return;
      await (typeof picked === "string" ? openPath(picked) : openBrowserFile(picked));
    });

  const commitEdit = async (moveDr = 0, moveDc = 0) => {
    if (!editing) return;
    const { r, c, val } = editing;
    setEditing(null);
    const isPassive = r >= activeRows || c >= activeCols;
    const prevRaw = isPassive ? "" : (getRowAt(r)?.[c]?.raw ?? "");
    const isNoop = (isPassive && val.trim() === "") || (!isPassive && val === prevRaw);
    try {
      if (!isNoop) {
        await api.setCell(r, c, val);
        await refreshData();
        setIsDirty(true);
      }
      if (moveDr !== 0 || moveDc !== 0) {
        const nr = Math.max(0, r + moveDr);
        const nc = Math.max(0, c + moveDc);
        if (nr >= displayRows - 5) {
          setRowBlockFloor((f) => Math.max(f, nr + PASSIVE_BLOCK));
        }
        if (nc >= displayCols - 3) {
          setColBlockFloor((f) => Math.max(f, nc + PASSIVE_BLOCK));
        }
        setSelectedCell({ r: nr, c: nc });
        rowVirtualizer.scrollToIndex(nr, { align: "auto" });
      }
    } catch (e) {
      notify(String(e), true);
    }
  };

  const copyText = (text: string, label: string) => {
    navigator.clipboard.writeText(text).then(() => notify(`${label} copied`));
  };

  const copyTableTsv = (headers: string[], rows: (string | number | null)[][]) =>
    safeRun(async () => {
      const { text, html } = resultTable(headers, rows);
      await putOnClipboard(text, html);
      notify("Table copied for Word and Excel");
    });

  const exportMarkdown = (item: OutputItem) => {
    const escMd = (v: string | number | null | undefined) =>
      String(v ?? "").replace(/\|/g, "\\|").replace(/\r?\n/g, " ");
    const r = item.result;
    const lines = [`# ${r.title}`, "", `> ${r.decision}`, ""];
    if (r.sample_note) lines.push(`*${r.sample_note}*`, "");
    if (r.apa) lines.push(`**APA 7:** ${r.apa}`, "");
    for (const t of r.tables) {
      lines.push(
        `## ${t.caption}`,
        "",
        `| ${t.headers.map(escMd).join(" | ")} |`,
        `| ${t.headers.map(() => "---").join(" | ")} |`
      );
      for (const row of t.rows) lines.push(`| ${row.map(escMd).join(" | ")} |`);
      lines.push("");
    }
    if (r.r_code) lines.push("## Equivalent R Code", "", "```r", r.r_code, "```", "");
    if (r.spss_syntax) lines.push("## Equivalent Command Syntax", "", "```", r.spss_syntax, "```", "");
    const blob = new Blob([lines.join("\n")], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${item.id}.md`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const exportReport = async (items: AnalysisResult[], ext: "docx" | "html") => {
    try {
      const msg = await api.exportReportDialog(items, ext);
      if (msg) notify(msg);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const selBounds = selectionBounds(selection);

  const handleCutRange = (r1: number, c1: number, r2: number, c2: number) =>
    safeRun(async () => {
      await copyCells(r1, c1, r2, c2);
      if (r1 < activeRows && c1 < activeCols) {
        await api.clearRange(r1, c1, r2, c2);
        await refreshData();
        setIsDirty(true);
      }
      notify("Cut selection to clipboard");
    });

  const handleCopyRange = (r1: number, c1: number, r2: number, c2: number) =>
    safeRun(async () => {
      await copyCells(r1, c1, r2, c2);
      notify("Copied selection to clipboard");
    });

  const handlePasteMenu = () =>
    safeRun(async () => {
      const text = await navigator.clipboard.readText();
      if (text) await pasteIntoSelection(text);
    });

  const handlePasteText = (r: number, c: number, text: string) =>
    safeRun(() => pasteBlock(r, c, text));

  const handleClearRange = (r1: number, c1: number, r2: number, c2: number) => {
    return safeRun(() => clearSelected(r1, c1, r2, c2));
  };

  const handleInsertRowAt = (r: number) => {
    if (r >= activeRows || activeCols === 0) return;
    return safeRun(async () => {
      await api.insertRow(r);
      await refreshData();
      setIsDirty(true);
      notify(`Inserted case at row ${r + 1}`);
    });
  };

  const handleInsertColumnAt = (c: number) =>
    safeRun(async () => {
      await api.insertColumn(c, null, false);
      await refreshData();
      setIsDirty(true);
      notify(`Inserted variable at column ${c + 1}`);
    });

  const renderDataPane = () => (
    <DataGridPane
      wasmLoad={wasmLoad}
      queuedSampleLabel={queuedSampleLabel}
      peek={peek}
      onClosePeek={() => setPeek(null)}
      onQuickAction={(k) => openDialog(k)}
      scrollRef={scrollRef}
      meta={meta}
      allVars={allVars}
      displayRows={displayRows}
      displayCols={displayCols}
      selection={selection}
      setSelection={setSelection}
      editing={editing}
      setEditing={setEditing}
      commitEdit={commitEdit}
      totalSize={rowVirtualizer.getTotalSize()}
      virtualItems={virtualItems}
      getRowAt={getRowAt}
      dragModeRef={dragModeRef}
      headerDraggedRef={headerDraggedRef}
      onPeekColumn={handlePeekColumn}
      onCutRange={handleCutRange}
      onCopyRange={handleCopyRange}
      onPasteMenu={handlePasteMenu}
      onPasteText={handlePasteText}
      onClearRange={handleClearRange}
      onInsertRowAt={handleInsertRowAt}
      onInsertColumnAt={handleInsertColumnAt}
    />
  );

  const renderOutputPane = (compact = false) => (
    <OutputViewerPane
      compact={compact}
      outputs={outputs}
      dark={dark}
      showHints={showHints}
      defaultAlpha={defaultAlpha}
      isWebDemo={isWebDemo}
      onClearOutputs={() => {
        if (outputs.length === 0) return;
        setConfirmReq({
          title: "Clear All Outputs",
          text: `This removes ${outputs.length === 1 ? "the 1 analysis" : `all ${outputs.length} analyses`} in the Output Viewer. It cannot be undone.`,
          action: "Clear Outputs",
          onConfirm: () => setOutputs([]),
        });
      }}
      onRerunAll={rerunAllOutputs}
      onRerunOne={rerunOutput}
      onRemoveOutput={(id) => setOutputs((p) => p.filter((x) => x.id !== id))}
      onExportReport={exportReport}
      onExportMarkdown={exportMarkdown}
      onCopyText={copyText}
      onCopyTableTsv={copyTableTsv}
      onOpenWizard={() => setWizardOpen(true)}
      onOpenDialog={(k) => openDialog(k)}
      onOpenPlotStudio={(outputId, chartIdx) => setPlotStudioTarget({ outputId, chartIdx })}
      onSaveChartPng={(ch) =>
        safeRun(async () => {
          const msg = await api.saveChartPngDialog(ch);
          if (msg) notify(msg);
        })
      }
      onSaveChartSvg={(ch) =>
        safeRun(async () => {
          const msg = await api.saveChartSvgDialog(ch);
          if (msg) notify(msg);
        })
      }
      onRunGuardRequest={(req, label) => {
        safeRun(async () => {
          const res = await api.runAnalysis(req);
          handleAnalysisResult(res, req);
          notify(`Ran alternative: ${label}`);
        });
      }}
    />
  );

  return (
    <div className="app-frame" onClick={() => openMenu && setOpenMenu(null)}>
      <nav className="left-rail" aria-label="Workspace Navigation">
        <div className="rail-group">
          <div className="rail-logo" title="SigmaStudio">
            <SigmaLogo size={32} />
          </div>
          <button
            className={`rail-btn ${view === "data" ? "active" : ""}`}
            aria-label="Data View"
            aria-current={view === "data" ? "page" : undefined}
            onClick={() => setView("data")}
            title="Data View"
          >
            <Table2 size={18} strokeWidth={1.7} />
          </button>
          <button
            className={`rail-btn ${view === "variable" ? "active" : ""}`}
            aria-label="Variable View"
            aria-current={view === "variable" ? "page" : undefined}
            onClick={() => setView("variable")}
            title="Variable View (1 ⇄ A Metadata)"
          >
            <SlidersHorizontal size={18} strokeWidth={1.7} />
          </button>
          <button
            className={`rail-btn ${view === "split" ? "active" : ""}`}
            aria-label="Split View"
            aria-current={view === "split" ? "page" : undefined}
            onClick={() => setView("split")}
            title="Split View (Data ⇄ Output Side-by-Side)"
          >
            <Columns2 size={18} strokeWidth={1.7} />
          </button>
          <button
            className={`rail-btn ${view === "output" ? "active" : ""}`}
            aria-label="Output Viewer"
            aria-current={view === "output" ? "page" : undefined}
            onClick={() => setView("output")}
            title="Output Viewer"
          >
            <BarChart3 size={18} strokeWidth={1.7} />
            {outputs.length > 0 && <span className="rail-badge">{outputs.length}</span>}
          </button>
        </div>

        <div className="rail-group">
          <button className="rail-btn" aria-label="Which Test Wizard" onClick={() => setWizardOpen(true)} title="Which Test Should I Use? (Study Guide)">
            <Compass size={18} strokeWidth={1.7} />
          </button>
          <button
            className={`rail-btn ${showHints ? "active" : ""}`}
            aria-label="Toggle Study Hints"
            aria-pressed={showHints}
            onClick={() => {
              const next = !showHints;
              setShowHints(next);
              notify(next ? "Study Hints ON (menu hints & assumption badges)" : "Study Hints OFF (clean pro mode)");
            }}
            title={showHints ? "Study Hints: ON (Click to hide)" : "Study Hints: OFF (Click to show)"}
          >
            <Lightbulb size={18} strokeWidth={1.7} />
          </button>
          <div className="rail-sep" />
          <button
            className="rail-btn"
            aria-label={dark ? "Switch to Light Theme" : "Switch to Dark Theme"}
            onClick={() => setDark(!dark)}
            title={dark ? "Switch to Light Graphite Cobalt" : "Switch to Dark Graphite Cobalt"}
          >
            {dark ? <Sun size={18} strokeWidth={1.7} /> : <Moon size={18} strokeWidth={1.7} />}
          </button>
          <button className="rail-btn" aria-label="About SigmaStudio" onClick={() => setAboutOpen(true)} title="About SigmaStudio & Legal Notice">
            <Info size={18} strokeWidth={1.7} />
          </button>
        </div>
      </nav>

      <div className="app-shell">
        <MenuBar
          openMenu={openMenu}
          setOpenMenu={setOpenMenu}
          showHints={showHints}
          isWebDemo={isWebDemo}
          onNewWindow={() => safeRun(() => api.openInNewWindow())}
          onNewBlank={() =>
            beforeReplacing("A blank sheet", () =>
              safeRun(async () => {
                await api.newBlank();
                await showNewSheet();
                markDataReplaced();
                setFileName(null);
                notify("Created blank dataset");
              })
            )
          }
          onOpenFile={handleOpenAnyFile}
          onLoadSample={handleLoadSample}
          onExportData={exportData}
          onSaveProject={() =>
            safeRun(async () => {
              const m = await api.saveProjectDialog(outputs);
              if (m) {
                setIsDirty(false);
                notify(m);
              }
            })
          }
          onOpenRecipe={() => {
            setDroppedRecipe(null);
            setRecipeOpen(true);
          }}
          onOpenSyntax={() => setSyntaxOpen(true)}
          onOpenUpdater={() => setUpdaterOpen(true)}
          onOpenAbout={() => setAboutOpen(true)}
          onCleanEmptyRows={() =>
            safeRun(async () => {
              const r = await api.runTransform({ kind: "CleanEmptyRows" });
              await refreshData();
              setIsDirty(true);
              notify(r.message);
            })
          }
          onAddRows={() =>
            safeRun(async () => {
              await api.addRows(10);
              await refreshData();
              setIsDirty(true);
              notify("Added 10 rows");
            })
          }
          onOpenAddVar={(isText) => setAddVarModal({ isText, name: "" })}
          onOpenDialog={openDialog}
          onOpenPalette={() => setPaletteOpen(true)}
        />

        <Toolbar
          meta={meta}
          showLabels={showLabels}
          view={view}
          hasRerunnableOutputs={outputs.some((o) => o.request)}
          onOpenFile={handleOpenAnyFile}
          onExportData={exportData}
          onUndo={() =>
            safeRun(async () => {
              await api.undo();
              await refreshData();
              setIsDirty(true);
            })
          }
          onRedo={() =>
            safeRun(async () => {
              await api.redo();
              await refreshData();
              setIsDirty(true);
            })
          }
          onToggleLabels={() => {
            const next = !showLabels;
            setShowLabels(next);
            refreshData(next);
          }}
          onClearSplit={() =>
            safeRun(async () => {
              await api.setSplitFile(null);
              await refreshData();
              notify("Split File cleared");
            })
          }
          onClearFilter={() =>
            safeRun(async () => {
              await api.setSelectCases(null, null, null);
              await refreshData();
              notify("Filter cleared");
            })
          }
          onOpenWizard={() => setWizardOpen(true)}
          onOpenDialog={openDialog}
          onRerunAll={rerunAllOutputs}
          onOpenRecipes={() => {
            setDroppedRecipe(null);
            setRecipeOpen(true);
          }}
          onOpenSyntax={() => setSyntaxOpen(true)}
          onToggleSplitView={() => setView(view === "split" ? "data" : "split")}
        />

        <main className="workspace">
          {view === "data" && renderDataPane()}

          {view === "split" && (
            <div className="split-container">
              <div className="split-pane">{renderDataPane()}</div>
              <div className="split-pane">{renderOutputPane(true)}</div>
            </div>
          )}

          {view === "variable" && (
            <VariableViewPane
              allVars={allVars}
              onUpdateVariable={(idx, updated) =>
                safeRun(async () => {
                  await api.updateVariable(idx, updated);
                  await refreshData();
                  setIsDirty(true);
                })
              }
              onOpenValueLabels={(idx) => {
                setVlIdx(idx);
                setDialog("value_labels");
              }}
              onDeleteColumn={(idx, name) =>
                safeRun(async () => {
                  await api.deleteColumn(idx);
                  await refreshData();
                  setIsDirty(true);
                  notify(`Deleted variable '${name}'`);
                })
              }
              onInsertVariableAt={handleInsertColumnAt}
              onNotify={notify}
            />
          )}

          {view === "output" && renderOutputPane(false)}
        </main>

        <footer className="status-bar">
          <div className="status-group">
            <span>Drag or Shift+Arrows to select · Ctrl+Arrows jump · Ctrl+C/V · Delete clears · Ctrl+Z/Y</span>
          </div>
          <div className="status-group">
            {isDirty && <span style={{ color: "var(--warn-fg)", fontWeight: 600 }}>• Unsaved</span>}
            <span className="status-mono">
              {selBounds.isSingle
                ? `R${selBounds.r1 + 1}C${selBounds.c1 + 1}`
                : `R${selBounds.r1 + 1}C${selBounds.c1 + 1}:R${selBounds.r2 + 1}C${selBounds.c2 + 1} (${selBounds.rows}R × ${selBounds.cols}C)`}
            </span>
            <button
              className="tb-btn ghost"
              style={{ height: 20, padding: "0 4px", fontSize: 11 }}
              onClick={() => setAboutOpen(true)}
              title="About SigmaStudio"
            >
              SigmaStudio v0.3.6
            </button>
            <span className="status-mono">
              {meta
                ? meta.active_filter_label
                  ? `${meta.active_rows}/${meta.total_rows} Rows × ${meta.total_cols} Vars`
                  : `${meta.total_rows} Rows × ${meta.total_cols} Vars`
                : "Loading..."}
            </span>
          </div>
        </footer>
      </div>

      {isDraggingFile && (
        <div className="drop-overlay">
          <div className="drop-box">
            <Upload size={34} strokeWidth={1.6} color="var(--primary)" />
            <h3 style={{ margin: "10px 0 4px" }}>Drop Dataset or Recipe to Open</h3>
            <p style={{ margin: 0, color: "var(--text-muted)" }}>
              {isWebDemo
                ? "Supports .sigma, .sigmarecipe, .sav, .csv, and .sigmastudio (client-side WASM)"
                : "Supports .sigma, .sigmarecipe, .sav, .xlsx, .csv, and .sigmastudio"}
            </p>
          </div>
        </div>
      )}

      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} onSelect={(k) => openDialog(k)} />

      <WhichTestWizard open={wizardOpen} onClose={() => setWizardOpen(false)} onPick={(k) => openDialog(k)} />

      <PlotStudioModal
        spec={
          plotStudioTarget
            ? outputs.find((o) => o.id === plotStudioTarget.outputId)?.result.charts[plotStudioTarget.chartIdx] ?? null
            : null
        }
        dark={dark}
        onClose={() => setPlotStudioTarget(null)}
        onApply={(updatedStyle: PlotStyle) => {
          if (!plotStudioTarget) return;
          const { outputId, chartIdx } = plotStudioTarget;
          setOutputs((prev) =>
            prev.map((o) => {
              if (o.id !== outputId) return o;
              const nextCharts = o.result.charts.map((c, idx) =>
                idx === chartIdx
                  ? {
                      ...c,
                      title: updatedStyle.title?.trim() || c.title,
                      style: updatedStyle,
                    }
                  : c
              );
              return { ...o, result: { ...o.result, charts: nextCharts } };
            })
          );
          setIsDirty(true);
          notify("Plot Studio style applied (saved in report & .sigma exports)");
        }}
        notify={notify}
      />

      <RecipeModal
        open={recipeOpen}
        initialRecipe={droppedRecipe}
        outputs={outputs}
        onClose={() => {
          setRecipeOpen(false);
          setDroppedRecipe(null);
        }}
        onApplied={async (dto: ApplyRecipeDto, replaceOutputs: boolean) => {
          const baseStamp = Date.now();
          const nowStr = new Date().toLocaleTimeString();
          const newItems: OutputItem[] = dto.report.outputs.map((entry, idx) => {
            const styledCharts = (entry.result.charts ?? []).map((ch, ci) => {
              const savedStyle = entry.chart_styles?.[ci];
              if (!savedStyle) return ch;
              return {
                ...ch,
                title: savedStyle.title?.trim() || ch.title,
                style: savedStyle,
              };
            });
            return {
              id: `out_${baseStamp}_${idx}`,
              time: nowStr,
              request: entry.request,
              result: {
                ...entry.result,
                charts: styledCharts,
              },
            };
          });
          const chronologicalNewestFirst = [...newItems].reverse();
          setOutputs((prev) =>
            replaceOutputs ? chronologicalNewestFirst : [...chronologicalNewestFirst, ...prev]
          );
          setPeek(null);
          await refreshData(showLabels, false);
          setIsDirty(true);
          if (newItems.length > 0 && view === "data") {
            setView("output");
          }
          notify(
            `Applied recipe "${dto.report.recipe_name}" (${dto.report.succeeded_steps}/${dto.report.total_steps} steps ok, ${newItems.length} output(s))`
          );
        }}
        notify={notify}
      />

      <SyntaxModal
        open={syntaxOpen}
        onClose={() => setSyntaxOpen(false)}
        onExecuted={async (dto: ApplyRecipeDto, replaceOutputs: boolean) => {
          const baseStamp = Date.now();
          const nowStr = new Date().toLocaleTimeString();
          const newItems: OutputItem[] = dto.report.outputs.map((entry, idx) => ({
            id: `out_${baseStamp}_${idx}`,
            time: nowStr,
            request: entry.request,
            result: entry.result,
          }));
          const chronologicalNewestFirst = [...newItems].reverse();
          setOutputs((prev) =>
            replaceOutputs ? chronologicalNewestFirst : [...chronologicalNewestFirst, ...prev]
          );
          setPeek(null);
          await refreshData(showLabels, false);
          setIsDirty(true);
          if (newItems.length > 0 && view === "data") {
            setView("output");
          }
          notify(
            `Syntax finished (${dto.report.succeeded_steps}/${dto.report.total_steps} steps ok, ${newItems.length} output(s))`
          );
        }}
        notify={notify}
      />

      <AnalysisDialogModal
        dialog={dialog}
        defaultAlpha={defaultAlpha}
        showHints={showHints}
        meta={meta}
        allVars={allVars}
        vlIdx={vlIdx}
        onClose={() => setDialog(null)}
        onAlphaChange={setDefaultAlpha}
        onResult={handleAnalysisResult}
        onTransformed={async (msg) => {
          setPeek(null);
          await refreshData();
          setIsDirty(true);
          notify(msg);
        }}
        onSavedLabels={async (idx, updated: VariableMeta) => {
          await safeRun(async () => {
            await api.updateVariable(idx, updated);
            await refreshData();
            setIsDirty(true);
            notify(`Saved value labels for ${updated.name}`);
          });
        }}
        notify={notify}
      />

      <AddVariableModal
        modal={addVarModal}
        onChange={(next) => setAddVarModal(next)}
        onClose={() => setAddVarModal(null)}
        onSubmit={(target) => {
          setAddVarModal(null);
          safeRun(async () => {
            await api.addColumn(target.name.trim(), target.isText);
            await refreshData();
            setIsDirty(true);
            notify(`Added variable '${target.name.trim()}'`);
          });
        }}
      />

      <AboutModal
        open={aboutOpen}
        isWebDemo={isWebDemo}
        version="0.3.6"
        onClose={() => setAboutOpen(false)}
        onOpenUpdater={() => {
          setAboutOpen(false);
          setUpdaterOpen(true);
        }}
      />

      {!isWebDemo && (
        <UpdaterModal
          open={updaterOpen}
          currentVersion="0.3.6"
          hasUnsavedWork={isDirty}
          onSaveFirst={async () => {
            try {
              const saved = await api.saveProjectDialog(outputs);
              if (saved) setIsDirty(false);
              return Boolean(saved);
            } catch (e) {
              notify(String(e), true);
              return false;
            }
          }}
          onClose={() => setUpdaterOpen(false)}
        />
      )}

      <ConfirmModal request={confirmReq} onClose={() => setConfirmReq(null)} />

      <SheetPickerModal
        choice={sheetChoice}
        onClose={() => setSheetChoice(null)}
        onPick={(choice, sheet) => {
          setSheetChoice(null);
          safeRun(() => openPath(choice.path, sheet));
        }}
      />

      <CloseConfirmModal
        open={closeConfirmOpen}
        onCancel={() => setCloseConfirmOpen(false)}
        onDiscard={async () => {
          allowCloseRef.current = true;
          setCloseConfirmOpen(false);
          await getCurrentWindow().destroy();
        }}
        onSaveAndClose={() =>
          safeRun(async () => {
            const saved = await api.saveProjectDialog(outputs);
            if (saved) {
              setIsDirty(false);
              allowCloseRef.current = true;
              setCloseConfirmOpen(false);
              await getCurrentWindow().destroy();
            }
          })
        }
      />

      {toast && <div role="status" aria-live="polite" className={`toast ${toast.err ? "err" : ""}`}>{toast.msg}</div>}
    </div>
  );
}

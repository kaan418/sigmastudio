import { useCallback, useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  BarChart3,
  Columns2,
  Compass,
  Copy,
  Download,
  FileSpreadsheet,
  FileText,
  Filter,
  FolderOpen,
  Info,
  Lightbulb,
  ListChecks,
  Moon,
  Palette,
  Printer,
  Redo2,
  RotateCw,
  Search,
  SlidersHorizontal,
  Split,
  Sun,
  Table2,
  Tag,
  Terminal,
  Trash2,
  Undo2,
  Upload,
  X,
} from "lucide-react";
import { api, isWebDemo, openBrowserFileObject } from "./api";
import { isTauriRuntime } from "./runtime";
import { AnalysisDialogModal, CommandPalette } from "./components/AnalysisDialogs";
import { EChartBox, PLOT_THEMES } from "./components/EChartBox";
import { PlotStudioModal } from "./components/PlotStudioModal";
import { RecipeModal } from "./components/RecipeModal";
import { SigmaLogo } from "./components/SigmaLogo";
import { SyntaxModal } from "./components/SyntaxModal";
import { AssumptionBadges, AssumptionGuardBanner, ColumnPeekBar, WhichTestWizard } from "./components/StudyTools";
import { UpdaterModal } from "./components/UpdaterModal";
import type {
  AnalysisResult,
  ApplyRecipeDto,
  ColumnPeek,
  DatasetMetaDto,
  DialogKind,
  GridSlice,
  Measure,
  OutputItem,
  PlotStyle,
  SigmaRecipe,
  VarType,
  VariableMeta,
} from "./types";

type ViewMode = "data" | "variable" | "split" | "output";

const GRID_WINDOW_SIZE = 400;
const GRID_WINDOW_BUFFER = 80;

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
  const [isDraggingFile, setIsDraggingFile] = useState(false);

  const [meta, setMeta] = useState<DatasetMetaDto | null>(null);
  const [slice, setSlice] = useState<GridSlice | null>(null);
  const [dataRev, setDataRev] = useState(0);
  const [peek, setPeek] = useState<ColumnPeek | null>(null);
  const [selectedCell, setSelectedCell] = useState<{ r: number; c: number }>({ r: 0, c: 0 });
  const [editing, setEditing] = useState<{ r: number; c: number; val: string } | null>(null);
  const [outputs, setOutputs] = useState<OutputItem[]>([]);
  const [toast, setToast] = useState<{ msg: string; err?: boolean } | null>(null);
  const [dialog, setDialog] = useState<DialogKind>(null);
  const [vlIdx, setVlIdx] = useState<number>(0);

  const sliceStartRef = useRef(0);
  const fetchingWindowRef = useRef(false);
  const pendingWindowStartRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const notify = useCallback((msg: string, err = false) => {
    setToast({ msg, err });
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 3600);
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
      try {
        const m = await api.getDatasetMeta();
        setMeta(m);
        setSelectedCell((prev) => ({
          r: Math.min(prev.r, Math.max(0, m.total_rows - 1)),
          c: Math.min(prev.c, Math.max(0, m.total_cols - 1)),
        }));
        const maxStart = Math.max(0, m.total_rows - GRID_WINDOW_SIZE);
        const start = keepWindow ? Math.min(sliceStartRef.current, maxStart) : 0;
        sliceStartRef.current = start;
        const count = Math.min(m.total_rows - start, GRID_WINDOW_SIZE);
        const s = await api.getGridSlice(start, count, labelsFlag);
        setSlice(s);
        setDataRev((r) => r + 1);
      } catch (e) {
        notify(String(e), true);
      }
    },
    [showLabels, notify]
  );

  useEffect(() => {
    refreshData(showLabels, false);
  }, [refreshData, showLabels]);

  useEffect(() => {
    document.body.classList.toggle("dark", dark);
  }, [dark]);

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
                const lower = first.toLowerCase();
                if (lower.endsWith(".sigmarecipe")) {
                  const loadedRecipe = await api.loadRecipePath(first);
                  setDroppedRecipe(loadedRecipe);
                  setRecipeOpen(true);
                  notify(`Loaded recipe "${loadedRecipe.name}" (${loadedRecipe.steps.length} steps)`);
                } else if (lower.endsWith(".sigma") || lower.endsWith(".sigmastudio")) {
                  const proj = await api.openSigmaProjectPath(first);
                  setOutputs(proj.outputs ?? []);
                  setPeek(null);
                  await refreshData(showLabels, false);
                  notify(`Loaded project ${first.split(/[\\/]/).pop()} (${proj.outputs?.length ?? 0} analyses)`);
                } else {
                  await api.openDataFilePath(first);
                  setPeek(null);
                  await refreshData(showLabels, false);
                  notify(`Loaded ${first.split(/[\\/]/).pop()}`);
                }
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
        const opened = await openBrowserFileObject(file);
        if (opened.kind === "recipe") {
          setDroppedRecipe(opened.recipe);
          setRecipeOpen(true);
          notify(`Loaded recipe "${opened.recipe.name}" (${opened.recipe.steps.length} steps)`);
        } else if (opened.kind === "project") {
          setOutputs(opened.project.outputs ?? []);
          setPeek(null);
          await refreshData(showLabels, false);
          notify(`Loaded project ${file.name} (${opened.project.outputs?.length ?? 0} analyses)`);
        } else {
          setPeek(null);
          await refreshData(showLabels, false);
          notify(`Loaded ${file.name}`);
        }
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
  }, [refreshData, showLabels, notify]);

  const scrollRef = useRef<HTMLDivElement>(null);
  const totalRows = meta?.total_rows ?? 0;
  const rowVirtualizer = useVirtualizer({
    count: totalRows,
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

  const getRowAt = useCallback(
    (absRow: number) => {
      if (!slice) return null;
      const local = absRow - slice.row_start;
      if (local < 0 || local >= slice.rows.length) return null;
      return slice.rows[local];
    },
    [slice]
  );

  // Global keyboard shortcuts: Ctrl+K, Ctrl+H, Ctrl+Z/Y, and Excel/SPSS Data View navigation
  useEffect(() => {
    const onKeyDown = async (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const keyLower = e.key.toLowerCase();

      if (e.key === "Escape") {
        if (openMenu) { setOpenMenu(null); return; }
        if (paletteOpen) { setPaletteOpen(false); return; }
        if (wizardOpen) { setWizardOpen(false); return; }
        if (plotStudioTarget) { setPlotStudioTarget(null); return; }
        if (recipeOpen) { setRecipeOpen(false); setDroppedRecipe(null); return; }
        if (syntaxOpen) { setSyntaxOpen(false); return; }
        if (aboutOpen) { setAboutOpen(false); return; }
        if (addVarModal) { setAddVarModal(null); return; }
        if (dialog) { setDialog(null); return; }
      }
      if (updaterOpen) return;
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

      const tag = (e.target as HTMLElement | null)?.tagName?.toLowerCase();
      const inInput = tag === "input" || tag === "textarea" || tag === "select";
      if (inInput || dialog || paletteOpen || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || updaterOpen || addVarModal) return;

      // Global Undo / Redo
      if (mod && keyLower === "z" && !e.shiftKey) {
        if (meta?.can_undo) {
          e.preventDefault();
          await safeRun(async () => {
            await api.undo();
            await refreshData();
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
            notify("Redone");
          });
        }
        return;
      }

      // Data View / Split View spreadsheet keyboard navigation
      if ((view !== "data" && view !== "split") || editing || !meta) return;
      const maxR = Math.max(0, meta.total_rows - 1);
      const maxC = Math.max(0, meta.total_cols - 1);

      const moveTo = (nr: number, nc: number) => {
        const cr = Math.max(0, Math.min(maxR, nr));
        const cc = Math.max(0, Math.min(maxC, nc));
        setSelectedCell({ r: cr, c: cc });
        rowVirtualizer.scrollToIndex(cr, { align: "auto" });
      };

      if (e.key === "ArrowDown") { e.preventDefault(); moveTo(selectedCell.r + 1, selectedCell.c); return; }
      if (e.key === "ArrowUp") { e.preventDefault(); moveTo(selectedCell.r - 1, selectedCell.c); return; }
      if (e.key === "ArrowRight") { e.preventDefault(); moveTo(selectedCell.r, selectedCell.c + 1); return; }
      if (e.key === "ArrowLeft") { e.preventDefault(); moveTo(selectedCell.r, selectedCell.c - 1); return; }
      if (e.key === "Tab") {
        e.preventDefault();
        moveTo(selectedCell.r, e.shiftKey ? selectedCell.c - 1 : selectedCell.c + 1);
        return;
      }
      if (e.key === "Enter" || e.key === "F2") {
        e.preventDefault();
        const loadedRow = getRowAt(selectedCell.r);
        if (!loadedRow) return;
        const curRaw = loadedRow[selectedCell.c]?.raw ?? "";
        setEditing({ r: selectedCell.r, c: selectedCell.c, val: curRaw });
        return;
      }
      if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        if (!getRowAt(selectedCell.r)) return;
        await safeRun(async () => {
          await api.setCell(selectedCell.r, selectedCell.c, "");
          await refreshData();
        });
        return;
      }
      // Direct typing starts editing immediately with that character (only on loaded rows)
      if (!mod && !e.altKey && e.key.length === 1) {
        e.preventDefault();
        if (!getRowAt(selectedCell.r)) return;
        setEditing({ r: selectedCell.r, c: selectedCell.c, val: e.key });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [view, openMenu, dialog, paletteOpen, wizardOpen, plotStudioTarget, recipeOpen, syntaxOpen, aboutOpen, updaterOpen, addVarModal, editing, selectedCell, getRowAt, meta, refreshData, notify, safeRun, rowVirtualizer]);

  // Multi-cell Ctrl+V paste in Data View / Split View
  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      if ((view !== "data" && view !== "split") || dialog || paletteOpen || wizardOpen || plotStudioTarget || recipeOpen || syntaxOpen || aboutOpen || updaterOpen || addVarModal || editing) return;
      const tag = (e.target as HTMLElement | null)?.tagName?.toLowerCase();
      if (tag === "input" || tag === "textarea" || tag === "select") return;
      const text = e.clipboardData?.getData("text/plain");
      if (!text) return;
      e.preventDefault();
      await safeRun(async () => {
        await api.pasteTsv(selectedCell.r, selectedCell.c, text);
        await refreshData();
        notify(`Pasted clipboard block at R${selectedCell.r + 1}C${selectedCell.c + 1}`);
      });
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [view, dialog, paletteOpen, wizardOpen, plotStudioTarget, recipeOpen, syntaxOpen, aboutOpen, updaterOpen, addVarModal, editing, selectedCell, refreshData, notify, safeRun]);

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

  const handleOpenAnyFile = () =>
    safeRun(async () => {
      const res = await api.openFileDialog();
      if (!res) return;
      setPeek(null);
      if (res.kind === "project") {
        setOutputs(res.project.outputs ?? []);
        await refreshData(showLabels, false);
        notify(`Project loaded (${res.project.outputs?.length ?? 0} saved analyses)`);
      } else {
        await refreshData(showLabels, false);
        notify("File loaded");
      }
    });

  const commitEdit = async (moveDr = 0, moveDc = 0) => {
    if (!editing) return;
    const { r, c, val } = editing;
    setEditing(null);
    try {
      await api.setCell(r, c, val);
      await refreshData();
      if (moveDr !== 0 || moveDc !== 0) {
        const maxR = Math.max(0, (meta?.total_rows ?? 1) - 1);
        const maxC = Math.max(0, (meta?.total_cols ?? 1) - 1);
        const nr = Math.max(0, Math.min(maxR, r + moveDr));
        const nc = Math.max(0, Math.min(maxC, c + moveDc));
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

  const copyTableTsv = (headers: string[], rows: (string | number | null)[][]) => {
    const tsv = [headers.join("\t"), ...rows.map((r) => r.map((v) => v ?? "").join("\t"))].join("\n");
    copyText(tsv, "Table (TSV)");
  };

  const exportMarkdown = (item: OutputItem) => {
    const escMd = (v: string | number | null | undefined) =>
      String(v ?? "").replace(/\|/g, "\\|").replace(/\r?\n/g, " ");
    const r = item.result;
    const lines = [`# ${r.title}`, "", `> ${r.decision}`, ""];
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
    if (r.spss_syntax) lines.push("## Equivalent SPSS Syntax", "", "```spss", r.spss_syntax, "```", "");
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

  const hint = (txt: string) => (showHints ? <span className="drop-hint">{txt}</span> : null);

  const renderDataPane = () => (
    <div style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0 }}>
      <ColumnPeekBar peek={peek} onClose={() => setPeek(null)} onQuickAction={(k) => openDialog(k)} />
      <div className="grid-scroll" ref={scrollRef}>
        <div className="grid-header-row">
          <div className="grid-corner">#</div>
          {allVars.map((v) => (
            <div
              key={v.name}
              className={`grid-hcell ${peek?.name === v.name ? "peek-active" : ""}`}
              title={`${v.label || v.name} — Click for Quick Peek`}
              onClick={() => handlePeekColumn(v.name)}
            >
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{v.name}</span>
            </div>
          ))}
        </div>
        <div style={{ height: `${rowVirtualizer.getTotalSize()}px`, position: "relative" }}>
          {virtualItems.map((vr) => {
            const row = getRowAt(vr.index);
            return (
              <div key={vr.key} className="grid-row" style={{ transform: `translateY(${vr.start}px)` }}>
                <div className="grid-rownum">{vr.index + 1}</div>
                {row
                  ? row.map((cell, ci) => {
                      const isEdit = editing?.r === vr.index && editing?.c === ci;
                      const isSel = selectedCell.r === vr.index && selectedCell.c === ci;
                      return (
                        <div
                          key={ci}
                          className={`grid-cell ${cell.is_numeric ? "num" : ""} ${cell.is_labeled ? "labeled" : ""} ${isSel ? "selected" : ""} ${isEdit ? "editing" : ""}`}
                          onClick={() => setSelectedCell({ r: vr.index, c: ci })}
                          onDoubleClick={() => setEditing({ r: vr.index, c: ci, val: cell.raw })}
                        >
                          {isEdit ? (
                            <input
                              className="inline-input"
                              autoFocus
                              value={editing.val}
                              onChange={(e) => setEditing({ ...editing, val: e.target.value })}
                              onBlur={() => commitEdit()}
                              onKeyDown={(e) => {
                                if (e.key === "Enter") { e.preventDefault(); commitEdit(1, 0); }
                                else if (e.key === "Tab") { e.preventDefault(); commitEdit(0, e.shiftKey ? -1 : 1); }
                                else if (e.key === "Escape") { e.preventDefault(); setEditing(null); }
                              }}
                            />
                          ) : (
                            cell.display
                          )}
                        </div>
                      );
                    })
                  : allVars.map((_, ci) => (
                      <div key={ci} className="grid-cell" style={{ color: "var(--text-muted)" }}>…</div>
                    ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );

  const renderOutputPane = (compact = false) => (
    <div className="output-layout">
      {!compact && (
        <aside className="output-sidebar">
          <div className="output-side-head">
            <span>Output Tree</span>
            <button className="tb-btn ghost" onClick={() => setOutputs([])} title="Clear all outputs">
              <Trash2 size={13} />
            </button>
          </div>
          {outputs.length > 0 && (
            <div style={{ padding: "8px 8px 6px", display: "flex", flexDirection: "column", gap: 6, borderBottom: "1px solid var(--border)" }}>
              {outputs.some((o) => o.request) && (
                <button className="tb-btn primary" style={{ width: "100%", justifyContent: "center" }} onClick={rerunAllOutputs} title="Re-run every analysis on latest data">
                  <RotateCw size={12} /> Re-run All ({outputs.filter((o) => o.request).length})
                </button>
              )}
              <div style={{ display: "flex", gap: 6 }}>
                <button className="tb-btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => exportReport(outputs.map((o) => o.result), "docx")}>
                  <FileText size={12} /> .docx
                </button>
                <button className="tb-btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => exportReport(outputs.map((o) => o.result), "html")}>
                  <Download size={12} /> .html
                </button>
              </div>
            </div>
          )}
          <div className="output-list">
            {outputs.map((o) => (
              <button
                key={o.id}
                className="out-nav"
                onClick={() => document.getElementById(o.id)?.scrollIntoView({ behavior: "smooth" })}
              >
                <div style={{ fontWeight: 600, fontSize: 12 }}>{o.result.title}</div>
                <div style={{ fontSize: 11, color: "var(--text-muted)", fontFamily: "var(--mono)" }}>{o.time}</div>
              </button>
            ))}
          </div>
        </aside>
      )}
      <div className="output-main">
        {outputs.length === 0 && (
          <div className="welcome-card">
            <div style={{ display: "flex", justifyContent: "center" }}><SigmaLogo size={42} /></div>
            <h3>Ready to Analyze</h3>
            <p>
              Run any statistical test from <strong>Analyze</strong>, press <strong>Ctrl+K</strong> to search 77 commands,
              or drop a {isWebDemo ? <strong>.sav / .csv / .sigma / .sigmarecipe</strong> : <strong>.sav / .xlsx / .csv</strong>} file anywhere onto this window.
            </p>
            <div className="welcome-chips">
              <button className="tb-btn primary" onClick={() => setWizardOpen(true)}><Compass size={13} /> Which Test Should I Use?</button>
              <button className="tb-btn" onClick={() => openDialog("descriptives")}>Descriptives</button>
              <button className="tb-btn" onClick={() => openDialog("normality")}>Normality</button>
              <button className="tb-btn" onClick={() => openDialog("one_way_anova")}>One-Way ANOVA</button>
              <button className="tb-btn" onClick={() => openDialog("regression")}>Regression</button>
            </div>
          </div>
        )}
        {outputs.map((item) => (
          <article key={item.id} id={item.id} className="out-card">
            <div className="out-head">
              <strong style={{ fontSize: 13 }}>{item.result.title}</strong>
              <div className="tb-group">
                {item.request && (
                  <button className="tb-btn" onClick={() => rerunOutput(item)} title="Re-run on current data">
                    <RotateCw size={12} /> Re-run
                  </button>
                )}
                <button className="tb-btn" onClick={() => exportReport([item.result], "docx")} title="Export Word .docx">
                  <FileText size={12} /> .docx
                </button>
                <button className="tb-btn" onClick={() => exportReport([item.result], "html")} title="Export HTML">
                  HTML
                </button>
                <button className="tb-btn" onClick={() => exportMarkdown(item)} title="Export Markdown">
                  .md
                </button>
                <button className="tb-btn ghost" onClick={() => window.print()} title="Print / PDF">
                  <Printer size={13} />
                </button>
                <button className="tb-btn ghost" onClick={() => setOutputs((p) => p.filter((x) => x.id !== item.id))} title="Close card">
                  <X size={13} />
                </button>
              </div>
            </div>
            <div className="out-body">
              <div
                className={`decision-box ${
                  item.result.decision_tone
                    ? item.result.decision_tone
                    : item.result.reject_h0
                      ? "reject"
                      : ""
                }`}
              >
                <strong>Interpretation:</strong> {item.result.decision}
              </div>

              <AssumptionGuardBanner
                guards={item.result.guards}
                onRunRequest={(req, label) => {
                  safeRun(async () => {
                    const res = await api.runAnalysis(req);
                    handleAnalysisResult(res, req);
                    notify(`Ran alternative: ${label}`);
                  });
                }}
              />

              {showHints && !(item.result.guards && item.result.guards.length > 0) && (
                <AssumptionBadges
                  res={item.result}
                  alpha={typeof item.request?.alpha === "number" ? item.request.alpha : defaultAlpha}
                  onOpenDialog={(k) => openDialog(k)}
                />
              )}

              {item.result.apa && (
                <div className="apa-box">
                  <span><strong>APA 7:</strong> {item.result.apa}</span>
                  <button className="tb-btn ghost" onClick={() => copyText(item.result.apa!, "APA 7 summary")} title="Copy APA 7">
                    <Copy size={12} /> Copy
                  </button>
                </div>
              )}

              {item.result.tables.map((t, ti) => (
                <div key={ti} style={{ overflowX: "auto" }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                    <strong style={{ fontSize: 12.5 }}>{t.caption}</strong>
                    <button className="tb-btn ghost" onClick={() => copyTableTsv(t.headers, t.rows)}>
                      <Copy size={12} /> Copy Table
                    </button>
                  </div>
                  <table className="spss-table">
                    <thead>
                      <tr>{t.headers.map((h, hi) => <th key={hi}>{h}</th>)}</tr>
                    </thead>
                    <tbody>
                      {t.rows.map((row, ri) => (
                        <tr key={ri}>{row.map((val, ci) => <td key={ci}>{val ?? ""}</td>)}</tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ))}

              {item.result.charts.map((ch, ci) => {
                const activeTheme = ch.style?.theme && ch.style.theme !== "default" ? PLOT_THEMES[ch.style.theme]?.label : null;
                return (
                  <div key={ci} className="chart-card">
                    <div className="chart-card-bar">
                      <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                        <strong>{ch.style?.title?.trim() || ch.title}</strong>
                        {activeTheme && <span className="chart-theme-badge">{activeTheme}</span>}
                      </span>
                      <div className="chart-card-actions">
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() => setPlotStudioTarget({ outputId: item.id, chartIdx: ci })}
                          title="Customize title, axes, journal themes, font, and export"
                        >
                          <Palette size={12} /> Plot Studio
                        </button>
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() =>
                            safeRun(async () => {
                              const msg = await api.saveChartPngDialog(ch);
                              if (msg) notify(msg);
                            })
                          }
                          title="Export 300 DPI PNG"
                        >
                          <Download size={12} /> PNG
                        </button>
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() =>
                            safeRun(async () => {
                              const msg = await api.saveChartSvgDialog(ch);
                              if (msg) notify(msg);
                            })
                          }
                          title="Export Vector SVG"
                        >
                          <Download size={12} /> SVG
                        </button>
                      </div>
                    </div>
                    <EChartBox spec={ch} dark={dark} />
                  </div>
                );
              })}

              {(item.result.r_code || item.result.spss_syntax) && (
                <details>
                  <summary style={{ cursor: "pointer", fontWeight: 600, fontSize: 12, color: "var(--text-muted)" }}>
                    Equivalent R Code &amp; SPSS Syntax
                  </summary>
                  <div className="field-row" style={{ marginTop: 8 }}>
                    <div className="code-block-wrap">
                      <div className="code-block-head">
                        <span>R Code</span>
                        {item.result.r_code && (
                          <button className="tb-btn ghost" onClick={() => copyText(item.result.r_code, "R code")}>
                            <Copy size={11} /> Copy
                          </button>
                        )}
                      </div>
                      <pre className="code-pre">{item.result.r_code || "# —"}</pre>
                    </div>
                    <div className="code-block-wrap">
                      <div className="code-block-head">
                        <span>SPSS Syntax</span>
                        {item.result.spss_syntax && (
                          <button className="tb-btn ghost" onClick={() => copyText(item.result.spss_syntax, "SPSS syntax")}>
                            <Copy size={11} /> Copy
                          </button>
                        )}
                      </div>
                      <pre className="code-pre">{item.result.spss_syntax || "* —"}</pre>
                    </div>
                  </div>
                </details>
              )}
            </div>
          </article>
        ))}
      </div>
    </div>
  );

  return (
    <div className="app-frame" onClick={() => openMenu && setOpenMenu(null)}>
      {/* LEFT DARK GRAPHITE ICON RAIL */}
      <nav className="left-rail" aria-label="Workspace Navigation">
        <div className="rail-group">
          <div className="rail-logo" title="SigmaStudio">
            <SigmaLogo size={32} />
          </div>
          <button className={`rail-btn ${view === "data" ? "active" : ""}`} onClick={() => setView("data")} title="Data View">
            <Table2 size={18} strokeWidth={1.7} />
          </button>
          <button className={`rail-btn ${view === "variable" ? "active" : ""}`} onClick={() => setView("variable")} title="Variable View (1 ⇄ A Metadata)">
            <SlidersHorizontal size={18} strokeWidth={1.7} />
          </button>
          <button className={`rail-btn ${view === "split" ? "active" : ""}`} onClick={() => setView("split")} title="Split View (Data ⇄ Output Side-by-Side)">
            <Columns2 size={18} strokeWidth={1.7} />
          </button>
          <button className={`rail-btn ${view === "output" ? "active" : ""}`} onClick={() => setView("output")} title="Output Viewer">
            <BarChart3 size={18} strokeWidth={1.7} />
            {outputs.length > 0 && <span className="rail-badge">{outputs.length}</span>}
          </button>
        </div>

        <div className="rail-group">
          <button className="rail-btn" onClick={() => setWizardOpen(true)} title="Which Test Should I Use? (Study Guide)">
            <Compass size={18} strokeWidth={1.7} />
          </button>
          <button
            className={`rail-btn ${showHints ? "active" : ""}`}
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
          <button className="rail-btn" onClick={() => setDark(!dark)} title={dark ? "Switch to Light Graphite Cobalt" : "Switch to Dark Graphite Cobalt"}>
            {dark ? <Sun size={18} strokeWidth={1.7} /> : <Moon size={18} strokeWidth={1.7} />}
          </button>
          <button className="rail-btn" onClick={() => setAboutOpen(true)} title="About SigmaStudio & Legal Notice">
            <Info size={18} strokeWidth={1.7} />
          </button>
        </div>
      </nav>

      {/* RIGHT WORKBENCH SHELL */}
      <div className="app-shell">
        {/* CLASSIC 5-MENU TOP BAR */}
        <header className="menubar">
          <div className="menubar-left">
            <span className="brand-title">SigmaStudio</span>

            <div className={`menu-item ${openMenu === "file" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
              <button className="menu-trigger" onClick={() => setOpenMenu(openMenu === "file" ? null : "file")}>File</button>
              {openMenu === "file" && (
                <div className="dropdown">
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { await api.newBlank(); setPeek(null); await refreshData(showLabels, false); notify("Created blank dataset"); }); }}><span>New Blank Dataset</span>{hint("Empty grid")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); handleOpenAnyFile(); }}><span>Open File / Project...</span>{hint(".sigma .sav .xlsx .csv")}</button>
                  <div className="drop-sep" />
                  <div className="drop-sec">Sample Datasets</div>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { await api.loadSample("insurance"); setPeek(null); await refreshData(showLabels, false); notify("Loaded Insurance Claims (80 rows)"); }); }}><span>Insurance Claims &amp; Risk</span>{hint("80 rows · OLS/ANOVA")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { await api.loadSample("qc"); setPeek(null); await refreshData(showLabels, false); notify("Loaded Manufacturing QC (60 batches)"); }); }}><span>Manufacturing Quality (SPC)</span>{hint("60 rows · I-MR/Pareto")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { await api.loadSample("clinical"); setPeek(null); await refreshData(showLabels, false); notify("Loaded Clinical Trial (60 patients)"); }); }}><span>Clinical Trial (Pre/Post)</span>{hint("60 rows · Paired/Friedman")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { const m = await api.saveFileDialog("sav"); if (m) notify(m); }); }}><span>Export SPSS (.sav)...</span>{hint("With labels")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { const m = await api.saveFileDialog("xlsx"); if (m) notify(m); }); }}><span>Export Excel (.xlsx)...</span>{hint("Workbook")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { const m = await api.saveFileDialog("csv"); if (m) notify(m); }); }}><span>Export CSV (.csv)...</span>{hint("Plain text")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { const m = await api.saveProjectDialog(outputs); if (m) notify(m); }); }}><span>Save Project (.sigma)...</span>{hint("Data + Analyses")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); setDroppedRecipe(null); setRecipeOpen(true); }}><span>Analysis Recipes (Save / Apply)...</span>{hint(".sigmarecipe")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); setSyntaxOpen(true); }}><span>Syntax / Script Runner...</span>{hint("CLI / Batch")}</button>
                  <div className="drop-sep" />
                  {!isWebDemo && (
                    <button className="drop-btn" onClick={() => { setOpenMenu(null); setUpdaterOpen(true); }}><span>Check for Updates...</span>{hint("Signed releases")}</button>
                  )}
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); setAboutOpen(true); }}><span>About SigmaStudio &amp; License...</span>{hint("MIT / Legal")}</button>
                </div>
              )}
            </div>

            <div className={`menu-item ${openMenu === "data" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
              <button className="menu-trigger" onClick={() => setOpenMenu(openMenu === "data" ? null : "data")}>Data</button>
              {openMenu === "data" && (
                <div className="dropdown">
                  <button className="drop-btn" onClick={() => openDialog("d_split_file")}><span>Split File...</span>{hint("Group-by all")}</button>
                  <button className="drop-btn" onClick={() => openDialog("d_select_cases")}><span>Select Cases (Filter)...</span>{hint("Active subset")}</button>
                  <button className="drop-btn" onClick={() => openDialog("d_merge_external")}><span>Merge / Join External File...</span>{hint("Join / Append")}</button>
                  <button className="drop-btn" onClick={() => openDialog("missing_pattern")}><span>Missing Value Pattern...</span>{hint("NA map")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("t_outliers")}><span>Detect / Handle Outliers...</span>{hint("IQR / Z / MAD")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_split_col")}><span>Split Column by Delimiter...</span>{hint("Text → Parts")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_sort")}><span>Sort Cases...</span>{hint("Asc / Desc")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_find_replace")}><span>Find &amp; Replace...</span>{hint("Ctrl+H")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_remove_dups")}><span>Remove Duplicates...</span>{hint("Unique rows")}</button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { const r = await api.runTransform({ kind: "CleanEmptyRows" }); await refreshData(); notify(r.message); }); }}><span>Clean Empty Rows</span>{hint("Trim blanks")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("t_stack")}><span>Stack Columns...</span>{hint("Wide → Long")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_unstack")}><span>Unstack by Group...</span>{hint("Long → Wide")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_aggregate")}><span>Aggregate by Group...</span>{hint("Group summary")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); safeRun(async () => { await api.addRows(10); await refreshData(); notify("Added 10 rows"); }); }}><span>+10 Empty Rows</span></button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); setAddVarModal({ isText: false, name: "" }); }}><span>Add Numeric Variable...</span></button>
                  <button className="drop-btn" onClick={() => { setOpenMenu(null); setAddVarModal({ isText: true, name: "" }); }}><span>Add Text Variable...</span></button>
                </div>
              )}
            </div>

            <div className={`menu-item ${openMenu === "transform" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
              <button className="menu-trigger" onClick={() => setOpenMenu(openMenu === "transform" ? null : "transform")}>Transform</button>
              {openMenu === "transform" && (
                <div className="dropdown">
                  <button className="drop-btn" onClick={() => openDialog("t_compute")}><span>Compute Variable...</span>{hint("Formula")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_recode")}><span>Recode into Different...</span>{hint("Range → Group")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_reverse_code")}><span>Reverse Code (Likert)...</span>{hint("1–5 / 1–7 flip")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_rank")}><span>Rank Cases...</span>{hint("RANK_var")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("t_standardize")}><span>Standardize (Z-Score)...</span>{hint("Z_var")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_ln")}><span>Natural Log (ln)...</span>{hint("LN_var")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_sqrt")}><span>Square Root (√x)...</span>{hint("SQRT_var")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("t_impute")}><span>Impute Missing Values...</span>{hint("Mean / Median")}</button>
                  <button className="drop-btn" onClick={() => openDialog("t_clean_text")}><span>Clean Text (Trim / Case)...</span>{hint("Text wrangle")}</button>
                </div>
              )}
            </div>

            <div className={`menu-item ${openMenu === "analyze" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
              <button className="menu-trigger" onClick={() => setOpenMenu(openMenu === "analyze" ? null : "analyze")}>Analyze</button>
              {openMenu === "analyze" && (
                <div className="dropdown" style={{ minWidth: 320 }}>
                  <div className="drop-sec">Descriptive Statistics</div>
                  <button className="drop-btn" onClick={() => openDialog("frequencies")}><span>Frequencies...</span>{hint("Counts & %")}</button>
                  <button className="drop-btn" onClick={() => openDialog("descriptives")}><span>Descriptives...</span>{hint("Mean, SD + Group")}</button>
                  <button className="drop-btn" onClick={() => openDialog("normality")}><span>Explore &amp; Normality...</span>{hint("Shapiro / AD / Q-Q")}</button>
                  <button className="drop-btn" onClick={() => openDialog("graphical_summary")}><span>Graphical Summary...</span>{hint("AD + 95% CIs")}</button>
                  <button className="drop-btn" onClick={() => openDialog("ratio")}><span>Ratio Statistics...</span>{hint("PRD / COD")}</button>
                  <button className="drop-btn" onClick={() => openDialog("means")}><span>Means &amp; Eta Report...</span>{hint("Subgroups + η²")}</button>

                  <div className="drop-sep" />
                  <div className="drop-sec">Compare Means &amp; Proportions</div>
                  <button className="drop-btn" onClick={() => openDialog("one_sample_t")}><span>One-Sample t-Test...</span>{hint("vs μ₀")}</button>
                  <button className="drop-btn" onClick={() => openDialog("two_sample_t")}><span>Independent Samples t-Test...</span>{hint("Levene + Welch")}</button>
                  <button className="drop-btn" onClick={() => openDialog("paired_t")}><span>Paired-Samples t-Test...</span>{hint("Before / After")}</button>
                  <button className="drop-btn" onClick={() => openDialog("one_way_anova")}><span>One-Way ANOVA...</span>{hint("Welch + Post-Hoc")}</button>
                  <button className="drop-btn" onClick={() => openDialog("two_way_anova")}><span>Two-Way ANOVA...</span>{hint("Interaction")}</button>
                  <button className="drop-btn" onClick={() => openDialog("repeated_anova")}><span>Repeated Measures ANOVA...</span>{hint("Within-Subj + GG ε")}</button>
                  <button className="drop-btn" onClick={() => openDialog("ancova")}><span>One-Way ANCOVA...</span>{hint("Type III + EMM")}</button>
                  <button className="drop-btn" onClick={() => openDialog("manova")}><span>One-Way MANOVA...</span>{hint("Pillai / Wilks / Roy")}</button>
                  <button className="drop-btn" onClick={() => openDialog("mixed_model")}><span>Linear Mixed Model (HLM)...</span>{hint("Random Intercept + ICC")}</button>
                  <button className="drop-btn" onClick={() => openDialog("one_proportion")}><span>1-Proportion Test...</span>{hint("Exact Binomial")}</button>
                  <button className="drop-btn" onClick={() => openDialog("two_proportions")}><span>2-Proportions Test...</span>{hint("Pooled z")}</button>
                  <button className="drop-btn" onClick={() => openDialog("one_variance")}><span>1-Variance Test...</span>{hint("vs σ₀")}</button>
                  <button className="drop-btn" onClick={() => openDialog("two_variances")}><span>2-Variances Test...</span>{hint("F & Levene")}</button>
                  <button className="drop-btn" onClick={() => openDialog("summarized_test")}><span>Summarized Hypothesis Tests...</span>{hint("No raw data")}</button>

                  <div className="drop-sep" />
                  <div className="drop-sec">Correlate, Regression &amp; Categorical</div>
                  <button className="drop-btn" onClick={() => openDialog("correlation")}><span>Correlation Matrix...</span>{hint("Pearson / Spearman / τ")}</button>
                  <button className="drop-btn" onClick={() => openDialog("partial_corr")}><span>Partial Correlation...</span>{hint("Control vars")}</button>
                  <button className="drop-btn" onClick={() => openDialog("regression")}><span>Linear Regression (OLS)...</span>{hint("VIF + PRE_/RES_")}</button>
                  <button className="drop-btn" onClick={() => openDialog("logistic")}><span>Binary Logistic Regression...</span>{hint("Odds Ratios")}</button>
                  <button className="drop-btn" onClick={() => openDialog("chisquare")}><span>Crosstabs &amp; Chi-Square...</span>{hint("Cramér's V")}</button>
                  <button className="drop-btn" onClick={() => openDialog("gof_chisquare")}><span>Chi-Square Goodness-of-Fit...</span>{hint("Observed vs Exp")}</button>

                  <div className="drop-sep" />
                  <div className="drop-sec">Nonparametric &amp; Probability</div>
                  <button className="drop-btn" onClick={() => openDialog("mann_whitney")}><span>Mann-Whitney U...</span>{hint("2 indep. non-norm")}</button>
                  <button className="drop-btn" onClick={() => openDialog("wilcoxon")}><span>Wilcoxon Signed-Rank...</span>{hint("2 paired non-norm")}</button>
                  <button className="drop-btn" onClick={() => openDialog("kruskal_wallis")}><span>Kruskal-Wallis H...</span>{hint("3+ groups + Dunn")}</button>
                  <button className="drop-btn" onClick={() => openDialog("friedman")}><span>Friedman Test...</span>{hint("k repeated")}</button>
                  <button className="drop-btn" onClick={() => openDialog("mcnemar")}><span>McNemar Test...</span>{hint("2×2 paired")}</button>
                  <button className="drop-btn" onClick={() => openDialog("probability")}><span>Probability Calculator...</span>{hint("6 distributions")}</button>

                  <div className="drop-sep" />
                  <div className="drop-sec">Multivariate, Quality &amp; Time Series</div>
                  <button className="drop-btn" onClick={() => openDialog("reliability")}><span>Reliability (Cronbach's α)...</span>{hint("Scale items")}</button>
                  <button className="drop-btn" onClick={() => openDialog("factor_pca")}><span>Factor Analysis / PCA...</span>{hint("KMO + Varimax")}</button>
                  <button className="drop-btn" onClick={() => openDialog("kmeans")}><span>K-Means Clustering...</span>{hint("Silhouette")}</button>
                  <button className="drop-btn" onClick={() => openDialog("power")}><span>Power &amp; Sample Size...</span>{hint("Required N")}</button>
                  <button className="drop-btn" onClick={() => openDialog("imr_chart")}><span>I-MR Control Chart...</span>{hint("SPC 3σ limits")}</button>
                  <button className="drop-btn" onClick={() => openDialog("xbar_r_chart")}><span>Xbar-R Control Chart...</span>{hint("Subgroup SPC")}</button>
                  <button className="drop-btn" onClick={() => openDialog("p_chart")}><span>p-Chart (Proportion Defective)...</span>{hint("Attribute SPC")}</button>
                  <button className="drop-btn" onClick={() => openDialog("u_chart")}><span>u-Chart (Defects per Unit)...</span>{hint("Poisson SPC")}</button>
                  <button className="drop-btn" onClick={() => openDialog("gage_rr")}><span>Gage R&amp;R (Crossed ANOVA)...</span>{hint("AIAG MSA / ndc")}</button>
                  <button className="drop-btn" onClick={() => openDialog("process_capability")}><span>Process Capability (Cp/Cpk)...</span>{hint("Six Sigma PPM")}</button>
                  <button className="drop-btn" onClick={() => openDialog("kaplan_meier")}><span>Kaplan-Meier Survival...</span>{hint("Log-Rank + S(t)")}</button>
                  <button className="drop-btn" onClick={() => openDialog("cox_ph")}><span>Cox Proportional Hazards...</span>{hint("Hazard Ratios + C")}</button>
                  <button className="drop-btn" onClick={() => openDialog("doe_factorial")}><span>Design of Experiments (2^k)...</span>{hint("Pareto + Lenth PSE")}</button>
                  <button className="drop-btn" onClick={() => openDialog("weibull")}><span>Reliability / Weibull Analysis...</span>{hint("β, η, MTTF, B10")}</button>
                  <button className="drop-btn" onClick={() => openDialog("time_series")}><span>Time Series &amp; Forecast...</span>{hint("Trend + MA + ACF")}</button>
                </div>
              )}
            </div>

            <div className={`menu-item ${openMenu === "graphs" ? "open" : ""}`} onClick={(e) => e.stopPropagation()}>
              <button className="menu-trigger" onClick={() => setOpenMenu(openMenu === "graphs" ? null : "graphs")}>Graphs</button>
              {openMenu === "graphs" && (
                <div className="dropdown">
                  <button className="drop-btn" onClick={() => openDialog("g_histogram")}><span>Histogram...</span>{hint("+ Normal curve")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_boxplot")}><span>Boxplot...</span>{hint("Single / Grouped")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_scatter")}><span>Scatter Plot...</span>{hint("+ OLS fit line")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_bar")}><span>Bar Chart...</span>{hint("Counts / Means")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("g_interval")}><span>Interval Plot...</span>{hint("Mean ± CI")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_dotplot")}><span>Dotplot...</span>{hint("Stacked dots")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_pareto")}><span>Pareto Chart...</span>{hint("80/20 rule")}</button>
                  <div className="drop-sep" />
                  <button className="drop-btn" onClick={() => openDialog("g_pp")}><span>Normal P-P Plot...</span>{hint("Cumulative")}</button>
                  <button className="drop-btn" onClick={() => openDialog("g_qq")}><span>Normal Q-Q Plot...</span>{hint("Quantiles")}</button>
                </div>
              )}
            </div>
          </div>

          <div className="menubar-right">
            {isWebDemo && (
              <div className="wasm-demo-pill" title="Running 100% pure-Rust sigma-core in browser WebAssembly — zero server uploads">
                <span className="wasm-demo-dot" />
                <span>WASM Demo<span className="wasm-demo-sub"> · 100% Client-Side</span></span>
                <a
                  href="https://github.com/kaan418/sigmastudio/releases"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  Desktop App ↗
                </a>
              </div>
            )}
            <button className="search-pill" onClick={() => setPaletteOpen(true)}>
              <Search size={13} />
              <span className="search-label">Search analyses...</span>
              <span className="kbd">Ctrl+K</span>
            </button>
          </div>
        </header>

        {/* SLIM GRAPHITE-COBALT TOOLBAR */}
        <div className="toolbar">
          <div className="tb-group">
            <button className="tb-btn" onClick={handleOpenAnyFile}>
              <FolderOpen size={13} /> Open
            </button>
            <button className="tb-btn" onClick={() => safeRun(async () => { const m = await api.saveFileDialog("sav"); if (m) notify(m); })} title="Export SPSS .sav">
              <FileSpreadsheet size={13} /> .sav
            </button>
            <button className="tb-btn" onClick={() => safeRun(async () => { const m = await api.saveFileDialog("xlsx"); if (m) notify(m); })} title="Export Excel .xlsx">
              .xlsx
            </button>
            <div className="tb-sep" />
            <button className="tb-btn ghost" disabled={!meta?.can_undo} onClick={() => safeRun(async () => { await api.undo(); await refreshData(); })} title="Undo">
              <Undo2 size={14} />
            </button>
            <button className="tb-btn ghost" disabled={!meta?.can_redo} onClick={() => safeRun(async () => { await api.redo(); await refreshData(); })} title="Redo">
              <Redo2 size={14} />
            </button>
            <div className="tb-sep" />
            <button
              className={`tb-btn ${showLabels ? "active" : ""}`}
              onClick={() => {
                const next = !showLabels;
                setShowLabels(next);
                refreshData(next);
              }}
              title="Toggle 1 ⇄ A Value Labels"
            >
              <Tag size={13} /> Labels
            </button>
            <button className={`tb-btn ${meta?.split_col ? "active" : ""}`} onClick={() => openDialog("d_split_file")}>
              <Split size={13} /> Split
            </button>
            <button className={`tb-btn ${meta?.active_filter_label ? "active" : ""}`} onClick={() => openDialog("d_select_cases")}>
              <Filter size={13} /> Filter
            </button>
            {meta?.split_col && (
              <button className="badge-pill" onClick={() => safeRun(async () => { await api.setSplitFile(null); await refreshData(); notify("Split File cleared"); })}>
                Split: {meta.split_col} <X size={11} />
              </button>
            )}
            {meta?.active_filter_label && (
              <button className="badge-pill" onClick={() => safeRun(async () => { await api.setSelectCases(null, null, null); await refreshData(); notify("Filter cleared"); })}>
                {meta.active_filter_label} ({meta.active_rows}/{meta.total_rows}) <X size={11} />
              </button>
            )}
            <div className="tb-sep" />
            <button className="tb-btn" onClick={() => setWizardOpen(true)}>
              <Compass size={13} /> Which Test?
            </button>
            <button className="tb-btn" onClick={() => openDialog("descriptives")}>Descriptives</button>
            <button className="tb-btn" onClick={() => openDialog("two_sample_t")}>t-Test</button>
            <button className="tb-btn" onClick={() => openDialog("one_way_anova")}>ANOVA</button>
            <button className="tb-btn" onClick={() => openDialog("regression")}>Regression</button>
          </div>
          <div className="tb-group">
            {outputs.some((o) => o.request) && (
              <button className="tb-btn" onClick={rerunAllOutputs} title="Re-run all analyses on latest data">
                <RotateCw size={13} /> Re-run All
              </button>
            )}
            <button className="tb-btn" onClick={() => { setDroppedRecipe(null); setRecipeOpen(true); }} title="Build, Save, or Apply Analysis Recipe">
              <ListChecks size={13} /> Recipes
            </button>
            <button className="tb-btn" onClick={() => setSyntaxOpen(true)} title="Run SPSS/Minitab-style Syntax Script">
              <Terminal size={13} /> Syntax
            </button>
            <button className={`tb-btn ${view === "split" ? "active" : ""}`} onClick={() => setView(view === "split" ? "data" : "split")} title="Side-by-side Data & Output">
              <Columns2 size={13} /> Split View
            </button>
          </div>
        </div>

        {/* MAIN WORKSPACE */}
        <main className="workspace">
          {view === "data" && renderDataPane()}

          {view === "split" && (
            <div className="split-container">
              <div className="split-pane">{renderDataPane()}</div>
              <div className="split-pane">{renderOutputPane(true)}</div>
            </div>
          )}

          {view === "variable" && (
            <div className="var-wrap">
              <table className="var-table">
                <thead>
                  <tr>
                    <th style={{ width: 42 }}>#</th>
                    <th style={{ width: 160 }}>Name</th>
                    <th style={{ width: 115 }}>Type</th>
                    <th style={{ width: 80 }}>Decimals</th>
                    <th>Label</th>
                    <th style={{ width: 220 }}>Values (1 ⇄ A)</th>
                    <th style={{ width: 130 }}>Missing Codes</th>
                    <th style={{ width: 120 }}>Measure</th>
                    <th style={{ width: 64 }}>Del</th>
                  </tr>
                </thead>
                <tbody>
                  {allVars.map((v, idx) => {
                    const entries = Object.entries(v.value_labels);
                    return (
                      <tr key={`${v.name}-${idx}-${dataRev}`}>
                        <td className="status-mono">{idx + 1}</td>
                        <td>
                          <input
                            defaultValue={v.name}
                            onBlur={(e) => {
                              const nextName = e.target.value.trim();
                              if (nextName && nextName !== v.name) {
                                safeRun(async () => {
                                  await api.updateVariable(idx, { ...v, name: nextName });
                                  await refreshData();
                                });
                              } else {
                                e.target.value = v.name;
                              }
                            }}
                          />
                        </td>
                        <td>
                          <select
                            value={v.var_type}
                            onChange={(e) => {
                              const nextType = e.target.value as VarType;
                              safeRun(async () => {
                                await api.updateVariable(idx, { ...v, var_type: nextType });
                                await refreshData();
                              });
                            }}
                          >
                            <option value="Numeric">Numeric</option>
                            <option value="Text">Text</option>
                          </select>
                        </td>
                        <td>
                          <input
                            type="number"
                            min={0}
                            max={8}
                            value={v.decimals}
                            onChange={(e) => {
                              const dec = parseInt(e.target.value, 10) || 0;
                              safeRun(async () => {
                                await api.updateVariable(idx, { ...v, decimals: dec });
                                await refreshData();
                              });
                            }}
                          />
                        </td>
                        <td>
                          <input
                            defaultValue={v.label}
                            onBlur={(e) => {
                              if (e.target.value !== v.label) {
                                const nextLabel = e.target.value;
                                safeRun(async () => {
                                  await api.updateVariable(idx, { ...v, label: nextLabel });
                                  await refreshData();
                                });
                              }
                            }}
                          />
                        </td>
                        <td>
                          <button
                            className="tb-btn"
                            style={{ width: "100%", justifyContent: "space-between" }}
                            onClick={() => {
                              setVlIdx(idx);
                              setDialog("value_labels");
                            }}
                          >
                            <span>{entries.length ? entries.slice(0, 2).map(([k, l]) => `${k}=${l}`).join(", ") : "None"}</span>
                            <span>…</span>
                          </button>
                        </td>
                        <td>
                          <input
                            defaultValue={v.missing_codes.join(", ")}
                            placeholder="e.g. 99, -1"
                            onBlur={(e) => {
                              const codes = e.target.value.split(",").map((s) => s.trim()).filter(Boolean);
                              if (codes.join(",") !== v.missing_codes.join(",")) {
                                safeRun(async () => {
                                  await api.updateVariable(idx, { ...v, missing_codes: codes });
                                  await refreshData();
                                });
                              }
                            }}
                          />
                        </td>
                        <td>
                          <select
                            value={v.measure}
                            onChange={(e) => {
                              const nextMeasure = e.target.value as Measure;
                              safeRun(async () => {
                                await api.updateVariable(idx, { ...v, measure: nextMeasure });
                                await refreshData();
                              });
                            }}
                          >
                            <option value="Scale">Scale</option>
                            <option value="Ordinal">Ordinal</option>
                            <option value="Nominal">Nominal</option>
                          </select>
                        </td>
                        <td>
                          <button
                            className="tb-btn ghost"
                            onClick={() =>
                              safeRun(async () => {
                                await api.deleteColumn(idx);
                                await refreshData();
                                notify(`Deleted variable '${v.name}'`);
                              })
                            }
                            title="Delete variable"
                          >
                            <Trash2 size={14} />
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}

          {view === "output" && renderOutputPane(false)}
        </main>

        {/* SLIM STATUS BAR */}
        <footer className="status-bar">
          <div className="status-group">
            <span>Click column header for Quick Peek · Arrow keys / Type to edit · Delete clears · Ctrl+Z/Y · Ctrl+V paste</span>
          </div>
          <div className="status-group">
            <span className="status-mono">R{selectedCell.r + 1}C{selectedCell.c + 1}</span>
            <button
              className="tb-btn ghost"
              style={{ height: 20, padding: "0 4px", fontSize: 11 }}
              onClick={() => setAboutOpen(true)}
              title="About SigmaStudio"
            >
              SigmaStudio v0.3.2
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

      {/* DRAG & DROP OVERLAY */}
      {isDraggingFile && (
        <div className="drop-overlay">
          <div className="drop-box">
            <Upload size={34} strokeWidth={1.6} color="var(--primary)" />
            <h3 style={{ margin: "10px 0 4px" }}>Drop Dataset or Recipe to Open</h3>
            <p style={{ margin: 0, color: "var(--text-muted)" }}>
              {isWebDemo
                ? "Supports .sigma, .sigmarecipe, .sav (SPSS), .csv, and .sigmastudio (client-side WASM)"
                : "Supports .sigma, .sigmarecipe, .sav (SPSS), .xlsx, .csv, and .sigmastudio"}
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
          notify(msg);
        }}
        onSavedLabels={async (idx, updated: VariableMeta) => {
          await safeRun(async () => {
            await api.updateVariable(idx, updated);
            await refreshData();
            notify(`Saved value labels for ${updated.name}`);
          });
        }}
        notify={notify}
      />

      {/* IN-APP ADD VARIABLE MODAL (replaces browser window.prompt) */}
      {addVarModal && (
        <div className="modal-backdrop" onClick={() => setAddVarModal(null)}>
          <div className="modal" style={{ maxWidth: 400 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-head">
              <span>{addVarModal.isText ? "Add Text Variable" : "Add Numeric Variable"}</span>
              <button className="tb-btn ghost" onClick={() => setAddVarModal(null)}><X size={15} /></button>
            </div>
            <div className="modal-body">
              <div className="field">
                <label>Variable Name</label>
                <input
                  autoFocus
                  value={addVarModal.name}
                  placeholder={addVarModal.isText ? "e.g. Department" : "e.g. Score"}
                  onChange={(e) => setAddVarModal({ ...addVarModal, name: e.target.value })}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && addVarModal.name.trim()) {
                      const target = addVarModal;
                      setAddVarModal(null);
                      safeRun(async () => {
                        await api.addColumn(target.name.trim(), target.isText);
                        await refreshData();
                        notify(`Added variable '${target.name.trim()}'`);
                      });
                    }
                  }}
                />
              </div>
              <div className="modal-foot">
                <button className="tb-btn" onClick={() => setAddVarModal(null)}>Cancel</button>
                <button
                  className="tb-btn primary"
                  disabled={!addVarModal.name.trim()}
                  onClick={() => {
                    const target = addVarModal;
                    setAddVarModal(null);
                    safeRun(async () => {
                      await api.addColumn(target.name.trim(), target.isText);
                      await refreshData();
                      notify(`Added variable '${target.name.trim()}'`);
                    });
                  }}
                >
                  Add Variable
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* ABOUT & LEGAL DISCLAIMER MODAL */}
      {aboutOpen && (
        <div className="modal-backdrop" onClick={() => setAboutOpen(false)}>
          <div className="modal" style={{ maxWidth: 500 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-head">
              <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
                <SigmaLogo size={20} />
                About SigmaStudio
              </span>
              <button className="tb-btn ghost" onClick={() => setAboutOpen(false)}><X size={15} /></button>
            </div>
            <div className="modal-body" style={{ fontSize: 12.5, lineHeight: 1.55 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                <SigmaLogo size={44} />
                <div>
                  <strong style={{ fontSize: 15 }}>SigmaStudio Desktop v0.3.2</strong>
                  <div style={{ color: "var(--text-muted)", fontSize: 12 }}>
                    100% Pure-Rust Statistical Workbench · Tauri v2 · Apache ECharts
                  </div>
                </div>
              </div>
              <p style={{ margin: 0 }}>
                Open-source desktop statistical analysis software inspired by classic academic and quality-engineering workflows. Runs completely offline with native SPSS <code>.sav</code>, Excel <code>.xlsx</code>, CSV, and Word <code>.docx</code> support.
              </p>
              <div className="modal-hint" style={{ margin: 0 }}>
                <strong>License &amp; Warranty Disclaimer (MIT):</strong> This software is provided{" "}
                <strong>&ldquo;AS IS&rdquo;</strong>, without warranty of any kind, express or implied. Results used for
                critical, commercial, regulatory, or medical decisions must be independently verified by the user.
              </div>
              <p style={{ margin: 0, fontSize: 11.5, color: "var(--text-muted)" }}>
                <strong>Trademarks:</strong> SigmaStudio is an independent open-source project and is not affiliated with,
                sponsored by, or endorsed by IBM (SPSS) or Minitab, LLC. All third-party trademarks belong to their
                respective owners.
              </p>
              <div className="modal-foot">
                {!isWebDemo && (
                  <button
                    className="tb-btn"
                    onClick={() => {
                      setAboutOpen(false);
                      setUpdaterOpen(true);
                    }}
                  >
                    Check for Updates
                  </button>
                )}
                <button className="tb-btn primary" onClick={() => setAboutOpen(false)}>Close</button>
              </div>
            </div>
          </div>
        </div>
      )}

      {!isWebDemo && (
        <UpdaterModal open={updaterOpen} currentVersion="0.3.2" onClose={() => setUpdaterOpen(false)} />
      )}

      {toast && <div className={`toast ${toast.err ? "err" : ""}`}>{toast.msg}</div>}
    </div>
  );
}

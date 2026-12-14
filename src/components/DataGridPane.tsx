import { useEffect, useState, type Dispatch, type MutableRefObject, type RefObject, type SetStateAction } from "react";
import type { VirtualItem } from "@tanstack/react-virtual";
import type { WasmLoadState } from "../api";
import type { ColumnPeek, DatasetMetaDto, DialogKind, GridCellDto, VariableMeta } from "../types";
import { ColumnPeekBar } from "./StudyTools";

export interface CellCoord {
  r: number;
  c: number;
}

export interface GridSelection {
  anchor: CellCoord;
  focus: CellCoord;
}

export function selectionBounds(sel: GridSelection) {
  const r1 = Math.min(sel.anchor.r, sel.focus.r);
  const r2 = Math.max(sel.anchor.r, sel.focus.r);
  const c1 = Math.min(sel.anchor.c, sel.focus.c);
  const c2 = Math.max(sel.anchor.c, sel.focus.c);
  return { r1, r2, c1, c2, rows: r2 - r1 + 1, cols: c2 - c1 + 1, isSingle: r1 === r2 && c1 === c2 };
}

interface DataGridPaneProps {
  wasmLoad: WasmLoadState;
  queuedSampleLabel: string | null;
  peek: ColumnPeek | null;
  onClosePeek: () => void;
  onQuickAction: (k: DialogKind) => void;
  scrollRef: RefObject<HTMLDivElement | null>;
  meta: DatasetMetaDto | null;
  allVars: VariableMeta[];
  displayRows: number;
  displayCols: number;
  selection: GridSelection;
  setSelection: Dispatch<SetStateAction<GridSelection>>;
  editing: { r: number; c: number; val: string } | null;
  setEditing: Dispatch<SetStateAction<{ r: number; c: number; val: string } | null>>;
  commitEdit: (moveDr?: number, moveDc?: number) => Promise<void>;
  totalSize: number;
  virtualItems: VirtualItem[];
  getRowAt: (absRow: number) => GridCellDto[] | null;
  dragModeRef: MutableRefObject<null | "cell" | "row" | "col">;
  headerDraggedRef: MutableRefObject<boolean>;
  onPeekColumn: (colName: string) => void;
  onCutRange: (r1: number, c1: number, r2: number, c2: number) => void;
  onCopyRange: (r1: number, c1: number, r2: number, c2: number) => void;
  onPasteAt: (r: number, c: number) => void;
  onClearRange: (r1: number, c1: number, r2: number, c2: number) => void;
  onInsertRowAt: (r: number) => void;
  onInsertColumnAt: (c: number) => void;
}

export function DataGridPane({
  wasmLoad,
  queuedSampleLabel,
  peek,
  onClosePeek,
  onQuickAction,
  scrollRef,
  meta,
  allVars,
  displayRows,
  displayCols,
  selection,
  setSelection,
  editing,
  setEditing,
  commitEdit,
  totalSize,
  virtualItems,
  getRowAt,
  dragModeRef,
  headerDraggedRef,
  onPeekColumn,
  onCutRange,
  onCopyRange,
  onPasteAt,
  onClearRange,
  onInsertRowAt,
  onInsertColumnAt,
}: DataGridPaneProps) {
  const selBounds = selectionBounds(selection);
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number; r: number; c: number } | null>(null);
  const activeRows = meta?.total_rows ?? 0;
  const activeCols = allVars.length;

  useEffect(() => {
    if (!ctxMenu) return;
    const close = () => setCtxMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("scroll", close, true);
    };
  }, [ctxMenu]);

  const openContextMenu = (e: React.MouseEvent, r: number, c: number) => {
    e.preventDefault();
    const insideSel =
      r >= selBounds.r1 && r <= selBounds.r2 && c >= selBounds.c1 && c <= selBounds.c2;
    if (!insideSel) {
      setSelection({ anchor: { r, c }, focus: { r, c } });
    }
    const menuW = 190;
    const menuH = 225;
    const x = Math.min(e.clientX, window.innerWidth - menuW - 8);
    const y = Math.min(e.clientY, window.innerHeight - menuH - 8);
    setCtxMenu({ x: Math.max(8, x), y: Math.max(8, y), r, c });
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0 }}>
      {wasmLoad.status === "loading" && (
        <div className="wasm-load-banner" role="status" aria-live="polite">
          <span>
            Loading pure-Rust WASM engine
            {wasmLoad.total ? ` (${(wasmLoad.loaded / 1048576).toFixed(1)} / ${(wasmLoad.total / 1048576).toFixed(1)} MB)` : ""}
            {queuedSampleLabel ? ` · Queued: ${queuedSampleLabel}` : ""}
          </span>
          <div className="wasm-load-bar">
            <div className="wasm-load-fill" style={{ width: `${wasmLoad.percent ?? 25}%` }} />
          </div>
          {wasmLoad.percent !== null && <span className="status-mono">{wasmLoad.percent}%</span>}
        </div>
      )}
      <ColumnPeekBar peek={peek} onClose={onClosePeek} onQuickAction={onQuickAction} />
      <div
        className="grid-scroll"
        ref={scrollRef}
        role="grid"
        aria-label="Dataset Spreadsheet"
        aria-rowcount={displayRows}
        aria-colcount={displayCols}
      >
        <div className="grid-header-row" role="row">
          <div
            className="grid-corner"
            role="columnheader"
            title="Select all cells (Ctrl+A)"
            onClick={() => {
              const maxR = Math.max(0, (activeRows > 0 ? activeRows : displayRows) - 1);
              const maxC = Math.max(0, (activeCols > 0 ? activeCols : displayCols) - 1);
              setSelection({
                anchor: { r: 0, c: 0 },
                focus: { r: maxR, c: maxC },
              });
            }}
          >
            #
          </div>
          {Array.from({ length: displayCols }, (_, ci) => {
            const v = allVars[ci];
            const isPassiveCol = !v;
            const colInRange = ci >= selBounds.c1 && ci <= selBounds.c2 && (activeRows > 0 ? selBounds.rows >= activeRows : selBounds.rows >= displayRows);
            return (
              <div
                key={v ? v.name : `passive-col-${ci}`}
                role="columnheader"
                className={`grid-hcell ${isPassiveCol ? "passive" : ""} ${v && peek?.name === v.name ? "peek-active" : ""} ${colInRange ? "in-range" : ""}`}
                title={v ? `${v.label || v.name} — Click for Quick Peek · Drag to select columns` : "Empty variable slot — type in any cell below to activate"}
                onMouseDown={(e) => {
                  if (e.button !== 0) return;
                  dragModeRef.current = "col";
                  headerDraggedRef.current = false;
                  const maxR = Math.max(0, (activeRows > 0 ? activeRows : displayRows) - 1);
                  if (e.shiftKey) {
                    setSelection((prev) => ({ anchor: { r: 0, c: prev.anchor.c }, focus: { r: maxR, c: ci } }));
                  } else {
                    setSelection({ anchor: { r: 0, c: ci }, focus: { r: maxR, c: ci } });
                  }
                }}
                onMouseEnter={() => {
                  if (dragModeRef.current === "col") {
                    headerDraggedRef.current = true;
                    const maxR = Math.max(0, (activeRows > 0 ? activeRows : displayRows) - 1);
                    setSelection((prev) => ({ anchor: prev.anchor, focus: { r: maxR, c: ci } }));
                  }
                }}
                onClick={() => {
                  if (v && !headerDraggedRef.current) {
                    onPeekColumn(v.name);
                  }
                }}
                onContextMenu={(e) => openContextMenu(e, selection.anchor.r, ci)}
              >
                <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{v ? v.name : "var"}</span>
              </div>
            );
          })}
        </div>
        <div style={{ height: `${totalSize}px`, position: "relative" }}>
          {virtualItems.map((vr) => {
            const isPassiveRow = vr.index >= activeRows;
            const row = isPassiveRow ? null : getRowAt(vr.index);
            const rowInRange = vr.index >= selBounds.r1 && vr.index <= selBounds.r2;
            return (
              <div key={vr.key} role="row" aria-rowindex={vr.index + 1} className="grid-row" style={{ transform: `translateY(${vr.start}px)` }}>
                <div
                  role="rowheader"
                  className={`grid-rownum ${isPassiveRow ? "passive" : ""} ${rowInRange ? "in-range" : ""}`}
                  onMouseDown={(e) => {
                    if (e.button !== 0) return;
                    dragModeRef.current = "row";
                    const maxC = Math.max(0, (activeCols > 0 ? activeCols : displayCols) - 1);
                    if (e.shiftKey) {
                      setSelection((prev) => ({ anchor: { r: prev.anchor.r, c: 0 }, focus: { r: vr.index, c: maxC } }));
                    } else {
                      setSelection({ anchor: { r: vr.index, c: 0 }, focus: { r: vr.index, c: maxC } });
                    }
                  }}
                  onMouseEnter={() => {
                    if (dragModeRef.current === "row") {
                      const maxC = Math.max(0, (activeCols > 0 ? activeCols : displayCols) - 1);
                      setSelection((prev) => ({ anchor: prev.anchor, focus: { r: vr.index, c: maxC } }));
                    }
                  }}
                  onContextMenu={(e) => openContextMenu(e, vr.index, 0)}
                >
                  {vr.index + 1}
                </div>
                {Array.from({ length: displayCols }, (_, ci) => {
                  const isPassiveCell = isPassiveRow || ci >= activeCols;
                  const cell = !isPassiveCell && row ? row[ci] : null;
                  const isEdit = editing?.r === vr.index && editing?.c === ci;
                  const isAnchor = selection.anchor.r === vr.index && selection.anchor.c === ci;
                  const inRange =
                    vr.index >= selBounds.r1 &&
                    vr.index <= selBounds.r2 &&
                    ci >= selBounds.c1 &&
                    ci <= selBounds.c2;
                  const rangeCls = inRange && !selBounds.isSingle
                    ? [
                        "in-range",
                        vr.index === selBounds.r1 ? "range-top" : "",
                        vr.index === selBounds.r2 ? "range-bottom" : "",
                        ci === selBounds.c1 ? "range-left" : "",
                        ci === selBounds.c2 ? "range-right" : "",
                      ].filter(Boolean).join(" ")
                    : "";
                  return (
                    <div
                      key={ci}
                      role="gridcell"
                      aria-colindex={ci + 1}
                      aria-selected={inRange}
                      className={`grid-cell ${isPassiveCell ? "passive" : ""} ${cell?.is_numeric ? "num" : ""} ${cell?.is_labeled ? "labeled" : ""} ${rangeCls} ${isAnchor ? "selected anchor" : ""} ${isEdit ? "editing" : ""}`}
                      onMouseDown={(e) => {
                        if (e.button !== 0 || isEdit) return;
                        dragModeRef.current = "cell";
                        if (e.shiftKey) {
                          setSelection((prev) => ({ anchor: prev.anchor, focus: { r: vr.index, c: ci } }));
                        } else {
                          setSelection({ anchor: { r: vr.index, c: ci }, focus: { r: vr.index, c: ci } });
                        }
                      }}
                      onMouseEnter={() => {
                        if (dragModeRef.current === "cell") {
                          setSelection((prev) => ({ anchor: prev.anchor, focus: { r: vr.index, c: ci } }));
                        }
                      }}
                      onDoubleClick={() => setEditing({ r: vr.index, c: ci, val: cell?.raw ?? "" })}
                      onContextMenu={(e) => openContextMenu(e, vr.index, ci)}
                    >
                      {isEdit ? (
                        <input
                          className="inline-input"
                          autoFocus
                          aria-label={`Edit cell R${vr.index + 1}C${ci + 1}`}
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
                        cell ? cell.display : (!isPassiveRow && !row ? "…" : "")
                      )}
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>
      </div>

      {ctxMenu && (
        <div
          className="context-menu"
          role="menu"
          style={{ left: ctxMenu.x, top: ctxMenu.y }}
          onMouseDown={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              setCtxMenu(null);
              onCutRange(selBounds.r1, selBounds.c1, selBounds.r2, selBounds.c2);
            }}
          >
            <span>Cut</span>
            <span className="context-menu-kbd">Ctrl+X</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              setCtxMenu(null);
              onCopyRange(selBounds.r1, selBounds.c1, selBounds.r2, selBounds.c2);
            }}
          >
            <span>Copy</span>
            <span className="context-menu-kbd">Ctrl+C</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              setCtxMenu(null);
              onPasteAt(selBounds.r1, selBounds.c1);
            }}
          >
            <span>Paste</span>
            <span className="context-menu-kbd">Ctrl+V</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              setCtxMenu(null);
              onClearRange(selBounds.r1, selBounds.c1, selBounds.r2, selBounds.c2);
            }}
          >
            <span>Clear</span>
            <span className="context-menu-kbd">Del</span>
          </button>
          <div className="context-menu-sep" />
          <button
            type="button"
            className="context-menu-item"
            disabled={ctxMenu.r >= activeRows || activeCols === 0}
            onClick={() => {
              const rowIdx = ctxMenu.r;
              setCtxMenu(null);
              onInsertRowAt(rowIdx);
            }}
          >
            <span>Insert Cases</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              const colIdx = ctxMenu.c;
              setCtxMenu(null);
              onInsertColumnAt(colIdx);
            }}
          >
            <span>Insert Variable</span>
          </button>
        </div>
      )}
    </div>
  );
}

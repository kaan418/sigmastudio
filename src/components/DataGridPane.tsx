import type { Dispatch, MutableRefObject, RefObject, SetStateAction } from "react";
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
}: DataGridPaneProps) {
  const selBounds = selectionBounds(selection);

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
        aria-rowcount={meta?.total_rows ?? 0}
        aria-colcount={allVars.length}
      >
        <div className="grid-header-row" role="row">
          <div
            className="grid-corner"
            role="columnheader"
            title="Select all cells (Ctrl+A)"
            onClick={() => {
              if (!meta) return;
              setSelection({
                anchor: { r: 0, c: 0 },
                focus: { r: Math.max(0, meta.total_rows - 1), c: Math.max(0, meta.total_cols - 1) },
              });
            }}
          >
            #
          </div>
          {allVars.map((v, ci) => {
            const colInRange = ci >= selBounds.c1 && ci <= selBounds.c2 && selBounds.rows === Math.max(1, meta?.total_rows ?? 1);
            return (
              <div
                key={v.name}
                role="columnheader"
                className={`grid-hcell ${peek?.name === v.name ? "peek-active" : ""} ${colInRange ? "in-range" : ""}`}
                title={`${v.label || v.name} — Click for Quick Peek · Drag to select columns`}
                onMouseDown={(e) => {
                  if (e.button !== 0 || !meta) return;
                  dragModeRef.current = "col";
                  headerDraggedRef.current = false;
                  const maxR = Math.max(0, meta.total_rows - 1);
                  if (e.shiftKey) {
                    setSelection((prev) => ({ anchor: { r: 0, c: prev.anchor.c }, focus: { r: maxR, c: ci } }));
                  } else {
                    setSelection({ anchor: { r: 0, c: ci }, focus: { r: maxR, c: ci } });
                  }
                }}
                onMouseEnter={() => {
                  if (dragModeRef.current === "col" && meta) {
                    headerDraggedRef.current = true;
                    setSelection((prev) => ({ anchor: prev.anchor, focus: { r: Math.max(0, meta.total_rows - 1), c: ci } }));
                  }
                }}
                onClick={() => {
                  if (!headerDraggedRef.current) {
                    onPeekColumn(v.name);
                  }
                }}
              >
                <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{v.name}</span>
              </div>
            );
          })}
        </div>
        <div style={{ height: `${totalSize}px`, position: "relative" }}>
          {virtualItems.map((vr) => {
            const row = getRowAt(vr.index);
            const rowInRange = vr.index >= selBounds.r1 && vr.index <= selBounds.r2;
            return (
              <div key={vr.key} role="row" aria-rowindex={vr.index + 1} className="grid-row" style={{ transform: `translateY(${vr.start}px)` }}>
                <div
                  role="rowheader"
                  className={`grid-rownum ${rowInRange ? "in-range" : ""}`}
                  onMouseDown={(e) => {
                    if (e.button !== 0 || !meta) return;
                    dragModeRef.current = "row";
                    const maxC = Math.max(0, meta.total_cols - 1);
                    if (e.shiftKey) {
                      setSelection((prev) => ({ anchor: { r: prev.anchor.r, c: 0 }, focus: { r: vr.index, c: maxC } }));
                    } else {
                      setSelection({ anchor: { r: vr.index, c: 0 }, focus: { r: vr.index, c: maxC } });
                    }
                  }}
                  onMouseEnter={() => {
                    if (dragModeRef.current === "row" && meta) {
                      setSelection((prev) => ({ anchor: prev.anchor, focus: { r: vr.index, c: Math.max(0, meta.total_cols - 1) } }));
                    }
                  }}
                >
                  {vr.index + 1}
                </div>
                {row
                  ? row.map((cell, ci) => {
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
                          className={`grid-cell ${cell.is_numeric ? "num" : ""} ${cell.is_labeled ? "labeled" : ""} ${rangeCls} ${isAnchor ? "selected anchor" : ""} ${isEdit ? "editing" : ""}`}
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
                          onDoubleClick={() => setEditing({ r: vr.index, c: ci, val: cell.raw })}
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
                            cell.display
                          )}
                        </div>
                      );
                    })
                  : allVars.map((_, ci) => (
                      <div key={ci} role="gridcell" className="grid-cell" style={{ color: "var(--text-muted)" }}>…</div>
                    ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

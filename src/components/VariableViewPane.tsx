import { useEffect, useRef, useState } from "react";
import { Trash2 } from "lucide-react";
import type { Measure, VarType, VariableMeta } from "../types";

interface VariableViewPaneProps {
  allVars: VariableMeta[];
  dataRev: number;
  onUpdateVariable: (idx: number, updated: VariableMeta) => void;
  onOpenValueLabels: (idx: number) => void;
  onDeleteColumn: (idx: number, name: string) => void;
  onInsertVariableAt: (idx: number) => void;
  onNotify: (msg: string, err?: boolean) => void;
}

const DEFAULT_VAR_META = (name: string): VariableMeta => ({
  name,
  var_type: "Numeric",
  decimals: 2,
  label: "",
  value_labels: {},
  missing_codes: [],
  measure: "Scale",
});

export function VariableViewPane({
  allVars,
  dataRev,
  onUpdateVariable,
  onOpenValueLabels,
  onDeleteColumn,
  onInsertVariableAt,
  onNotify,
}: VariableViewPaneProps) {
  const [varFloor, setVarFloor] = useState(40);
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number; idx: number } | null>(null);
  const [copiedVar, setCopiedVar] = useState<VariableMeta | null>(null);

  const justFocusedRef = useRef<EventTarget | null>(null);

  const copyVar = (idx: number) => {
    const target = allVars[idx];
    if (!target) return null;
    setCopiedVar({ ...target, value_labels: { ...target.value_labels }, missing_codes: [...target.missing_codes] });
    navigator.clipboard.writeText(target.name).catch(() => {});
    return target;
  };
  const pasteVar = (idx: number) => {
    if (!copiedVar) return;
    const targetName = allVars[idx]?.name ?? `${copiedVar.name}_copy`;
    onUpdateVariable(idx, {
      ...copiedVar,
      name: allVars.some((item, i) => i !== idx && item.name === targetName)
        ? `${copiedVar.name}_${idx + 1}`
        : targetName,
    });
    onNotify(`Pasted variable properties at row ${idx + 1}`);
  };

  /** The row number works like a row header: click it, then Ctrl+C / Ctrl+X / Ctrl+V / Delete. */
  const onRowKeyDown = (e: React.KeyboardEvent, idx: number) => {
    const key = e.key.toLowerCase();
    const mod = e.ctrlKey || e.metaKey;
    if (!(mod && ["c", "x", "v"].includes(key)) && key !== "delete") return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (key === "v" && mod) {
      if (copiedVar) pasteVar(idx);
      else onNotify("Copy a variable first (click its row number, then Ctrl+C)", true);
      return;
    }
    const target = key === "delete" ? allVars[idx] : copyVar(idx);
    if (!target) return;
    if (key === "c") onNotify(`Copied variable '${target.name}'`);
    else onDeleteColumn(idx, target.name);
  };

  const rowHeader = (idx: number) => (
    <td
      className="status-mono var-rownum"
      tabIndex={0}
      aria-label={`Variable row ${idx + 1}`}
      title="Click, then Ctrl+C / Ctrl+V copies the variable's properties · Delete clears it"
      onKeyDown={(e) => onRowKeyDown(e, idx)}
    >
      {idx + 1}
    </td>
  );

  const isTextInput = (t: EventTarget): t is HTMLInputElement => t instanceof HTMLInputElement && t.type === "text";

  /** With nothing marked in a text field, Ctrl+C / Ctrl+X take the whole field. */
  const onCopyField = (e: React.ClipboardEvent, cut: boolean) => {
    const el = e.target;
    if (!isTextInput(el) || !el.value || el.selectionStart !== el.selectionEnd) return;
    if (!cut) {
      e.preventDefault();
      e.clipboardData.setData("text/plain", el.value);
    } else {
      el.select();
    }
  };

  const displayCount = Math.max(varFloor, allVars.length + 20);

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

  const openCtxMenu = (e: React.MouseEvent, idx: number) => {
    e.preventDefault();
    const menuW = 185;
    const menuH = 200;
    const x = Math.min(e.clientX, window.innerWidth - menuW - 8);
    const y = Math.min(e.clientY, window.innerHeight - menuH - 8);
    setCtxMenu({ x: Math.max(8, x), y: Math.max(8, y), idx });
  };
  return (
    <div
      className="var-wrap"
      onFocus={(e) => {
        justFocusedRef.current = e.target;
      }}
      onClick={(e) => {
        // First click marks the whole field, so Ctrl+C / Ctrl+V act on it; a second click places the caret.
        const el = e.target;
        if (justFocusedRef.current === el && isTextInput(el) && el.selectionStart === el.selectionEnd) el.select();
        justFocusedRef.current = null;
      }}
      onCopy={(e) => onCopyField(e, false)}
      onCut={(e) => onCopyField(e, true)}
    >
      <table className="var-table" aria-label="Variable Metadata">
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
          {Array.from({ length: displayCount }, (_, idx) => {
            const v = allVars[idx];
            if (!v) {
              return (
                <tr
                  key={`passive-var-${idx}-${dataRev}`}
                  className="passive"
                  onContextMenu={(e) => openCtxMenu(e, idx)}
                >
                  {rowHeader(idx)}
                  <td>
                    <input
                      aria-label={`Name for new variable ${idx + 1}`}
                      placeholder="New variable..."
                      defaultValue=""
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          (e.currentTarget as HTMLInputElement).blur();
                        }
                      }}
                      onBlur={(e) => {
                        const nextName = e.target.value.trim();
                        if (!nextName) return;
                        if (idx >= displayCount - 5) {
                          setVarFloor((f) => Math.max(f, idx + 40));
                        }
                        onUpdateVariable(idx, DEFAULT_VAR_META(nextName));
                      }}
                    />
                  </td>
                  <td />
                  <td />
                  <td />
                  <td />
                  <td />
                  <td />
                  <td />
                </tr>
              );
            }
            const entries = Object.entries(v.value_labels);
            return (
              <tr
                key={`${v.name}-${idx}-${dataRev}`}
                onContextMenu={(e) => openCtxMenu(e, idx)}
              >
                {rowHeader(idx)}
                <td>
                  <input
                    aria-label={`Name for variable ${idx + 1}`}
                    defaultValue={v.name}
                    onBlur={(e) => {
                      const nextName = e.target.value.trim();
                      if (nextName && nextName !== v.name) {
                        onUpdateVariable(idx, { ...v, name: nextName });
                      } else {
                        e.target.value = v.name;
                      }
                    }}
                  />
                </td>
                <td>
                  <select
                    aria-label={`Type for ${v.name}`}
                    value={v.var_type}
                    onChange={(e) => onUpdateVariable(idx, { ...v, var_type: e.target.value as VarType })}
                  >
                    <option value="Numeric">Numeric</option>
                    <option value="Text">Text</option>
                  </select>
                </td>
                <td>
                  <input
                    type="number"
                    aria-label={`Decimals for ${v.name}`}
                    min={0}
                    max={8}
                    value={v.decimals}
                    onChange={(e) => onUpdateVariable(idx, { ...v, decimals: parseInt(e.target.value, 10) || 0 })}
                  />
                </td>
                <td>
                  <input
                    aria-label={`Label for ${v.name}`}
                    defaultValue={v.label}
                    onBlur={(e) => {
                      if (e.target.value !== v.label) {
                        onUpdateVariable(idx, { ...v, label: e.target.value });
                      }
                    }}
                  />
                </td>
                <td>
                  <button
                    className="tb-btn"
                    style={{ width: "100%", justifyContent: "space-between" }}
                    onClick={() => onOpenValueLabels(idx)}
                  >
                    <span>{entries.length ? entries.slice(0, 2).map(([k, l]) => `${k}=${l}`).join(", ") : "None"}</span>
                    <span>…</span>
                  </button>
                </td>
                <td>
                  <input
                    aria-label={`Missing codes for ${v.name}`}
                    defaultValue={v.missing_codes.join(", ")}
                    placeholder="e.g. 99, -1"
                    onBlur={(e) => {
                      const codes = e.target.value.split(",").map((s) => s.trim()).filter(Boolean);
                      if (codes.join(",") !== v.missing_codes.join(",")) {
                        onUpdateVariable(idx, { ...v, missing_codes: codes });
                      }
                    }}
                  />
                </td>
                <td>
                  <select
                    aria-label={`Measure for ${v.name}`}
                    value={v.measure}
                    onChange={(e) => onUpdateVariable(idx, { ...v, measure: e.target.value as Measure })}
                  >
                    <option value="Scale">Scale</option>
                    <option value="Ordinal">Ordinal</option>
                    <option value="Nominal">Nominal</option>
                  </select>
                </td>
                <td>
                  <button
                    className="tb-btn ghost"
                    onClick={() => onDeleteColumn(idx, v.name)}
                    title={`Delete variable ${v.name}`}
                    aria-label={`Delete variable ${v.name}`}
                  >
                    <Trash2 size={14} />
                  </button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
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
            disabled={!allVars[ctxMenu.idx]}
            onClick={() => {
              const target = copyVar(ctxMenu.idx);
              setCtxMenu(null);
              if (target) onDeleteColumn(ctxMenu.idx, target.name);
            }}
          >
            <span>Cut</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            disabled={!allVars[ctxMenu.idx]}
            onClick={() => {
              const target = copyVar(ctxMenu.idx);
              setCtxMenu(null);
              if (target) onNotify(`Copied variable '${target.name}'`);
            }}
          >
            <span>Copy</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            disabled={!copiedVar}
            onClick={() => {
              setCtxMenu(null);
              pasteVar(ctxMenu.idx);
            }}
          >
            <span>Paste</span>
          </button>
          <button
            type="button"
            className="context-menu-item"
            disabled={!allVars[ctxMenu.idx]}
            onClick={() => {
              const target = allVars[ctxMenu.idx];
              setCtxMenu(null);
              if (!target) return;
              onDeleteColumn(ctxMenu.idx, target.name);
            }}
          >
            <span>Clear</span>
          </button>
          <div className="context-menu-sep" />
          <button
            type="button"
            className="context-menu-item"
            onClick={() => {
              const idx = ctxMenu.idx;
              setCtxMenu(null);
              onInsertVariableAt(idx);
            }}
          >
            <span>Insert Variable</span>
          </button>
        </div>
      )}
    </div>
  );
}

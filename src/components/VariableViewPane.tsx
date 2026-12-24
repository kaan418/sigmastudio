import { useEffect, useRef, useState, type InputHTMLAttributes } from "react";
import { Trash2 } from "lucide-react";
import type { Measure, VarType, VariableMeta } from "../types";

interface VariableViewPaneProps {
  allVars: VariableMeta[];
  onUpdateVariable: (idx: number, updated: VariableMeta) => void | Promise<void>;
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

interface CellInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "value"> {
  value: string;
  onCommit: (text: string) => void | Promise<void>;
}

/** Text field that keeps what is being typed while the table refreshes, and saves it on leaving. */
function CellInput({ value, onCommit, ...rest }: CellInputProps) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      {...rest}
      value={draft ?? value}
      onChange={(e) => setDraft(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
      onBlur={async () => {
        if (draft === null) return;
        if (draft !== value) await onCommit(draft);
        // Show the saved value, unless the field was changed again meanwhile.
        setDraft((cur) => (cur === draft ? null : cur));
      }}
    />
  );
}

/** Decimals field: every valid number is saved at once, so the arrows show their effect. */
function DecimalsInput({ value, onCommit, label }: { value: number; onCommit: (n: number) => void; label: string }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      type="number"
      aria-label={label}
      min={0}
      max={8}
      value={draft ?? value}
      onChange={(e) => {
        const text = e.target.value;
        setDraft(text);
        const n = Number(text);
        if (text !== "" && Number.isInteger(n) && n >= 0 && n <= 8 && n !== value) onCommit(n);
      }}
      onBlur={() => setDraft(null)}
    />
  );
}

/** A missing code of a numeric variable: a number, or a range such as `97 THRU 99` or `LO THRU 0`. */
function isNumericMissingCode(code: string): boolean {
  const isNum = (s: string) => s !== "" && Number.isFinite(Number(s));
  const range = /^(\S+)\s+thru\s+(\S+)$/i.exec(code);
  if (!range) return isNum(code);
  const [, lo, hi] = range;
  const openLo = /^(lo|lowest)$/i.test(lo);
  const openHi = /^(hi|highest)$/i.test(hi);
  return (openLo || isNum(lo)) && (openHi || isNum(hi)) && (openLo || openHi || Number(lo) <= Number(hi));
}

export function VariableViewPane({
  allVars,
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
    const taken = new Set(allVars.map((v) => v.name));
    let name = allVars[idx]?.name ?? `${copiedVar.name}_copy`;
    for (let n = 2; !allVars[idx] && taken.has(name); n++) name = `${copiedVar.name}_copy${n}`;
    onUpdateVariable(idx, { ...copiedVar, name });
    onNotify(`Pasted variable properties at row ${idx + 1}`);
  };

  /** The row number works like a row header: click it, then Ctrl+C / Ctrl+V / Delete. */
  const onRowKeyDown = (e: React.KeyboardEvent, idx: number) => {
    const key = e.key.toLowerCase();
    const mod = e.ctrlKey || e.metaKey;
    if (!(mod && ["c", "v"].includes(key)) && key !== "delete") return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (key === "v" && mod) {
      if (copiedVar) pasteVar(idx);
      else onNotify("Copy a variable first (click its row number, then Ctrl+C)", true);
      return;
    }
    if (key === "delete") {
      if (allVars[idx]) onDeleteColumn(idx, allVars[idx].name);
      return;
    }
    const target = copyVar(idx);
    if (target) onNotify(`Copied variable '${target.name}'`);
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
                  key={idx}
                  className="passive"
                  onContextMenu={(e) => openCtxMenu(e, idx)}
                >
                  {rowHeader(idx)}
                  <td>
                    <CellInput
                      aria-label={`Name for new variable ${idx + 1}`}
                      placeholder="New variable..."
                      value=""
                      onCommit={(text) => {
                        const nextName = text.trim();
                        if (!nextName) return;
                        if (idx >= displayCount - 5) {
                          setVarFloor((f) => Math.max(f, idx + 40));
                        }
                        return onUpdateVariable(idx, DEFAULT_VAR_META(nextName));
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
                key={idx}
                onContextMenu={(e) => openCtxMenu(e, idx)}
              >
                {rowHeader(idx)}
                <td>
                  <CellInput
                    aria-label={`Name for variable ${idx + 1}`}
                    value={v.name}
                    onCommit={(text) => {
                      const nextName = text.trim();
                      if (nextName && nextName !== v.name) return onUpdateVariable(idx, { ...v, name: nextName });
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
                  <DecimalsInput
                    label={`Decimals for ${v.name}`}
                    value={v.decimals}
                    onCommit={(n) => onUpdateVariable(idx, { ...v, decimals: n })}
                  />
                </td>
                <td>
                  <CellInput
                    aria-label={`Label for ${v.name}`}
                    value={v.label}
                    onCommit={(text) => onUpdateVariable(idx, { ...v, label: text })}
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
                  <CellInput
                    aria-label={`Missing codes for ${v.name}`}
                    value={v.missing_codes.join(", ")}
                    placeholder="e.g. 99, -1"
                    title="Codes that count as missing, separated by commas. A range is written 97 THRU 99."
                    onCommit={(text) => {
                      const codes = text.split(",").map((s) => s.trim()).filter(Boolean);
                      if (codes.join(",") === v.missing_codes.join(",")) return;
                      const bad = v.var_type === "Numeric" && codes.find((c) => !isNumericMissingCode(c));
                      if (bad) {
                        onNotify(`'${bad}' is not a number. A range is written 97 THRU 99.`, true);
                        return;
                      }
                      return onUpdateVariable(idx, { ...v, missing_codes: codes });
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

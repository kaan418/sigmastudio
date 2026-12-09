import { Trash2 } from "lucide-react";
import type { Measure, VarType, VariableMeta } from "../types";

interface VariableViewPaneProps {
  allVars: VariableMeta[];
  dataRev: number;
  onUpdateVariable: (idx: number, updated: VariableMeta) => void;
  onOpenValueLabels: (idx: number) => void;
  onDeleteColumn: (idx: number, name: string) => void;
}

export function VariableViewPane({
  allVars,
  dataRev,
  onUpdateVariable,
  onOpenValueLabels,
  onDeleteColumn,
}: VariableViewPaneProps) {
  return (
    <div className="var-wrap">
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
          {allVars.map((v, idx) => {
            const entries = Object.entries(v.value_labels);
            return (
              <tr key={`${v.name}-${idx}-${dataRev}`}>
                <td className="status-mono">{idx + 1}</td>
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
    </div>
  );
}

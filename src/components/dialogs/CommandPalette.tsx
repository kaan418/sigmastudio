import { useEffect, useState } from "react";
import type { DialogKind } from "../../types";
import { ANALYSIS_CATALOG } from "./catalog";

export function AlphaPicker({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const num = parseFloat(value);
  const valid = !Number.isNaN(num) && num > 0 && num < 0.5;
  const pctVal = (1 - num) * 100;
  const ciPct = valid
    ? Math.abs(pctVal - Math.round(pctVal)) < 1e-6
      ? String(Math.round(pctVal))
      : pctVal.toFixed(1)
    : "—";
  return (
    <div className="alpha-picker">
      <div className="alpha-picker-head">
        <label>Significance Level (α) / Confidence Level</label>
        <span className="alpha-ci-tag">{valid ? `${ciPct}% CI` : "0 < α < 0.5"}</span>
      </div>
      <div className="alpha-picker-row">
        {[
          { a: "0.01", lbl: "0.01 (99%)" },
          { a: "0.05", lbl: "0.05 (95%)" },
          { a: "0.10", lbl: "0.10 (90%)" },
        ].map((p) => (
          <button
            key={p.a}
            type="button"
            className={`alpha-pill ${Math.abs(num - parseFloat(p.a)) < 1e-6 ? "active" : ""}`}
            onClick={() => onChange(p.a)}
          >
            {p.lbl}
          </button>
        ))}
        <div className="alpha-custom-wrap">
          <span>α =</span>
          <input
            type="number"
            step="0.005"
            min="0.0001"
            max="0.49"
            value={value}
            onChange={(e) => onChange(e.target.value)}
            title="Enter any custom α (e.g. 0.02, 0.025, 0.001)"
          />
        </div>
      </div>
    </div>
  );
}

interface PaletteProps {
  open: boolean;
  onClose: () => void;
  onSelect: (kind: Exclude<DialogKind, null | "value_labels">) => void;
}

export function CommandPalette({ open, onClose, onSelect }: PaletteProps) {
  const [query, setQuery] = useState("");
  useEffect(() => {
    if (open) setQuery("");
  }, [open]);

  if (!open) return null;
  const q = query.trim().toLowerCase();
  const filtered = q
    ? ANALYSIS_CATALOG.filter(
        (it) =>
          it.label.toLowerCase().includes(q) ||
          it.category.toLowerCase().includes(q) ||
          it.keywords.toLowerCase().includes(q)
      )
    : ANALYSIS_CATALOG;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="cmd-palette" onClick={(e) => e.stopPropagation()}>
        <input
          className="cmd-input"
          autoFocus
          placeholder={`Search all ${ANALYSIS_CATALOG.length} analyses, graphs, Merge/Join, Split File & transforms...`}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            if (e.key === "Enter" && filtered.length > 0) {
              onSelect(filtered[0].kind);
              onClose();
            }
          }}
        />
        <div className="cmd-list">
          {filtered.length === 0 && (
            <div style={{ padding: 14, color: "var(--text-muted)", textAlign: "center" }}>
              No matching command found.
            </div>
          )}
          {filtered.map((item) => (
            <button
              key={item.kind}
              className="cmd-row"
              onClick={() => {
                onSelect(item.kind);
                onClose();
              }}
            >
              <span>{item.label}</span>
              <span className="cmd-cat">{item.category}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

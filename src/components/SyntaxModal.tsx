import { useEffect, useState } from "react";
import { Play, Terminal, X } from "lucide-react";
import { api } from "../api";
import type { ApplyRecipeDto } from "../types";

interface SyntaxModalProps {
  open: boolean;
  onClose: () => void;
  onExecuted: (dto: ApplyRecipeDto, replaceOutputs: boolean) => Promise<void>;
  notify: (msg: string, err?: boolean) => void;
}

const PRESET_TEMPLATES: { label: string; script: string }[] = [
  {
    label: "Insurance Claims Pipeline",
    script: `# Insurance Claims: Compute, Filter, Descriptives, T-Test & OLS
COMPUTE Loss_Ratio = Claim_Amount / Premium
FILTER Policy_Type == Comprehensive
DESCRIPTIVES Claim_Amount Premium Loss_Ratio
TTEST Claim_Amount BY Gender
REGRESSION Claim_Amount ~ Age Premium Vehicle_Age
FILTER CLEAR`,
  },
  {
    label: "2^k DoE & Weibull Quick Syntax",
    script: `# Example Quality & Reliability Syntax
# Replace column names with your active dataset columns
DOE Yield ~ Temp Pressure Catalyst /ORDER=2
WEIBULL Failure_Hours /EVENT=Status:1`,
  },
  {
    label: "Data Cleaning & PCA",
    script: `# Clean missing/whitespace, standardize & run PCA
IMPUTE Claim_Amount /STRATEGY=median
NORMALITY Claim_Amount
PCA Age Claim_Amount Premium /NFACTORS=2 /VARIMAX=true
CORR Age Claim_Amount Premium`,
  },
];

export function SyntaxModal({ open, onClose, onExecuted, notify }: SyntaxModalProps) {
  const [script, setScript] = useState(PRESET_TEMPLATES[0].script);
  const [stopOnError, setStopOnError] = useState(true);
  const [replaceOutputs, setReplaceOutputs] = useState(false);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [lastReport, setLastReport] = useState<ApplyRecipeDto["report"] | null>(null);

  useEffect(() => {
    if (!open) return;
    setErrorMsg(null);
  }, [open]);

  if (!open) return null;

  const handleRun = async () => {
    if (!script.trim()) {
      setErrorMsg("Enter at least one syntax command.");
      return;
    }
    setBusy(true);
    setErrorMsg(null);
    try {
      const dto = await api.runSyntaxScript(script, stopOnError);
      setLastReport(dto.report);
      await onExecuted(dto, replaceOutputs);
      if (dto.report.aborted) {
        setErrorMsg("Execution aborted on first error (dataset rolled back atomically).");
      }
    } catch (e) {
      const msg = String(e);
      setErrorMsg(msg);
      notify(msg, true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 780 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Terminal size={16} />
            SigmaStudio Syntax / Script Runner
          </span>
          <button className="tb-btn ghost" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <div className="modal-hint" style={{ marginBottom: 8 }}>
            Run reproducible SPSS/Minitab-style command scripts offline. Transform errors roll back the dataset atomically when rollback is enabled.
          </div>

          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
            <span style={{ fontSize: 11.5, color: "var(--text-muted)", fontWeight: 600 }}>Templates:</span>
            {PRESET_TEMPLATES.map((tpl) => (
              <button
                key={tpl.label}
                type="button"
                className="tb-btn"
                style={{ fontSize: 11.5, height: 26 }}
                onClick={() => {
                  setScript(tpl.script);
                  setErrorMsg(null);
                  setLastReport(null);
                }}
              >
                {tpl.label}
              </button>
            ))}
          </div>

          <div className="field" style={{ marginTop: 8 }}>
            <label>Syntax Commands (comments start with # or *)</label>
            <textarea
              className="syntax-editor"
              rows={11}
              spellCheck={false}
              value={script}
              onChange={(e) => setScript(e.target.value)}
              placeholder="# Enter commands, e.g.&#10;COMPUTE Z = X * 2&#10;DESCRIPTIVES X Z&#10;REGRESSION Y ~ X1 X2"
            />
          </div>

          <div className="modal-hint" style={{ fontSize: 11.5, marginTop: 4 }}>
            <strong>Supported:</strong>{" "}
            <code>COMPUTE col = expr</code> · <code>FILTER col == val</code> / <code>FILTER CLEAR</code> ·{" "}
            <code>SPLIT col</code> / <code>SPLIT OFF</code> · <code>SORT col [ASC|DESC]</code> ·{" "}
            <code>IMPUTE col /STRATEGY=mean|median</code> · <code>DESCRIPTIVES</code> · <code>FREQUENCIES</code> ·{" "}
            <code>NORMALITY</code> · <code>TTEST y BY grp</code> · <code>ANOVA y BY grp</code> ·{" "}
            <code>CORR</code> · <code>REGRESSION y ~ x1 x2</code> · <code>LOGISTIC y ~ x1 x2</code> ·{" "}
            <code>PCA cols</code> · <code>KMEANS cols /K=3</code> · <code>IMR col</code> · <code>XBARR col /SUBGROUP=5</code> ·{" "}
            <code>CAPABILITY col /LSL=.. /USL=..</code> · <code>DOE y ~ f1 f2 /ORDER=2</code> ·{" "}
            <code>WEIBULL t /EVENT=col:1</code>
          </div>

          <div style={{ display: "flex", gap: 16, flexWrap: "wrap", marginTop: 4 }}>
            <label className="check-item">
              <input
                type="checkbox"
                checked={stopOnError}
                onChange={(e) => setStopOnError(e.target.checked)}
              />
              <span>Stop &amp; rollback dataset on first error</span>
            </label>
            <label className="check-item">
              <input
                type="checkbox"
                checked={replaceOutputs}
                onChange={(e) => setReplaceOutputs(e.target.checked)}
              />
              <span>Replace current Output pane instead of prepending</span>
            </label>
          </div>

          {errorMsg && (
            <div className="modal-hint" style={{ borderColor: "#dc2626", color: "#dc2626" }}>
              {errorMsg}
            </div>
          )}

          {lastReport && (
            <div style={{ maxHeight: 150, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
              {lastReport.step_reports.map((st) => (
                <div
                  key={st.step_index}
                  className={`recipe-report-row ${st.ok ? "ok" : "err"}`}
                >
                  <span>
                    Step {st.step_index + 1}: <strong>{st.label}</strong>
                  </span>
                  <span>{st.ok ? "OK" : st.message}</span>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button className="tb-btn" onClick={onClose} disabled={busy}>
            Close
          </button>
          <button className="tb-btn primary" onClick={handleRun} disabled={busy}>
            <Play size={13} />
            {busy ? "Running..." : "Run Script"}
          </button>
        </div>
      </div>
    </div>
  );
}

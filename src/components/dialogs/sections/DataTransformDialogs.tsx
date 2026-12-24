import { TransferBox } from "../../TransferBox";
import type { DialogKind } from "../../../types";
import type { DialogFormState } from "../dialogState";

export function DataTransformDialogs({ dialog, s }: { dialog: Exclude<DialogKind, null>; s: DialogFormState }) {
  const {
    allNames, numNames, meta, selCols, setSelCols, colA, setColA, grpCol, setGrpCol,
    trTarget, setTrTarget, trFormula, setTrFormula, trRules, setTrRules, trAsc, setTrAsc,
    trOp, setTrOp, trVal, setTrVal, trStrat, setTrStrat, trConst, setTrConst,
    findTxt, setFindTxt, replTxt, setReplTxt, stackValName, setStackValName, stackGrpName, setStackGrpName,
    revMin, setRevMin, revMax, setRevMax, revInPlace, setRevInPlace,
    mergeFile, mergeMode, setMergeMode, mergeLeftKey, setMergeLeftKey, mergeRightKey, setMergeRightKey,
    vlMap, setVlMap, vlCode, setVlCode, vlText, setVlText,
    outMethod, setOutMethod, outThresh, setOutThresh, outAction, setOutAction,
    txtTrim, setTxtTrim, txtCollapse, setTxtCollapse, txtCase, setTxtCase,
    splitDelim, setSplitDelim, splitMaxParts, setSplitMaxParts, splitTrim, setSplitTrim, textNames,
    pickMergeFile, clearActiveSelectCases,
  } = s;

  return (
    <>
      {dialog === "d_split_file" && (
        <>
          <div className="modal-hint">Split File: when enabled, EVERY analysis (Descriptives, Frequencies, t-Tests, Regression, Graphs…) runs separately for each subgroup (e.g. Male / Female).</div>
          <div className="field">
            <label>Split Grouping Variable</label>
            <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
              <option value="">(Off — Analyze all cases together)</option>
              {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
        </>
      )}

      {dialog === "d_select_cases" && (
        <>
          <div className="modal-hint">Non-destructive active filter: analyses run ONLY on matching rows while your full dataset stays untouched. Clear anytime from the toolbar pill.</div>
          <div className="field-row">
            <div className="field"><label>Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Condition</label>
              <select value={trOp} onChange={(e) => setTrOp(e.target.value)}>
                <option value="==">Equals (==)</option>
                <option value="!=">Not Equals (!=)</option>
                <option value=">">Greater Than (&gt;)</option>
                <option value=">=">Greater or Equal (&gt;=)</option>
                <option value="<">Less Than (&lt;)</option>
                <option value="<=">Less or Equal (&lt;=)</option>
                <option value="contains">Contains Text</option>
                <option value="not_missing">Is Not Missing</option>
                <option value="is_missing">Is Missing</option>
              </select>
            </div>
          </div>
          {trOp !== "not_missing" && trOp !== "is_missing" && (
            <div className="field"><label>Value (Code, Number, or Value Label)</label><input value={trVal} onChange={(e) => setTrVal(e.target.value)} /></div>
          )}
        </>
      )}

      {dialog === "d_merge_external" && (
        <>
          <div className="modal-hint">
            Merge columns from an external <code>.csv</code>, <code>.xlsx</code>, <code>.sav</code>, or <code>.sigma</code> file by matching key IDs (Left/Inner Join), or append rows vertically. Undo supported.
          </div>
          <div className="field">
            <label>External Data File</label>
            <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <button type="button" className="tb-btn primary" onClick={pickMergeFile}>
                Choose External File...
              </button>
              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                {mergeFile
                  ? `${mergeFile.file_name} (${mergeFile.n_rows} rows × ${mergeFile.variables.length} vars)`
                  : "No file selected yet"}
              </span>
            </div>
          </div>
          <div className="field">
            <label>Merge Operation</label>
            <select value={mergeMode} onChange={(e) => setMergeMode(e.target.value as "left_join" | "inner_join" | "append")}>
              <option value="left_join">Left Join — Keep all current rows, add matching columns</option>
              <option value="inner_join">Inner Join — Keep only rows whose key exists in both files</option>
              <option value="append">Append Rows — Stack external rows below current dataset</option>
            </select>
          </div>
          {mergeMode !== "append" && (
            <div className="field-row">
              <div className="field">
                <label>Current Dataset Key Column</label>
                <select value={mergeLeftKey} onChange={(e) => setMergeLeftKey(e.target.value)}>
                  {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
              <div className="field">
                <label>External File Key Column</label>
                <select value={mergeRightKey} onChange={(e) => setMergeRightKey(e.target.value)} disabled={!mergeFile}>
                  {(mergeFile?.variables ?? []).map((n) => <option key={n} value={n}>{n}</option>)}
                </select>
              </div>
            </div>
          )}
        </>
      )}

      {dialog === "t_compute" && (
        <>
          <div className="modal-hint">Create a new numeric column from a formula (+ - * / ^ ( ), abs, sqrt, ln, log10, exp, round). A name with spaces works as it is, or in brackets: <code>[Exam Score] * 2</code>.</div>
          <div className="field"><label>Target Variable Name</label><input value={trTarget} placeholder="Name of the new column" onChange={(e) => setTrTarget(e.target.value)} /></div>
          <div className="field"><label>Formula Expression</label><input value={trFormula} placeholder="Weight / (Height / 100)^2" onChange={(e) => setTrFormula(e.target.value)} /></div>
          <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>Available numeric columns: {numNames.join(", ")}</div>
        </>
      )}

      {dialog === "t_recode" && (
        <>
          <div className="modal-hint">Map discrete values or numeric ranges (one rule per line: <code>old -&gt; new</code> or <code>min..max -&gt; label</code>). <code>ELSE -&gt; x</code> covers all other values; nothing after the arrow makes a value missing.</div>
          <div className="field-row">
            <div className="field"><label>Source Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Target Column Name</label><input value={trTarget} placeholder="Name of the new column" onChange={(e) => setTrTarget(e.target.value)} /></div>
          </div>
          <div className="field"><label>Recode Rules</label><textarea rows={4} placeholder={"1 -> Low\n2..3 -> High\nELSE -> Other"} style={{ padding: 8, borderRadius: 6, border: "1px solid var(--border-strong)", background: "var(--surface)", color: "var(--text)", fontFamily: "Consolas, monospace" }} value={trRules} onChange={(e) => setTrRules(e.target.value)} /></div>
        </>
      )}

      {dialog === "t_reverse_code" && (
        <>
          <div className="modal-hint">Reverse-codes Likert / survey items via <code>(Min + Max) − x</code> (e.g. 1–5 becomes 5–1) while preserving missing codes. Undo supported.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Items to Reverse Code" />
          <div className="field-row">
            <div className="field"><label>Scale Minimum</label><input type="number" step="any" value={revMin} onChange={(e) => setRevMin(e.target.value)} /></div>
            <div className="field"><label>Scale Maximum</label><input type="number" step="any" value={revMax} onChange={(e) => setRevMax(e.target.value)} /></div>
          </div>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("5"); }}>1–5 Likert</button>
            <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("7"); }}>1–7 Likert</button>
            <button type="button" className="tb-btn" onClick={() => { setRevMin("0"); setRevMax("4"); }}>0–4 Scale</button>
            <button type="button" className="tb-btn" onClick={() => { setRevMin("1"); setRevMax("10"); }}>1–10 Scale</button>
          </div>
          <div className="check-row">
            <label><input type="checkbox" checked={revInPlace} onChange={(e) => setRevInPlace(e.target.checked)} /> Overwrite columns in-place (unchecked creates <code>REV_&lt;var&gt;</code>)</label>
          </div>
        </>
      )}

      {dialog === "t_sort" && (
        <>
          <div className="modal-hint">Sort all rows in the dataset by a column (Undo supported).</div>
          <div className="field-row">
            <div className="field"><label>Sort By Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Direction</label><select value={trAsc ? "asc" : "desc"} onChange={(e) => setTrAsc(e.target.value === "asc")}><option value="asc">Ascending</option><option value="desc">Descending</option></select></div>
          </div>
        </>
      )}

      {dialog === "t_find_replace" && (
        <>
          <div className="modal-hint">Search and replace values across one column or the entire dataset (Undo supported).</div>
          <div className="field">
            <label>Scope Column</label>
            <select value={colA} onChange={(e) => setColA(e.target.value)}>
              <option value="">(All Columns)</option>
              {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
          <div className="field-row">
            <div className="field"><label>Find</label><input value={findTxt} onChange={(e) => setFindTxt(e.target.value)} placeholder="Text or number" /></div>
            <div className="field"><label>Replace With</label><input value={replTxt} onChange={(e) => setReplTxt(e.target.value)} placeholder="Replacement" /></div>
          </div>
        </>
      )}

      {dialog === "t_remove_dups" && (
        <>
          <div className="modal-hint">Removes duplicate rows based on selected columns (leave empty to match across all columns).</div>
          <TransferBox available={allNames} selected={selCols} onChange={setSelCols} rightTitle="Key Columns (Empty = All)" />
        </>
      )}

      {dialog === "t_outliers" && (
        <>
          <div className="modal-hint">Detects univariate outliers via Tukey IQR fences, Z-score, or robust Median Absolute Deviation (MAD) and either flags (<code>OUT_&lt;var&gt;</code>), removes rows, sets to missing, or winsorizes. Undo supported.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Numeric Variables" />
          <div className="field-row">
            <div className="field">
              <label>Detection Method</label>
              <select
                value={outMethod}
                onChange={(e) => {
                  const m = e.target.value as "iqr" | "zscore" | "mad";
                  setOutMethod(m);
                  setOutThresh(m === "iqr" ? "1.5" : m === "zscore" ? "3.0" : "3.5");
                }}
              >
                <option value="iqr">Tukey IQR Fences (Q1 − k·IQR, Q3 + k·IQR)</option>
                <option value="zscore">Z-Score (Mean ± k·SD)</option>
                <option value="mad">Robust MAD Modified Z-Score (Median ± k·MAD/0.6745)</option>
              </select>
            </div>
            <div className="field">
              <label>Threshold Multiplier (k)</label>
              <input type="number" step="any" min="0.01" value={outThresh} onChange={(e) => setOutThresh(e.target.value)} />
            </div>
          </div>
          <div className="field">
            <label>Action</label>
            <select value={outAction} onChange={(e) => setOutAction(e.target.value as "flag" | "filter_remove" | "set_missing" | "winsorize")}>
              <option value="flag">Create Outlier Flag Column (OUT_&lt;var&gt;: 0 = Normal, 1 = Outlier)</option>
              <option value="filter_remove">Remove Rows Containing Outliers</option>
              <option value="set_missing">Replace Outlier Cells with Missing</option>
              <option value="winsorize">Winsorize (Clamp Outliers to Fence Bounds)</option>
            </select>
          </div>
        </>
      )}

      {dialog === "t_clean_text" && (
        <>
          <div className="modal-hint">Cleans Text columns in-place: trims leading/trailing spaces, collapses internal whitespace runs, and normalizes letter casing while preserving missing codes. Undo supported.</div>
          {textNames.length === 0 ? (
            <div className="modal-hint">No Text variables found in the current dataset.</div>
          ) : (
            <TransferBox available={textNames} selected={selCols} onChange={setSelCols} rightTitle="Text Columns to Clean" />
          )}
          <div className="check-row">
            <label><input type="checkbox" checked={txtTrim} onChange={(e) => setTxtTrim(e.target.checked)} /> Trim leading/trailing spaces</label>
            <label><input type="checkbox" checked={txtCollapse} onChange={(e) => setTxtCollapse(e.target.checked)} /> Collapse multiple spaces</label>
          </div>
          <div className="field">
            <label>Case Normalization</label>
            <select value={txtCase} onChange={(e) => setTxtCase(e.target.value as "none" | "lower" | "upper" | "title")}>
              <option value="none">(Keep Original Case)</option>
              <option value="title">Title Case (e.g. North America)</option>
              <option value="lower">lowercase</option>
              <option value="upper">UPPERCASE</option>
            </select>
          </div>
        </>
      )}

      {dialog === "t_split_col" && (
        <>
          <div className="modal-hint">Splits one column into multiple Text columns (<code>&lt;col&gt;_Part1…PartK</code>) around a delimiter. Undo supported.</div>
          <div className="field-row">
            <div className="field">
              <label>Source Column</label>
              <select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select>
            </div>
            <div className="field">
              <label>Delimiter</label>
              <input value={splitDelim} onChange={(e) => setSplitDelim(e.target.value)} placeholder=", or ; or -" />
            </div>
            <div className="field">
              <label>Max Parts (2–20)</label>
              <input type="number" min={2} max={20} value={splitMaxParts} onChange={(e) => setSplitMaxParts(e.target.value)} />
            </div>
          </div>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            <button type="button" className="tb-btn" onClick={() => setSplitDelim(",")}>Comma (,)</button>
            <button type="button" className="tb-btn" onClick={() => setSplitDelim(";")}>Semicolon (;)</button>
            <button type="button" className="tb-btn" onClick={() => setSplitDelim("-")}>Hyphen (-)</button>
            <button type="button" className="tb-btn" onClick={() => setSplitDelim(" ")}>Space</button>
            <button type="button" className="tb-btn" onClick={() => setSplitDelim("|")}>Pipe (|)</button>
          </div>
          <div className="check-row">
            <label><input type="checkbox" checked={splitTrim} onChange={(e) => setSplitTrim(e.target.checked)} /> Trim whitespace from split parts</label>
          </div>
        </>
      )}

      {(dialog === "t_standardize" || dialog === "t_rank" || dialog === "t_ln" || dialog === "t_sqrt") && (
        <>
          <div className="modal-hint">
            {dialog === "t_standardize" && "Creates standardized Z-Score columns (Z_<var>) with mean = 0 and SD = 1."}
            {dialog === "t_rank" && "Assigns average ranks (RANK_<var>) to each selected numeric variable."}
            {dialog === "t_ln" && "Applies Natural Logarithm ln(x) creating LN_<var> columns."}
            {dialog === "t_sqrt" && "Applies Square Root √x creating SQRT_<var> columns."}
          </div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Transform" />
        </>
      )}

      {dialog === "t_impute" && (
        <>
          <div className="modal-hint">Fills missing cells with column Mean, Median, or a constant value.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Impute" />
          <div className="field-row">
            <div className="field"><label>Strategy</label><select value={trStrat} onChange={(e) => setTrStrat(e.target.value)}><option value="mean">Column Mean</option><option value="median">Column Median</option><option value="constant">Constant Value</option></select></div>
            {trStrat === "constant" && <div className="field"><label>Constant Value</label><input type="number" step="any" value={trConst} onChange={(e) => setTrConst(e.target.value)} /></div>}
          </div>
        </>
      )}

      {dialog === "t_stack" && (
        <>
          <div className="modal-hint">Stacks multiple numeric columns into two long-format columns (Group + Value). Undo restores original table.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Columns to Stack (≥2)" />
          <div className="field-row">
            <div className="field"><label>Group Column Name</label><input value={stackGrpName} onChange={(e) => setStackGrpName(e.target.value)} /></div>
            <div className="field"><label>Value Column Name</label><input value={stackValName} onChange={(e) => setStackValName(e.target.value)} /></div>
          </div>
        </>
      )}

      {dialog === "t_unstack" && (
        <>
          <div className="modal-hint">Splits one numeric column into separate wide columns by a grouping variable (Undo supported).</div>
          <div className="field-row">
            <div className="field"><label>Numeric Value Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Grouping Column</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "t_aggregate" && (
        <>
          <div className="modal-hint">Summarizes the dataset into one row per group with N, Mean, and SD for each chosen numeric variable (Undo supported).</div>
          <div className="field"><label>Break (Grouping) Variable</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Variables to Summarize" />
        </>
      )}

      {dialog === "value_labels" && (
        <>
          <div className="modal-hint">Map numeric/text codes (e.g. 1, 2) to readable labels (e.g. Male, Female).</div>
          <div className="field-row">
            <div className="field"><label>Code</label><input value={vlCode} onChange={(e) => setVlCode(e.target.value)} placeholder="1" /></div>
            <div className="field"><label>Label</label><input value={vlText} onChange={(e) => setVlText(e.target.value)} placeholder="Male" /></div>
          </div>
          <button type="button" className="tb-btn" onClick={() => { if (!vlCode.trim() || !vlText.trim()) return; setVlMap((p) => ({ ...p, [vlCode.trim()]: vlText.trim() })); setVlCode(""); setVlText(""); }}>+ Add Mapping</button>
          <div style={{ maxHeight: 160, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
            {Object.entries(vlMap).map(([k, l]) => (
              <div key={k} style={{ display: "flex", justifyContent: "space-between", padding: "4px 8px", border: "1px solid var(--border)", borderRadius: 6 }}>
                <span><strong>{k}</strong> → {l}</span>
                <button type="button" className="tb-btn" onClick={() => setVlMap((p) => { const c = { ...p }; delete c[k]; return c; })}>Remove</button>
              </div>
            ))}
          </div>
        </>
      )}
    </>
  );
}

import { TransferBox } from "../../TransferBox";
import type { DialogKind } from "../../../types";
import type { DialogFormState } from "../dialogState";

export function DescriptiveGraphDialogs({ dialog, s }: { dialog: Exclude<DialogKind, null>; s: DialogFormState }) {
  const {
    allNames, numNames, selCols, setSelCols, colA, setColA, colB, setColB, grpCol, setGrpCol,
    descMetrics, setDescMetrics, freqChart, setFreqChart, freqDisplayTables, setFreqDisplayTables,
    freqStats, setFreqStats, tsMa, setTsMa, tsFc, setTsFc,
  } = s;

  return (
    <>
      {dialog === "descriptives" && (
        <>
          <div className="modal-hint">Pick exactly which statistics to include (Mean, SD, Median, Mode, Quartiles, Skewness, Kurtosis…) and optionally break down by group.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} />
          <div className="field">
            <label>Group By (Optional — e.g. Gender for Male / Female breakdown)</label>
            <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
              <option value="">(None — Overall Statistics)</option>
              {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
          <details className="opt-panel" open>
            <summary>Statistics to Display ({descMetrics.length} selected)</summary>
            <div className="opt-panel-body">
              <div className="opt-actions">
                <button type="button" className="tb-btn" onClick={() => setDescMetrics(["min", "max", "mean", "std"])}>Defaults</button>
                <button type="button" className="tb-btn" onClick={() => setDescMetrics(["min", "max", "range", "sum", "mean", "se_mean", "std", "var", "median", "mode", "quartiles", "iqr", "skew", "kurt", "missing"])}>Select All</button>
                <button type="button" className="tb-btn" onClick={() => setDescMetrics([])}>Clear</button>
              </div>
              <div className="opt-grid">
                {[
                  ["mean", "Mean"],
                  ["std", "Std. Deviation"],
                  ["min", "Minimum"],
                  ["max", "Maximum"],
                  ["median", "Median"],
                  ["mode", "Mode"],
                  ["var", "Variance"],
                  ["se_mean", "SE Mean"],
                  ["range", "Range"],
                  ["sum", "Sum"],
                  ["quartiles", "Q1 & Q3"],
                  ["iqr", "IQR"],
                  ["skew", "Skewness"],
                  ["kurt", "Kurtosis"],
                  ["missing", "Missing Count"],
                ].map(([key, label]) => (
                  <label key={key}>
                    <input
                      type="checkbox"
                      checked={descMetrics.includes(key)}
                      onChange={(e) =>
                        setDescMetrics((prev) => (e.target.checked ? [...prev, key] : prev.filter((x) => x !== key)))
                      }
                    />
                    <span>{label}</span>
                  </label>
                ))}
              </div>
            </div>
          </details>
        </>
      )}

      {dialog === "frequencies" && (
        <>
          <div className="modal-hint">Counts frequencies, percentages, and cumulative totals using 1 ⇄ A Value Labels — with optional summary statistics and charts.</div>
          <TransferBox available={allNames} selected={selCols} onChange={setSelCols} />
          <div className="field-row">
            <div className="field">
              <label>Chart Type</label>
              <select value={freqChart} onChange={(e) => setFreqChart(e.target.value as "bar" | "pie" | "histogram" | "none")}>
                <option value="bar">Bar Chart</option>
                <option value="pie">Pie Chart</option>
                <option value="histogram">Histogram</option>
                <option value="none">None (Tables Only)</option>
              </select>
            </div>
            <div className="field">
              <label>Group By (Optional)</label>
              <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                <option value="">(None — Overall)</option>
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          <div className="check-row">
            <label><input type="checkbox" checked={freqDisplayTables} onChange={(e) => setFreqDisplayTables(e.target.checked)} /> Display frequency tables</label>
          </div>
          <details className="opt-panel">
            <summary>Statistics... (Optional{freqStats.length ? ` — ${freqStats.length} selected` : ""})</summary>
            <div className="opt-panel-body">
              <div className="opt-actions">
                <button type="button" className="tb-btn" onClick={() => setFreqStats(["mean", "median", "mode", "std", "min", "max"])}>Common</button>
                <button type="button" className="tb-btn" onClick={() => setFreqStats(["mean", "median", "mode", "sum", "std", "var", "range", "min", "max", "se_mean", "quartiles", "skew", "kurt"])}>Select All</button>
                <button type="button" className="tb-btn" onClick={() => setFreqStats([])}>Clear</button>
              </div>
              <div className="opt-grid">
                {[
                  ["mean", "Mean"],
                  ["median", "Median"],
                  ["mode", "Mode"],
                  ["sum", "Sum"],
                  ["std", "Std. Deviation"],
                  ["var", "Variance"],
                  ["range", "Range"],
                  ["min", "Minimum"],
                  ["max", "Maximum"],
                  ["se_mean", "SE Mean"],
                  ["quartiles", "Q1 & Q3"],
                  ["skew", "Skewness"],
                  ["kurt", "Kurtosis"],
                ].map(([key, label]) => (
                  <label key={key}>
                    <input
                      type="checkbox"
                      checked={freqStats.includes(key)}
                      onChange={(e) =>
                        setFreqStats((prev) => (e.target.checked ? [...prev, key] : prev.filter((x) => x !== key)))
                      }
                    />
                    <span>{label}</span>
                  </label>
                ))}
              </div>
            </div>
          </details>
        </>
      )}

      {(dialog === "normality" || dialog === "graphical_summary" || dialog === "imr_chart" || dialog === "g_histogram" || dialog === "g_dotplot" || dialog === "g_pp" || dialog === "g_qq") && (
        <>
          <div className="modal-hint">
            {dialog === "normality" && "Runs Shapiro-Wilk, Anderson-Darling, and Kolmogorov-Smirnov tests with Histogram & Normal Q-Q Plot."}
            {dialog === "graphical_summary" && "Produces a comprehensive Graphical Summary with Anderson-Darling normality test, CIs, Histogram, and Boxplot."}
            {dialog === "imr_chart" && "Builds Individuals (I) and Moving Range (MR) SPC Control Charts flagging out-of-control points."}
            {dialog === "g_histogram" && "Draws a Histogram overlaid with the fitted Normal bell curve."}
            {dialog === "g_dotplot" && "Draws a stacked dotplot showing individual observations."}
            {dialog === "g_pp" && "Normal P-P Plot comparing observed cumulative probabilities against the Normal CDF."}
            {dialog === "g_qq" && "Normal Q-Q Plot comparing sample quantiles against theoretical Normal quantiles."}
          </div>
          <div className="field">
            <label>Numeric Variable</label>
            <select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select>
          </div>
        </>
      )}

      {dialog === "g_boxplot" && (
        <>
          <div className="modal-hint">Displays quartiles, median, and spread overall or side-by-side across subgroups.</div>
          <div className="field-row">
            <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Group By (Optional)</label>
              <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                <option value="">(None — Single Boxplot)</option>
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
        </>
      )}

      {dialog === "g_scatter" && (
        <>
          <div className="modal-hint">Plots X vs Y observations with an OLS linear fit line.</div>
          <div className="field-row">
            <div className="field"><label>X Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Y Variable</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "g_bar" && (
        <>
          <div className="modal-hint">Plots category frequency counts, or group means if a numeric Y variable is chosen.</div>
          <div className="field-row">
            <div className="field"><label>Category Variable (X)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Numeric Y (Optional — Mean per Group)</label>
              <select value={colB} onChange={(e) => setColB(e.target.value)}>
                <option value="">(Counts Only)</option>
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
        </>
      )}

      {dialog === "g_interval" && (
        <>
          <div className="modal-hint">Plots subgroup Means with Confidence Interval error bars using the selected α / CI level.</div>
          <div className="field-row">
            <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "g_pareto" && (
        <>
          <div className="modal-hint">Pareto 80/20 chart sorting categories by descending count with a cumulative percentage curve.</div>
          <div className="field"><label>Categorical Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
        </>
      )}

      {dialog === "time_series" && (
        <>
          <div className="modal-hint">Fits Linear Trend + Simple Moving Average, computes MAPE/MAD/MSD accuracy, Lag-k ACF, and multi-period forecasts.</div>
          <div className="field"><label>Time-Ordered Numeric Series</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <div className="field-row">
            <div className="field"><label>Moving Average Window (MA)</label><input type="number" min={2} max={30} value={tsMa} onChange={(e) => setTsMa(e.target.value)} /></div>
            <div className="field"><label>Forecast Horizon (Periods)</label><input type="number" min={1} max={30} value={tsFc} onChange={(e) => setTsFc(e.target.value)} /></div>
          </div>
        </>
      )}

      {dialog === "ratio" && (
        <>
          <div className="modal-hint">Computes Ratio Statistics (Mean, Weighted Mean, Median, PRD, COD %, Median COV %).</div>
          <div className="field-row">
            <div className="field"><label>Numerator</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Denominator</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          <div className="field">
            <label>Group Variable (Optional)</label>
            <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
              <option value="">(None — Overall Only)</option>
              {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
        </>
      )}

      {dialog === "missing_pattern" && (
        <>
          <div className="modal-hint">Inspects missingness rates per variable and joint row-level missing-data patterns (honoring custom missing codes). Leave empty to inspect all variables.</div>
          <TransferBox available={allNames} selected={selCols} onChange={setSelCols} rightTitle="Variables (Empty = All)" />
        </>
      )}
    </>
  );
}

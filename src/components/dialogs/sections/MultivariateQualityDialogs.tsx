import { TransferBox } from "../../TransferBox";
import type { DialogKind } from "../../../types";
import type { DialogFormState } from "../dialogState";

export function MultivariateQualityDialogs({ dialog, s }: { dialog: Exclude<DialogKind, null>; s: DialogFormState }) {
  const {
    allVars, allNames, numNames, selCols, setSelCols, colA, setColA, colB, setColB, grpCol, setGrpCol,
    corrMethod, setCorrMethod, saveCols, setSaveCols, opt1, setOpt1, nFactors, setNFactors,
    kClusters, setKClusters, expectedStr, setExpectedStr, catRefLevels, setCatRefLevels, catLevelOptions,
    distName, setDistName, probMode, setProbMode, probVal, setProbVal, distP, setDP,
    pwTest, setPwTest, pwSolve, setPwSolve, pwEffect, setPwEffect, pwTarget, setPwTarget, pwN, setPwN,
    spcSubgroup, setSpcSubgroup, capLsl, setCapLsl, capTarget, setCapTarget, capUsl, setCapUsl,
    attrSizeCol, setAttrSizeCol, attrConstSize, setAttrConstSize, gageTol, setGageTol,
    kmEventVal, setKmEventVal, doeOrder, setDoeOrder,
  } = s;

  const selectedCatPredictors = (dialog === "regression" || dialog === "logistic")
    ? selCols.filter((c) => {
        if (c === colA) return false;
        const m = allVars.find((v) => v.name === c);
        return Boolean(m && (m.var_type === "Text" || m.measure === "Nominal" || m.measure === "Ordinal"));
      })
    : [];

  return (
    <>
      {(dialog === "p_chart" || dialog === "u_chart") && (
        <>
          <div className="modal-hint">
            {dialog === "p_chart"
              ? "Monitors proportion defective (p = D / n) across subgroups with automatic variable 3σ limits (UCL/LCL) and Nelson Rule 2 run detection."
              : "Monitors defects per unit (u = C / n) across inspection lots with automatic variable 3σ limits (UCL/LCL) and Nelson Rule 2 run detection."}
          </div>
          <div className="field">
            <label>{dialog === "p_chart" ? "Defective Count Column (D)" : "Defect Count Column (C)"}</label>
            <select
              value={colA}
              onChange={(e) => {
                const next = e.target.value;
                setColA(next);
                if (attrSizeCol === next) setAttrSizeCol("");
              }}
            >
              {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
          <div className="field-row">
            <div className="field">
              <label>{dialog === "p_chart" ? "Subgroup Size Column (Optional)" : "Inspection Units Column (Optional)"}</label>
              <select value={attrSizeCol} onChange={(e) => setAttrSizeCol(e.target.value)}>
                <option value="">(Use Constant Size →)</option>
                {numNames.filter((n) => n !== colA).map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            {!attrSizeCol && (
              <div className="field">
                <label>{dialog === "p_chart" ? "Constant Subgroup Size (n)" : "Constant Units per Subgroup (n)"}</label>
                <input type="number" step="any" min="0.0001" value={attrConstSize} onChange={(e) => setAttrConstSize(e.target.value)} />
              </div>
            )}
          </div>
        </>
      )}

      {dialog === "gage_rr" && (
        <>
          <div className="modal-hint">
            AIAG MSA 4th Ed. Crossed Gage R&amp;R (Two-Way Random-Effects ANOVA) with automatic interaction pooling (p &gt; 0.25), %Contribution, %Study Var (6×SD), optional %Tolerance, and ndc.
          </div>
          <div className="field-row">
            <div className="field">
              <label>Part Column</label>
              <select value={colA} onChange={(e) => setColA(e.target.value)}>
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Operator / Appraiser Column</label>
              <select value={colB} onChange={(e) => setColB(e.target.value)}>
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          <div className="field-row">
            <div className="field">
              <label>Measurement Column (Numeric)</label>
              <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Process Tolerance (USL − LSL, Optional)</label>
              <input type="number" step="any" min="0" placeholder="Leave blank if N/A" value={gageTol} onChange={(e) => setGageTol(e.target.value)} />
            </div>
          </div>
        </>
      )}

      {dialog === "correlation" && (
        <>
          <div className="modal-hint">Computes pairwise Pearson r, Spearman ρ, or Kendall's τ-b correlations with p-values and an interactive Heatmap.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} />
          <div className="field">
            <label>Correlation Method</label>
            <select value={corrMethod} onChange={(e) => setCorrMethod(e.target.value as "pearson" | "spearman" | "kendall")}>
              <option value="pearson">Pearson r (Linear)</option>
              <option value="spearman">Spearman ρ (Rank)</option>
              <option value="kendall">Kendall's τ-b (Ordinal / Ties)</option>
            </select>
          </div>
        </>
      )}

      {dialog === "partial_corr" && (
        <>
          <div className="modal-hint">Measures the linear correlation between X and Y while controlling for one or more confounding variables.</div>
          <div className="field-row">
            <div className="field"><label>Variable X</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Variable Y</label><select value={colB} onChange={(e) => { const next = e.target.value; setColB(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          <TransferBox available={numNames.filter((n) => n !== colA && n !== colB)} selected={selCols.filter((n) => n !== colA && n !== colB)} onChange={setSelCols} rightTitle="Controlling For" />
        </>
      )}

      {dialog === "regression" && (
        <>
          <div className="modal-hint">Fits Ordinary Least Squares (OLS) linear regression with R², ANOVA F, Standardized Beta, VIF, Durbin-Watson, and automatic dummy coding for categorical predictors.</div>
          <div className="field"><label>Dependent Variable (Y)</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <TransferBox available={allNames.filter((n) => n !== colA)} selected={selCols.filter((n) => n !== colA)} onChange={setSelCols} rightTitle="Predictors (X — Numeric or Categorical)" />
          {selectedCatPredictors.length > 0 && (
            <div className="opt-panel">
              <div style={{ fontSize: 11.5, fontWeight: 700, padding: "6px 10px", borderBottom: "1px solid var(--border)" }}>
                Reference Categories (Dummy Coding)
              </div>
              <div className="opt-panel-body">
                {selectedCatPredictors.map((col) => {
                  const opts = catLevelOptions[col] ?? [];
                  const labels = Array.from(new Set(opts.map((o) => o[1] || o[0]))).sort((a, b) => a.localeCompare(b));
                  const val = catRefLevels[col] ?? labels[0] ?? "";
                  return (
                    <div key={col} className="field-row" style={{ alignItems: "center" }}>
                      <label style={{ fontSize: 12 }}>{col} reference:</label>
                      <select
                        value={val}
                        onChange={(e) => setCatRefLevels((prev) => ({ ...prev, [col]: e.target.value }))}
                      >
                        {labels.map((lbl) => <option key={lbl} value={lbl}>{lbl}</option>)}
                      </select>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
          <div className="check-row"><label><input type="checkbox" checked={saveCols} onChange={(e) => setSaveCols(e.target.checked)} /> Save Predicted (<code>PRE_{colA}</code>) &amp; Residuals (<code>RES_{colA}</code>)</label></div>
        </>
      )}

      {dialog === "logistic" && (
        <>
          <div className="modal-hint">Fits Binary Logistic Regression via Newton-Raphson IRLS with Wald χ², Odds Ratios Exp(B), McFadden R², Classification Table, and automatic categorical dummy coding.</div>
          <div className="field"><label>Binary Dependent Variable (2 Classes)</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.filter((c) => c !== next)); }}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <TransferBox available={allNames.filter((n) => n !== colA)} selected={selCols.filter((n) => n !== colA)} onChange={setSelCols} rightTitle="Predictors (X — Numeric or Categorical)" />
          {selectedCatPredictors.length > 0 && (
            <div className="opt-panel">
              <div style={{ fontSize: 11.5, fontWeight: 700, padding: "6px 10px", borderBottom: "1px solid var(--border)" }}>
                Reference Categories (Dummy Coding)
              </div>
              <div className="opt-panel-body">
                {selectedCatPredictors.map((col) => {
                  const opts = catLevelOptions[col] ?? [];
                  const labels = Array.from(new Set(opts.map((o) => o[1] || o[0]))).sort((a, b) => a.localeCompare(b));
                  const val = catRefLevels[col] ?? labels[0] ?? "";
                  return (
                    <div key={col} className="field-row" style={{ alignItems: "center" }}>
                      <label style={{ fontSize: 12 }}>{col} reference:</label>
                      <select
                        value={val}
                        onChange={(e) => setCatRefLevels((prev) => ({ ...prev, [col]: e.target.value }))}
                      >
                        {labels.map((lbl) => <option key={lbl} value={lbl}>{lbl}</option>)}
                      </select>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </>
      )}

      {dialog === "reliability" && (
        <>
          <div className="modal-hint">Computes Cronbach's Alpha (α), Corrected Item-Total Correlations, and "Alpha if Item Deleted".</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Scale Items (≥2)" />
        </>
      )}

      {dialog === "factor_pca" && (
        <>
          <div className="modal-hint">Principal Component / Factor Analysis with KMO, Bartlett's Test, Scree Plot, Communalities (h²), and Varimax Rotation.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Variables (≥3)" />
          <div className="field-row">
            <div className="field"><label>Fixed Factors (Blank = Kaiser &gt; 1)</label><input type="number" min={1} max={10} value={nFactors} onChange={(e) => setNFactors(e.target.value)} placeholder="Auto (Eigenvalue ≥ 1)" /></div>
            <div className="check-row" style={{ alignItems: "center" }}><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Varimax Orthogonal Rotation</label></div>
          </div>
        </>
      )}

      {dialog === "kmeans" && (
        <>
          <div className="modal-hint">Partitions observations into K standardized clusters with Silhouette quality score, Cluster Centers, and 2D Cluster Scatter.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Clustering Features (≥2)" />
          <div className="field-row">
            <div className="field"><label>Number of Clusters (K)</label><input type="number" min={2} max={12} value={kClusters} onChange={(e) => setKClusters(e.target.value)} /></div>
            <div className="check-row" style={{ alignItems: "center" }}><label><input type="checkbox" checked={saveCols} onChange={(e) => setSaveCols(e.target.checked)} /> Save <code>Cluster_K{kClusters}</code> to Data View</label></div>
          </div>
        </>
      )}

      {dialog === "chisquare" && (
        <>
          <div className="modal-hint">Builds a contingency crosstabulation and runs Pearson's Chi-Square test of independence with Cramér's V.</div>
          <div className="field-row">
            <div className="field"><label>Row Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Column Variable</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          <div className="check-row"><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Show Expected Counts table</label></div>
        </>
      )}

      {dialog === "gof_chisquare" && (
        <>
          <div className="modal-hint">Tests whether observed category frequencies match equal or custom expected proportions.</div>
          <div className="field"><label>Categorical Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <div className="field"><label>Expected Proportions (Optional, e.g. 0.25, 0.25, 0.25, 0.25)</label><input value={expectedStr} onChange={(e) => setExpectedStr(e.target.value)} placeholder="Leave blank for equal proportions" /></div>
        </>
      )}

      {dialog === "friedman" && (
        <>
          <div className="modal-hint">Nonparametric test for 3+ repeated/related numeric measurements, reporting Friedman χ² and Kendall's W.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Repeated Measurements (≥3)" />
        </>
      )}

      {dialog === "mcnemar" && (
        <>
          <div className="modal-hint">Tests marginal homogeneity on paired 2×2 binary variables (Yates χ² + Exact Binomial p-value).</div>
          <div className="field-row">
            <div className="field"><label>Binary Variable 1</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Binary Variable 2</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "probability" && (
        <>
          <div className="modal-hint">Compute CDF, Right-Tail, PDF/PMF, or Inverse Critical Values with an interactive distribution curve.</div>
          <div className="field-row">
            <div className="field">
              <label>Distribution</label>
              <select value={distName} onChange={(e) => setDistName(e.target.value)}>
                <option value="normal">Normal (μ, σ)</option>
                <option value="t">Student's t (df)</option>
                <option value="chi2">Chi-Square (df)</option>
                <option value="f">F Distribution (df₁, df₂)</option>
                <option value="binom">Binomial (n, p)</option>
                <option value="poisson">Poisson (λ)</option>
              </select>
            </div>
            <div className="field">
              <label>Calculation Mode</label>
              <select value={probMode} onChange={(e) => setProbMode(e.target.value as "cdf" | "inv")}>
                <option value="cdf">Cumulative Probability P(X ≤ x)</option>
                <option value="inv">Inverse Critical Value (Quantile)</option>
              </select>
            </div>
          </div>
          <div className="field-row">
            <div className="field"><label>{probMode === "cdf" ? "Value (x)" : "Probability (0 < p < 1)"}</label><input type="number" step="any" value={probVal} onChange={(e) => setProbVal(e.target.value)} /></div>
            {distName === "normal" && (<><div className="field"><label>Mean (μ)</label><input type="number" step="any" value={distP.mu} onChange={(e) => setDP("mu", e.target.value)} /></div><div className="field"><label>SD (σ)</label><input type="number" step="any" value={distP.sigma} onChange={(e) => setDP("sigma", e.target.value)} /></div></>)}
            {(distName === "t" || distName === "chi2") && <div className="field"><label>df</label><input type="number" step="any" value={distP.df} onChange={(e) => setDP("df", e.target.value)} /></div>}
            {distName === "f" && (<><div className="field"><label>df₁</label><input type="number" step="any" value={distP.df1} onChange={(e) => setDP("df1", e.target.value)} /></div><div className="field"><label>df₂</label><input type="number" step="any" value={distP.df2} onChange={(e) => setDP("df2", e.target.value)} /></div></>)}
            {distName === "binom" && (<><div className="field"><label>Trials (n)</label><input type="number" value={distP.n} onChange={(e) => setDP("n", e.target.value)} /></div><div className="field"><label>Prob (p)</label><input type="number" step="any" value={distP.p} onChange={(e) => setDP("p", e.target.value)} /></div></>)}
            {distName === "poisson" && <div className="field"><label>Rate (λ)</label><input type="number" step="any" value={distP.lam} onChange={(e) => setDP("lam", e.target.value)} /></div>}
          </div>
        </>
      )}

      {dialog === "power" && (
        <>
          <div className="modal-hint">Computes required sample size (N) or achieved statistical power (1 − β) with an interactive Power Curve.</div>
          <div className="field-row">
            <div className="field"><label>Test Type</label><select value={pwTest} onChange={(e) => setPwTest(e.target.value)}><option value="two_sample_t">2-Sample Independent t-Test</option><option value="one_sample_t">1-Sample t-Test</option></select></div>
            <div className="field"><label>Solve For</label><select value={pwSolve} onChange={(e) => setPwSolve(e.target.value as "n" | "power")}><option value="n">Required Sample Size (N)</option><option value="power">Achieved Power (1 − β)</option></select></div>
          </div>
          <div className="field-row">
            <div className="field"><label>Effect Size (Cohen's d)</label><input type="number" step="any" value={pwEffect} onChange={(e) => setPwEffect(e.target.value)} /></div>
            {pwSolve === "n" ? (
              <div className="field"><label>Target Power (e.g. 0.80)</label><input type="number" step="any" value={pwTarget} onChange={(e) => setPwTarget(e.target.value)} /></div>
            ) : (
              <div className="field"><label>Sample Size per Group (n)</label><input type="number" value={pwN} onChange={(e) => setPwN(e.target.value)} /></div>
            )}
          </div>
        </>
      )}

      {dialog === "process_capability" && (
        <>
          <div className="modal-hint">Evaluates process capability (Cp, Cpk, Pp, Ppk, Cpm) and expected PPM against engineering specification limits (LSL / USL).</div>
          <div className="field-row">
            <div className="field"><label>Measurement Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Subgroup Size (1 = Individuals MR̄/d₂)</label>
              <input type="number" min={1} max={10} value={spcSubgroup} onChange={(e) => setSpcSubgroup(e.target.value)} />
            </div>
          </div>
          <div className="field-row">
            <div className="field"><label>Lower Spec Limit (LSL)</label><input type="number" step="any" placeholder="e.g. 9.8" value={capLsl} onChange={(e) => setCapLsl(e.target.value)} /></div>
            <div className="field"><label>Target (Optional)</label><input type="number" step="any" placeholder="e.g. 10.0" value={capTarget} onChange={(e) => setCapTarget(e.target.value)} /></div>
            <div className="field"><label>Upper Spec Limit (USL)</label><input type="number" step="any" placeholder="e.g. 10.2" value={capUsl} onChange={(e) => setCapUsl(e.target.value)} /></div>
          </div>
        </>
      )}

      {dialog === "xbar_r_chart" && (
        <>
          <div className="modal-hint">Builds Minitab-style X-bar (Subgroup Means) and R (Subgroup Ranges) SPC Control Charts using ASTM E2587 constants (A₂, D₃, D₄, d₂).</div>
          <div className="field-row">
            <div className="field"><label>Measurement Column</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Subgroup Size (2–10)</label><input type="number" min={2} max={10} value={spcSubgroup} onChange={(e) => setSpcSubgroup(e.target.value)} /></div>
          </div>
        </>
      )}

      {dialog === "kaplan_meier" && (
        <>
          <div className="modal-hint">Estimates Kaplan-Meier survival curves S(t) with Greenwood SE, Median Survival, RMST, and Mantel-Cox Log-Rank test across groups.</div>
          <div className="field-row">
            <div className="field"><label>Time Variable (t ≥ 0)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Event / Status Column</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          <div className="field-row">
            <div className="field"><label>Event Occurred Code (Others = Censored)</label><input value={kmEventVal} onChange={(e) => setKmEventVal(e.target.value)} placeholder="1" /></div>
            <div className="field">
              <label>Group / Factor (Optional — Enables Log-Rank)</label>
              <select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>
                <option value="">(None — Single Overall Curve)</option>
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
        </>
      )}

      {dialog === "cox_ph" && (
        <>
          <div className="modal-hint">
            Cox Proportional Hazards regression (Breslow partial likelihood) estimating Hazard Ratios (e^β), 95% CIs, Wald/LR/Score tests, Harrell&apos;s C-index, and baseline survival S₀(t).
          </div>
          <div className="field-row">
            <div className="field">
              <label>Time Variable (t ≥ 0)</label>
              <select
                value={colA}
                onChange={(e) => {
                  const next = e.target.value;
                  setColA(next);
                  setSelCols((prev) => prev.filter((c) => c !== next));
                }}
              >
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Event / Status Column</label>
              <select
                value={colB}
                onChange={(e) => {
                  const next = e.target.value;
                  setColB(next);
                  setSelCols((prev) => prev.filter((c) => c !== next));
                }}
              >
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Event Code (Others = Censored)</label>
              <input value={kmEventVal} onChange={(e) => setKmEventVal(e.target.value)} placeholder="1" />
            </div>
          </div>
          <TransferBox
            available={numNames.filter((n) => n !== colA && n !== colB)}
            selected={selCols.filter((n) => n !== colA && n !== colB)}
            onChange={setSelCols}
            rightTitle="Numeric Covariates (≥ 1)"
          />
        </>
      )}

      {dialog === "doe_factorial" && (
        <>
          <div className="modal-hint">
            Full 2<sup>k</sup> Factorial Design of Experiments (2–5 two-level factors). Automatically uses OLS ANOVA with replicates or Lenth&apos;s PSE when unreplicated, plus Pareto &amp; Main Effects plots.
          </div>
          <div className="field-row">
            <div className="field">
              <label>Response Variable (Y)</label>
              <select
                value={colA}
                onChange={(e) => {
                  const next = e.target.value;
                  setColA(next);
                  setSelCols((prev) => prev.filter((c) => c !== next));
                }}
              >
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Model Terms</label>
              <select value={doeOrder} onChange={(e) => setDoeOrder(e.target.value === "1" ? "1" : "2")}>
                <option value="2">Main Effects + 2-Way Interactions</option>
                <option value="1">Main Effects Only (Order 1)</option>
              </select>
            </div>
          </div>
          <TransferBox
            available={allNames.filter((n) => n !== colA)}
            selected={selCols.filter((n) => n !== colA)}
            onChange={setSelCols}
            rightTitle="2-Level Factors (2–5)"
          />
        </>
      )}

      {dialog === "weibull" && (
        <>
          <div className="modal-hint">
            2-Parameter Weibull Reliability &amp; Life-Data MLE (supports complete or right-censored times t &gt; 0). Reports Shape (β), Scale (η), MTTF, B1–B95 percentiles, R(t) curve, and Weibull Probability Plot.
          </div>
          <div className="field-row">
            <div className="field">
              <label>Time-to-Failure Variable (t &gt; 0)</label>
              <select value={colA} onChange={(e) => setColA(e.target.value)}>
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div className="field">
              <label>Censor / Event Column (Optional)</label>
              <select value={colB} onChange={(e) => setColB(e.target.value)}>
                <option value="">(None — All Complete Failures)</option>
                {allNames.filter((n) => n !== colA).map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          {colB && (
            <div className="field">
              <label>Failure Event Code (Others = Right-Censored)</label>
              <input value={kmEventVal} onChange={(e) => setKmEventVal(e.target.value)} placeholder="1" />
            </div>
          )}
        </>
      )}
    </>
  );
}

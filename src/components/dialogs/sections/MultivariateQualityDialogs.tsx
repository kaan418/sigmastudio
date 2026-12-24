import { useState } from "react";
import { TransferBox } from "../../TransferBox";
import type { DialogKind } from "../../../types";
import type { DialogFormState } from "../dialogState";

export function MultivariateQualityDialogs({ dialog, s }: { dialog: Exclude<DialogKind, null>; s: DialogFormState }) {
  const {
    allVars, allNames, numNames, selCols, setSelCols, colA, setColA, colB, setColB, grpCol, setGrpCol,
    corrMethod, setCorrMethod, pAdjust, setPAdjust, saveCols, setSaveCols, regRobustSe, setRegRobustSe,
    hierBlocks, setHierBlocks, hierActiveBlock, setHierActiveBlock, opt1, setOpt1, nFactors, setNFactors,
    kClusters, setKClusters, expectedStr, setExpectedStr, catRefLevels, setCatRefLevels, catLevelOptions,
    distName, setDistName, probMode, setProbMode, probVal, setProbVal, distP, setDP,
    pwTest, setPwTest, pwSolve, setPwSolve, pwEffect, setPwEffect, pwTarget, setPwTarget, pwN, setPwN,
    pwTail, setPwTail, pwGroups, setPwGroups, pwDf, setPwDf,
    spcSubgroup, setSpcSubgroup, capLsl, setCapLsl, capTarget, setCapTarget, capUsl, setCapUsl,
    attrSizeCol, setAttrSizeCol, attrConstSize, setAttrConstSize, gageTol, setGageTol,
    kmEventVal, setKmEventVal, doeOrder, setDoeOrder,
  } = s;

  const [esM1, setEsM1] = useState("100");
  const [esM2, setEsM2] = useState("92");
  const [esSd, setEsSd] = useState("16");
  const [esEta2, setEsEta2] = useState("0.06");
  const [esP1, setEsP1] = useState("0.65");
  const [esP2, setEsP2] = useState("0.40");
  const [esR2, setEsR2] = useState("0.09");
  const [esMsg, setEsMsg] = useState<string | null>(null);

  const selectedCatPredictors = (dialog === "regression" || dialog === "logistic" || dialog === "hierarchical_regression")
    ? (dialog === "hierarchical_regression" ? hierBlocks.flat() : selCols).filter((c) => {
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
          <div className="modal-hint">Computes pairwise Pearson r, Spearman ρ, or Kendall&apos;s τ-b correlations with p-values, optional multiple-testing correction, and an interactive Heatmap.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} />
          <div className="field-row">
            <div className="field">
              <label>Correlation Method</label>
              <select value={corrMethod} onChange={(e) => setCorrMethod(e.target.value as "pearson" | "spearman" | "kendall")}>
                <option value="pearson">Pearson r (Linear)</option>
                <option value="spearman">Spearman ρ (Rank)</option>
                <option value="kendall">Kendall&apos;s τ-b (Ordinal / Ties)</option>
              </select>
            </div>
            <div className="field">
              <label>Multiple Testing Adjustment</label>
              <select value={pAdjust} onChange={(e) => setPAdjust(e.target.value as "none" | "bonferroni" | "holm" | "fdr")}>
                <option value="none">None (Uncorrected)</option>
                <option value="holm">Holm (Step-Down)</option>
                <option value="fdr">Benjamini–Hochberg (FDR)</option>
                <option value="bonferroni">Bonferroni</option>
              </select>
            </div>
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
          <div className="field"><label>Dependent Variable (Y)</label><select value={colA} onChange={(e) => { const next = e.target.value; setColA(next); setSelCols((prev) => prev.map((c) => (c === next ? colA : c))); }}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <TransferBox available={allNames.filter((n) => n !== colA)} selected={selCols.filter((n) => n !== colA)} onChange={setSelCols} rightTitle="Predictors (X — Numeric or Categorical)" />
          {selectedCatPredictors.length > 0 && (
            <div className="opt-panel">
              <div style={{ fontSize: 11.5, fontWeight: 700, padding: "6px 10px", borderBottom: "1px solid var(--border)" }}>
                Reference Categories (Dummy Coding)
              </div>
              <div className="opt-panel-body ref-cat-body">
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
          <div className="check-row"><label><input type="checkbox" checked={regRobustSe} onChange={(e) => setRegRobustSe(e.target.checked)} /> Include HC3 Robust Standard Errors (heteroskedasticity-consistent)</label></div>
        </>
      )}

      {dialog === "hierarchical_regression" && (() => {
        const activeIdx = Math.min(hierActiveBlock, Math.max(0, hierBlocks.length - 1));
        const activeSel = hierBlocks[activeIdx] ?? [];
        const usedElsewhere = new Set(
          hierBlocks.flatMap((b, bi) => (bi === activeIdx ? [] : b))
        );
        const availForBlock = allNames.filter((n) => n !== colA && !usedElsewhere.has(n));
        return (
          <>
            <div className="modal-hint">
              Sequential block-by-block OLS regression reporting ΔR², ΔF, p(ΔF), VIF, Q-Q plot, Cook&apos;s Distance, Leverage, and optional HC3 robust SEs.
            </div>
            <div className="field">
              <label>Dependent Variable (Y)</label>
              <select
                value={colA}
                onChange={(e) => {
                  const next = e.target.value;
                  setColA(next);
                  setHierBlocks((prev) => prev.map((b) => b.map((c) => (c === next ? colA : c))));
                }}
              >
                {numNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6, alignItems: "center" }}>
              {hierBlocks.map((b, bi) => (
                <button
                  key={bi}
                  type="button"
                  aria-pressed={bi === activeIdx}
                  className={`tb-btn ${bi === activeIdx ? "primary" : ""}`}
                  onClick={() => setHierActiveBlock(bi)}
                >
                  Block {bi + 1} ({b.length})
                </button>
              ))}
              {hierBlocks.length < 6 && (
                <button
                  type="button"
                  className="tb-btn"
                  onClick={() => {
                    setHierBlocks((prev) => [...prev, []]);
                    setHierActiveBlock(hierBlocks.length);
                  }}
                >
                  + Add Block
                </button>
              )}
              {hierBlocks.length > 2 && (
                <button
                  type="button"
                  className="tb-btn"
                  onClick={() => {
                    setHierBlocks((prev) => prev.filter((_, idx) => idx !== activeIdx));
                    setHierActiveBlock(Math.max(0, activeIdx - 1));
                  }}
                >
                  Remove Block {activeIdx + 1}
                </button>
              )}
            </div>
            <TransferBox
              available={availForBlock}
              selected={activeSel.filter((c) => c !== colA && !usedElsewhere.has(c))}
              onChange={(nextSel) =>
                setHierBlocks((prev) => prev.map((b, idx) => (idx === activeIdx ? nextSel : b)))
              }
              rightTitle={`Block ${activeIdx + 1} Predictors`}
            />
            {selectedCatPredictors.length > 0 && (
              <div className="opt-panel">
                <div style={{ fontSize: 11.5, fontWeight: 700, padding: "6px 10px", borderBottom: "1px solid var(--border)" }}>
                  Reference Categories (Dummy Coding)
                </div>
                <div className="opt-panel-body ref-cat-body">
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
            <div className="check-row">
              <label>
                <input type="checkbox" checked={regRobustSe} onChange={(e) => setRegRobustSe(e.target.checked)} />
                Include HC3 Robust Standard Errors (heteroskedasticity-consistent)
              </label>
            </div>
          </>
        );
      })()}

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
              <div className="opt-panel-body ref-cat-body">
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
          <div className="modal-hint">Computes Cronbach&apos;s Alpha (α), single-factor McDonald&apos;s Omega (ω), Corrected Item-Total Correlations, and &quot;Alpha / Omega if Item Deleted&quot;.</div>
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

      {(dialog === "chisquare" || dialog === "fisher_exact") && (
        <>
          <div className="modal-hint">
            {dialog === "fisher_exact"
              ? "Computes exact two-sided and one-sided hypergeometric p-values plus Odds Ratio for 2×2 tables (ideal when expected cell counts < 5)."
              : "Builds a contingency crosstabulation and runs Pearson's Chi-Square test of independence with Cramér's V."}
          </div>
          <div className="field-row">
            <div className="field"><label>Row Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Column Variable</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          {dialog === "chisquare" && (
            <div className="check-row"><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Show Expected Counts table</label></div>
          )}
        </>
      )}

      {dialog === "gof_chisquare" && (
        <>
          <div className="modal-hint">Tests whether observed category frequencies match equal or custom expected proportions. Enter proportions in category order: numeric codes ascending (1, 2, 3…), text labels A–Z.</div>
          <div className="field"><label>Categorical Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <div className="field"><label>Expected Proportions (Optional, e.g. 0.2, 0.3, 0.5 or 0,2; 0,3; 0,5)</label><input value={expectedStr} onChange={(e) => setExpectedStr(e.target.value)} placeholder="Leave blank for equal proportions" /></div>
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

      {dialog === "power" && (() => {
        const effMeta: Record<string, { label: string; presets: [string, string][] }> = {
          two_sample_t: { label: "Effect Size (Cohen's d)", presets: [["Small (0.2)", "0.2"], ["Medium (0.5)", "0.5"], ["Large (0.8)", "0.8"]] },
          one_sample_t: { label: "Effect Size (Cohen's d)", presets: [["Small (0.2)", "0.2"], ["Medium (0.5)", "0.5"], ["Large (0.8)", "0.8"]] },
          paired_t: { label: "Effect Size (Cohen's dz)", presets: [["Small (0.2)", "0.2"], ["Medium (0.5)", "0.5"], ["Large (0.8)", "0.8"]] },
          one_way_anova: { label: "Effect Size (Cohen's f)", presets: [["Small (0.10)", "0.10"], ["Medium (0.25)", "0.25"], ["Large (0.40)", "0.40"]] },
          correlation: { label: "Effect Size (Pearson r)", presets: [["Small (0.10)", "0.10"], ["Medium (0.30)", "0.30"], ["Large (0.50)", "0.50"]] },
          chi_square: { label: "Effect Size (Cohen's w)", presets: [["Small (0.10)", "0.10"], ["Medium (0.30)", "0.30"], ["Large (0.50)", "0.50"]] },
          two_proportions: { label: "Effect Size (Cohen's h)", presets: [["Small (0.20)", "0.20"], ["Medium (0.50)", "0.50"], ["Large (0.80)", "0.80"]] },
        };
        const curEff = effMeta[pwTest] ?? effMeta.two_sample_t;
        const isOmnibus = pwTest === "one_way_anova" || pwTest === "chi_square";
        const isPerGroup = pwTest === "two_sample_t" || pwTest === "one_way_anova" || pwTest === "two_proportions";
        return (
          <>
            <div className="modal-hint">
              Exact G*Power-grade sample size (A Priori), achieved power (Post-Hoc), and minimum detectable effect (Sensitivity) using exact noncentral t, F, and χ² distributions.
            </div>
            <div className="field-row">
              <div className="field">
                <label>Test Family</label>
                <select
                  value={pwTest}
                  onChange={(e) => {
                    const next = e.target.value;
                    setPwTest(next);
                    setEsMsg(null);
                    const medDefaults: Record<string, string> = {
                      two_sample_t: "0.50",
                      one_sample_t: "0.50",
                      paired_t: "0.50",
                      one_way_anova: "0.25",
                      correlation: "0.30",
                      chi_square: "0.30",
                      two_proportions: "0.50",
                    };
                    setPwEffect(medDefaults[next] ?? "0.50");
                  }}
                >
                  <option value="two_sample_t">2-Sample Independent t-Test</option>
                  <option value="one_sample_t">1-Sample t-Test</option>
                  <option value="paired_t">Paired-Samples t-Test</option>
                  <option value="one_way_anova">One-Way ANOVA (F-Test)</option>
                  <option value="correlation">Pearson Correlation (r)</option>
                  <option value="chi_square">Chi-Square Test (χ²)</option>
                  <option value="two_proportions">2-Proportions z-Test</option>
                </select>
              </div>
              <div className="field">
                <label>Solve For (Analysis Type)</label>
                <select value={pwSolve} onChange={(e) => setPwSolve(e.target.value as "n" | "power" | "effect")}>
                  <option value="n">Required Sample Size (A Priori N)</option>
                  <option value="power">Achieved Power (Post-Hoc 1 − β)</option>
                  <option value="effect">Min. Detectable Effect (Sensitivity)</option>
                </select>
              </div>
            </div>
            <div className="field-row">
              {!isOmnibus && (
                <div className="field">
                  <label>Tail</label>
                  <select value={pwTail} onChange={(e) => setPwTail(e.target.value as "two-sided" | "one-sided")}>
                    <option value="two-sided">Two-sided</option>
                    <option value="one-sided">One-sided (Directional)</option>
                  </select>
                </div>
              )}
              {pwTest === "one_way_anova" && (
                <div className="field">
                  <label>Number of Groups (k ≥ 2)</label>
                  <input type="number" min={2} max={50} value={pwGroups} onChange={(e) => setPwGroups(e.target.value)} />
                </div>
              )}
              {pwTest === "chi_square" && (
                <div className="field">
                  <label>Degrees of Freedom (df)</label>
                  <input type="number" min={1} max={100} value={pwDf} onChange={(e) => setPwDf(e.target.value)} />
                </div>
              )}
              {pwSolve !== "power" && (
                <div className="field">
                  <label>Target Power (1 − β, e.g. 0.80)</label>
                  <input type="number" step="0.01" min="0.06" max="0.999" value={pwTarget} onChange={(e) => setPwTarget(e.target.value)} />
                </div>
              )}
              {pwSolve !== "n" && (
                <div className="field">
                  <label>{isPerGroup ? "Sample Size per Group (n)" : "Total Sample Size (N)"}</label>
                  <input type="number" min={2} value={pwN} onChange={(e) => setPwN(e.target.value)} />
                </div>
              )}
            </div>
            {pwSolve !== "effect" && (
              <>
                <div className="field-row" style={{ alignItems: "flex-end" }}>
                  <div className="field" style={{ flex: 1 }}>
                    <label>{curEff.label}</label>
                    <input type="number" step="any" value={pwEffect} onChange={(e) => setPwEffect(e.target.value)} />
                  </div>
                  <div style={{ display: "flex", gap: 4, paddingBottom: 2 }}>
                    {curEff.presets.map(([lbl, val]) => (
                      <button key={lbl} type="button" className="tb-btn" onClick={() => setPwEffect(val)}>
                        {lbl}
                      </button>
                    ))}
                  </div>
                </div>
                <details className="opt-panel">
                  <summary>Effect Size Helper (Compute from Means, η², Proportions, or R²)</summary>
                  <div className="opt-panel-body">
                    {(pwTest === "two_sample_t" || pwTest === "one_sample_t" || pwTest === "paired_t") && (
                      <div className="field-row" style={{ alignItems: "flex-end" }}>
                        <div className="field"><label>Mean 1 (M₁)</label><input type="number" step="any" value={esM1} onChange={(e) => setEsM1(e.target.value)} /></div>
                        <div className="field"><label>Mean 2 / μ₀</label><input type="number" step="any" value={esM2} onChange={(e) => setEsM2(e.target.value)} /></div>
                        <div className="field"><label>Pooled SD</label><input type="number" step="any" value={esSd} onChange={(e) => setEsSd(e.target.value)} /></div>
                        <button
                          type="button"
                          className="tb-btn primary"
                          onClick={() => {
                            const m1 = parseFloat(esM1);
                            const m2 = parseFloat(esM2);
                            const sd = parseFloat(esSd);
                            if (!Number.isFinite(m1) || !Number.isFinite(m2) || !Number.isFinite(sd) || sd <= 0) {
                              setEsMsg("Enter finite means and SD > 0.");
                              return;
                            }
                            const d = Math.abs(m1 - m2) / sd;
                            if (d <= 0) {
                              setEsMsg("Means must differ (M₁ ≠ M₂) so d > 0.");
                              return;
                            }
                            setEsMsg(null);
                            setPwEffect(d.toFixed(4));
                          }}
                        >
                          Use d
                        </button>
                      </div>
                    )}
                    {pwTest === "one_way_anova" && (
                      <div className="field-row" style={{ alignItems: "flex-end" }}>
                        <div className="field"><label>Eta-squared (η², 0 &lt; η² &lt; 1)</label><input type="number" step="0.01" value={esEta2} onChange={(e) => setEsEta2(e.target.value)} /></div>
                        <button
                          type="button"
                          className="tb-btn primary"
                          onClick={() => {
                            const eta = parseFloat(esEta2);
                            if (!Number.isFinite(eta) || eta <= 0 || eta >= 1) {
                              setEsMsg("Eta-squared (η²) must be strictly between 0 and 1.");
                              return;
                            }
                            setEsMsg(null);
                            setPwEffect(Math.sqrt(eta / (1 - eta)).toFixed(4));
                          }}
                        >
                          Convert η² → f
                        </button>
                      </div>
                    )}
                    {pwTest === "two_proportions" && (
                      <div className="field-row" style={{ alignItems: "flex-end" }}>
                        <div className="field"><label>Prop 1 (p₁)</label><input type="number" step="0.01" value={esP1} onChange={(e) => setEsP1(e.target.value)} /></div>
                        <div className="field"><label>Prop 2 (p₂)</label><input type="number" step="0.01" value={esP2} onChange={(e) => setEsP2(e.target.value)} /></div>
                        <button
                          type="button"
                          className="tb-btn primary"
                          onClick={() => {
                            const p1 = parseFloat(esP1);
                            const p2 = parseFloat(esP2);
                            if (!Number.isFinite(p1) || !Number.isFinite(p2) || p1 <= 0 || p1 >= 1 || p2 <= 0 || p2 >= 1) {
                              setEsMsg("Proportions p₁ and p₂ must be between 0 and 1.");
                              return;
                            }
                            const h = Math.abs(2 * Math.asin(Math.sqrt(p1)) - 2 * Math.asin(Math.sqrt(p2)));
                            if (h <= 0) {
                              setEsMsg("Proportions must differ (p₁ ≠ p₂).");
                              return;
                            }
                            setEsMsg(null);
                            setPwEffect(h.toFixed(4));
                          }}
                        >
                          Use Cohen&apos;s h
                        </button>
                      </div>
                    )}
                    {(pwTest === "correlation" || pwTest === "chi_square") && (
                      <div className="field-row" style={{ alignItems: "flex-end" }}>
                        <div className="field"><label>{pwTest === "correlation" ? "Variance Explained (R²)" : "Effect Size (w²)"}</label><input type="number" step="0.01" value={esR2} onChange={(e) => setEsR2(e.target.value)} /></div>
                        <button
                          type="button"
                          className="tb-btn primary"
                          onClick={() => {
                            const r2 = parseFloat(esR2);
                            if (!Number.isFinite(r2) || r2 <= 0 || (pwTest === "correlation" && r2 >= 1)) {
                              setEsMsg(pwTest === "correlation" ? "R² must be between 0 and 1." : "w² must be > 0.");
                              return;
                            }
                            setEsMsg(null);
                            setPwEffect(Math.sqrt(r2).toFixed(4));
                          }}
                        >
                          {pwTest === "correlation" ? "Use √R²" : "Use √w²"}
                        </button>
                      </div>
                    )}
                    {esMsg && <div style={{ fontSize: 11.5, color: "var(--danger)" }}>{esMsg}</div>}
                  </div>
                </details>
              </>
            )}
          </>
        );
      })()}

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
          <div className="modal-hint">Builds X-bar (Subgroup Means) and R (Subgroup Ranges) SPC Control Charts using ASTM E2587 constants (A₂, D₃, D₄, d₂).</div>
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

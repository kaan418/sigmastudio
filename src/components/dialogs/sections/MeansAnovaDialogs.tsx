import { TransferBox } from "../../TransferBox";
import type { DialogKind } from "../../../types";
import type { DialogFormState } from "../dialogState";

export function MeansAnovaDialogs({ dialog, s }: { dialog: Exclude<DialogKind, null>; s: DialogFormState }) {
  const {
    allNames, numNames, selCols, setSelCols, colA, setColA, colB, setColB, grpCol, setGrpCol,
    groups, colGroups, g1, setG1, g2, setG2, succVal, setSuccVal, alt, setAlt,
    mu0, setMu0, p0Str, setP0Str, sigma0Str, setSigma0Str,
    opt1, setOpt1, opt2, setOpt2, opt3, setOpt3, opt4, setOpt4, opt5, setOpt5,
    anovaLsd, setAnovaLsd, anovaScheffe, setAnovaScheffe, anovaTamhane, setAnovaTamhane,
    anovaDunnett, setAnovaDunnett, anovaDunnettCtrl, setAnovaDunnettCtrl, anovaDunnettSide, setAnovaDunnettSide,
    anovaDuncan, setAnovaDuncan, anovaLeveneMethod, setAnovaLeveneMethod, anovaDescriptives, setAnovaDescriptives,
    anovaHomogeneity, setAnovaHomogeneity, anovaWelch, setAnovaWelch, anovaBrownForsythe, setAnovaBrownForsythe,
    anovaMeansPlot, setAnovaMeansPlot, anovaMissingMode, setAnovaMissingMode,
    pAdjust, setPAdjust,
    sumType, setSumType, sumP, setSP, loadGroups, loadColGroups,
  } = s;

  return (
    <>
      {dialog === "ancova" && (
        <>
          <div className="modal-hint">
            One-Way ANCOVA (Type III SS) comparing factor group means after adjusting for continuous covariate(s), with Estimated Marginal Means (EMM) and Homogeneity of Regression Slopes check.
          </div>
          <div className="field-row">
            <div className="field">
              <label>Dependent Variable (Numeric Y)</label>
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
              <label>Fixed Factor (Grouping Variable)</label>
              <select
                value={grpCol}
                onChange={(e) => {
                  const next = e.target.value;
                  setGrpCol(next);
                  setSelCols((prev) => prev.filter((c) => c !== next));
                }}
              >
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          <TransferBox
            available={numNames.filter((n) => n !== colA && n !== grpCol)}
            selected={selCols.filter((n) => n !== colA && n !== grpCol)}
            onChange={setSelCols}
            rightTitle="Covariate(s) (Numeric)"
          />
        </>
      )}

      {dialog === "manova" && (
        <>
          <div className="modal-hint">
            One-Way MANOVA testing multivariate group differences across multiple continuous outcomes simultaneously (Pillai&apos;s Trace, Wilks&apos; Λ, Hotelling–Lawley, Roy&apos;s Root) plus univariate follow-ups.
          </div>
          <div className="field">
            <label>Grouping Factor</label>
            <select
              value={grpCol}
              onChange={(e) => {
                const next = e.target.value;
                setGrpCol(next);
                setSelCols((prev) => prev.filter((c) => c !== next));
              }}
            >
              {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          </div>
          <TransferBox
            available={numNames.filter((n) => n !== grpCol)}
            selected={selCols.filter((n) => n !== grpCol)}
            onChange={setSelCols}
            rightTitle="Dependent Variables (Numeric ≥ 2)"
          />
        </>
      )}

      {dialog === "mixed_model" && (
        <>
          <div className="modal-hint">
            Two-level Hierarchical Linear Model (HLM) with cluster random intercepts: estimates ICC, τ², σ², REML/ML fixed effects, LRT vs OLS, and BLUP caterpillar intervals.
          </div>
          <div className="field-row">
            <div className="field">
              <label>Dependent Variable (Numeric Y)</label>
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
              <label>Cluster / Grouping Subject</label>
              <select
                value={grpCol}
                onChange={(e) => {
                  const next = e.target.value;
                  setGrpCol(next);
                  setSelCols((prev) => prev.filter((c) => c !== next));
                }}
              >
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          <TransferBox
            available={numNames.filter((n) => n !== colA && n !== grpCol)}
            selected={selCols.filter((n) => n !== colA && n !== grpCol)}
            onChange={setSelCols}
            rightTitle="Fixed Predictors (0 = Null ICC)"
          />
          <div className="check-row">
            <label>
              <input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} />
              Use REML estimation (uncheck for ML)
            </label>
          </div>
        </>
      )}

      {(dialog === "means" || dialog === "one_way_anova" || dialog === "kruskal_wallis") && (
        <>
          <div className="modal-hint">
            {dialog === "means" && "Summarizes Mean, SD, and Median across subgroups with ANOVA F and Eta-Squared (η²)."}
            {dialog === "one_way_anova" && "Tests equality of 3+ group means with Levene's test, Welch ANOVA, and Tukey HSD / Bonferroni / Holm / BH (FDR) / Games-Howell Post-Hoc."}
            {dialog === "kruskal_wallis" && "Nonparametric comparison of 3+ groups with Dunn (Bonferroni / Holm / BH FDR) Post-Hoc."}
          </div>
          <div className="field-row">
            <div className="field"><label>Dependent (Numeric) Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Grouping Factor</label>
              <select
                value={grpCol}
                onChange={(e) => {
                  const next = e.target.value;
                  if (dialog === "one_way_anova") {
                    loadGroups(next);
                    setAnovaDunnettCtrl("");
                  } else {
                    setGrpCol(next);
                  }
                }}
              >
                {allNames.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </div>
          </div>
          {dialog === "one_way_anova" && (
            <>
              <div className="field-group-box" style={{ border: "1px solid var(--border)", borderRadius: 6, padding: "8px 10px", marginTop: 6 }}>
                <div style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-muted)", marginBottom: 6 }}>
                  Post-Hoc — Equal Variances Assumed
                </div>
                <div className="check-row" style={{ flexWrap: "wrap", gap: 10 }}>
                  <label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Tukey HSD</label>
                  <label><input type="checkbox" checked={opt2} onChange={(e) => setOpt2(e.target.checked)} /> Bonferroni</label>
                  <label><input type="checkbox" checked={opt4} onChange={(e) => setOpt4(e.target.checked)} /> Holm</label>
                  <label><input type="checkbox" checked={opt5} onChange={(e) => setOpt5(e.target.checked)} /> BH (FDR)</label>
                  <label><input type="checkbox" checked={anovaLsd} onChange={(e) => setAnovaLsd(e.target.checked)} /> LSD</label>
                  <label><input type="checkbox" checked={anovaScheffe} onChange={(e) => setAnovaScheffe(e.target.checked)} /> Scheffé</label>
                  <label><input type="checkbox" checked={anovaDuncan} onChange={(e) => setAnovaDuncan(e.target.checked)} /> Duncan</label>
                  <label><input type="checkbox" checked={anovaDunnett} onChange={(e) => setAnovaDunnett(e.target.checked)} /> Dunnett</label>
                </div>
                {anovaDunnett && (
                  <div className="field-row" style={{ marginTop: 8 }}>
                    <div className="field">
                      <label>Dunnett Control Category</label>
                      <select value={anovaDunnettCtrl} onChange={(e) => setAnovaDunnettCtrl(e.target.value)}>
                        <option value="">Last category (Default)</option>
                        {groups.map(([k, lbl]) => (
                          <option key={k} value={lbl}>{lbl}</option>
                        ))}
                      </select>
                    </div>
                    <div className="field">
                      <label>Dunnett Test</label>
                      <select value={anovaDunnettSide} onChange={(e) => setAnovaDunnettSide(e.target.value as "two-sided" | "less" | "greater")}>
                        <option value="two-sided">2-sided</option>
                        <option value="less">&lt; Control</option>
                        <option value="greater">&gt; Control</option>
                      </select>
                    </div>
                  </div>
                )}
              </div>

              <div className="field-group-box" style={{ border: "1px solid var(--border)", borderRadius: 6, padding: "8px 10px", marginTop: 8 }}>
                <div style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-muted)", marginBottom: 6 }}>
                  Post-Hoc — Equal Variances Not Assumed
                </div>
                <div className="check-row" style={{ flexWrap: "wrap", gap: 12 }}>
                  <label><input type="checkbox" checked={opt3} onChange={(e) => setOpt3(e.target.checked)} /> Games-Howell</label>
                  <label><input type="checkbox" checked={anovaTamhane} onChange={(e) => setAnovaTamhane(e.target.checked)} /> Tamhane&apos;s T2</label>
                </div>
              </div>

              <div className="field-group-box" style={{ border: "1px solid var(--border)", borderRadius: 6, padding: "8px 10px", marginTop: 8 }}>
                <div style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-muted)", marginBottom: 6 }}>
                  Options
                </div>
                <div className="field-row">
                  <div className="field">
                    <label>Levene Variance Test</label>
                    <select value={anovaLeveneMethod} onChange={(e) => setAnovaLeveneMethod(e.target.value as "mean" | "median" | "both")}>
                      <option value="mean">Based on Mean (Default)</option>
                      <option value="median">Based on Median (Brown–Forsythe)</option>
                      <option value="both">Both (Mean &amp; Median)</option>
                    </select>
                  </div>
                  <div className="field">
                    <label>Missing Values <span style={{ fontSize: 10.5, fontWeight: 400, color: "var(--text-muted)" }}>(command syntax parity)</span></label>
                    <select value={anovaMissingMode} onChange={(e) => setAnovaMissingMode(e.target.value as "analysis" | "listwise")}>
                      <option value="analysis">Exclude cases analysis by analysis</option>
                      <option value="listwise">Exclude cases listwise</option>
                    </select>
                  </div>
                </div>
                <div className="check-row" style={{ flexWrap: "wrap", gap: 10, marginTop: 6 }}>
                  <label><input type="checkbox" checked={anovaDescriptives} onChange={(e) => setAnovaDescriptives(e.target.checked)} /> Descriptives</label>
                  <label><input type="checkbox" checked={anovaHomogeneity} onChange={(e) => setAnovaHomogeneity(e.target.checked)} /> Homogeneity of variance</label>
                  <label><input type="checkbox" checked={anovaWelch} onChange={(e) => setAnovaWelch(e.target.checked)} /> Welch</label>
                  <label><input type="checkbox" checked={anovaBrownForsythe} onChange={(e) => setAnovaBrownForsythe(e.target.checked)} /> Brown–Forsythe</label>
                  <label><input type="checkbox" checked={anovaMeansPlot} onChange={(e) => setAnovaMeansPlot(e.target.checked)} /> Means plot</label>
                </div>
              </div>
            </>
          )}
          {dialog === "kruskal_wallis" && (
            <div className="field-row" style={{ alignItems: "center" }}>
              <div className="check-row"><label><input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} /> Include Dunn Post-Hoc</label></div>
              {opt1 && (
                <div className="field">
                  <label>Dunn p-Adjustment</label>
                  <select value={pAdjust === "none" ? "bonferroni" : pAdjust} onChange={(e) => setPAdjust(e.target.value as "bonferroni" | "holm" | "fdr")}>
                    <option value="bonferroni">Bonferroni</option>
                    <option value="holm">Holm (Step-Down)</option>
                    <option value="fdr">Benjamini–Hochberg (FDR)</option>
                  </select>
                </div>
              )}
            </div>
          )}
        </>
      )}

      {dialog === "two_way_anova" && (
        <>
          <div className="modal-hint">Evaluates two categorical factors and their interaction (Factor A × Factor B) with Type III SS and an Interaction Plot.</div>
          <div className="field"><label>Dependent (Numeric) Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          <div className="field-row">
            <div className="field"><label>Factor A (X-Axis)</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Factor B (Lines)</label><select value={grpCol} onChange={(e) => setGrpCol(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "repeated_anova" && (
        <>
          <div className="modal-hint">One-Way Within-Subjects Repeated Measures ANOVA with Greenhouse-Geisser ε correction, Partial η², pairwise tests, and 95% CI Profile Plot.</div>
          <TransferBox available={numNames} selected={selCols} onChange={setSelCols} rightTitle="Repeated Measures (≥2)" />
          <div className="field">
            <label>Pairwise p-Value Adjustment</label>
            <select value={pAdjust === "none" ? "bonferroni" : pAdjust} onChange={(e) => setPAdjust(e.target.value as "bonferroni" | "holm" | "fdr")}>
              <option value="bonferroni">Bonferroni</option>
              <option value="holm">Holm (Step-Down)</option>
              <option value="fdr">Benjamini–Hochberg (FDR)</option>
            </select>
          </div>
        </>
      )}

      {dialog === "one_sample_t" && (
        <>
          <div className="modal-hint">Tests whether a sample mean differs from a hypothesized value (μ₀), reporting t, df, p-value, CI, and Cohen's d.</div>
          <div className="field-row">
            <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={mu0} placeholder="Enter the value to test" onChange={(e) => setMu0(e.target.value)} /></div>
          </div>
          <div className="field">
            <label>Alternative Hypothesis (H₁)</label>
            <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
              <option value="two-sided">Two-sided (μ ≠ μ₀)</option>
              <option value="greater">Right-tailed (μ &gt; μ₀)</option>
              <option value="less">Left-tailed (μ &lt; μ₀)</option>
            </select>
          </div>
        </>
      )}

      {(dialog === "two_sample_t" || dialog === "mann_whitney" || dialog === "two_variances") && (
        <>
          <div className="modal-hint">
            {dialog === "two_sample_t" && "Compares two independent group means using Welch's t-test by default (Levene's test and Student's t-test are also reported)."}
            {dialog === "mann_whitney" && "Nonparametric comparison of two independent groups using Mann-Whitney U."}
            {dialog === "two_variances" && "Tests equality of two group variances using both F-test and robust Levene's test."}
          </div>
          <div className="field-row">
            <div className="field"><label>Test Variable (Numeric)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => loadGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          <div className="field-row">
            <div className="field"><label>Group 1</label><select value={g1} onChange={(e) => setG1(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
            <div className="field"><label>Group 2</label><select value={g2} onChange={(e) => setG2(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
          </div>
          {dialog === "two_sample_t" && (
            <>
              <div className="field">
                <label>Alternative Hypothesis (H₁)</label>
                <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                  <option value="two-sided">Two-sided (μ₁ ≠ μ₂)</option>
                  <option value="greater">Right-tailed (μ₁ &gt; μ₂)</option>
                  <option value="less">Left-tailed (μ₁ &lt; μ₂)</option>
                </select>
              </div>
              <div className="check-row">
                <label>
                  <input type="checkbox" checked={opt1} onChange={(e) => setOpt1(e.target.checked)} />
                  Assume equal variances (Student&apos;s t-test; default is Welch&apos;s)
                </label>
              </div>
            </>
          )}
        </>
      )}

      {dialog === "one_proportion" && (
        <>
          <div className="modal-hint">Tests whether the observed proportion of a category in a column equals p₀ (Exact Binomial + Wilson CI).</div>
          <div className="field-row">
            <div className="field"><label>Categorical Column</label><select value={colA} onChange={(e) => loadColGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Success Event Value</label><select value={succVal} onChange={(e) => setSuccVal(e.target.value)}>{colGroups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
          </div>
          <div className="field-row">
            <div className="field"><label>Hypothesized Proportion (p₀)</label><input type="number" step="any" value={p0Str} onChange={(e) => setP0Str(e.target.value)} /></div>
            <div className="field">
              <label>Alternative (H₁)</label>
              <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                <option value="two-sided">Two-sided (p ≠ p₀)</option>
                <option value="greater">Greater (p &gt; p₀)</option>
                <option value="less">Less (p &lt; p₀)</option>
              </select>
            </div>
          </div>
        </>
      )}

      {dialog === "two_proportions" && (
        <>
          <div className="modal-hint">Compares the success proportion of an event across two independent groups directly from your dataset.</div>
          <div className="field-row">
            <div className="field"><label>Outcome Column</label><select value={colA} onChange={(e) => loadColGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Success Event Value</label><select value={succVal} onChange={(e) => setSuccVal(e.target.value)}>{colGroups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
          </div>
          <div className="field-row">
            <div className="field"><label>Grouping Variable</label><select value={grpCol} onChange={(e) => loadGroups(e.target.value)}>{allNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field">
              <label>Alternative (H₁)</label>
              <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                <option value="two-sided">Two-sided (p₁ ≠ p₂)</option>
                <option value="greater">Greater (p₁ &gt; p₂)</option>
                <option value="less">Less (p₁ &lt; p₂)</option>
              </select>
            </div>
          </div>
          <div className="field-row">
            <div className="field"><label>Group 1</label><select value={g1} onChange={(e) => setG1(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
            <div className="field"><label>Group 2</label><select value={g2} onChange={(e) => setG2(e.target.value)}>{groups.map(([k, l]) => <option key={k} value={k}>{k} — {l}</option>)}</select></div>
          </div>
        </>
      )}

      {dialog === "one_variance" && (
        <>
          <div className="modal-hint">Tests whether a column's standard deviation differs from a hypothesized σ₀ using the Chi-Square variance test.</div>
          <div className="field-row">
            <div className="field"><label>Numeric Variable</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Hypothesized SD (σ₀)</label><input type="number" step="any" value={sigma0Str} placeholder="Enter the SD to test" onChange={(e) => setSigma0Str(e.target.value)} /></div>
          </div>
          <div className="field">
            <label>Alternative (H₁)</label>
            <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
              <option value="two-sided">Two-sided (σ ≠ σ₀)</option>
              <option value="greater">Greater (σ &gt; σ₀)</option>
              <option value="less">Less (σ &lt; σ₀)</option>
            </select>
          </div>
        </>
      )}

      {(dialog === "paired_t" || dialog === "wilcoxon") && (
        <>
          <div className="modal-hint">
            {dialog === "paired_t" ? "Tests whether the mean difference between two paired measurements differs from zero." : "Nonparametric Wilcoxon Signed-Rank test comparing two paired measurements."}
          </div>
          <div className="field-row">
            <div className="field"><label>Variable 1 (Before)</label><select value={colA} onChange={(e) => setColA(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
            <div className="field"><label>Variable 2 (After)</label><select value={colB} onChange={(e) => setColB(e.target.value)}>{numNames.map((n) => <option key={n} value={n}>{n}</option>)}</select></div>
          </div>
          {dialog === "paired_t" && (
            <div className="field">
              <label>Alternative Hypothesis (H₁)</label>
              <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                <option value="two-sided">Two-sided (Variable 1 ≠ Variable 2)</option>
                <option value="greater">Right-tailed (Variable 1 &gt; Variable 2)</option>
                <option value="less">Left-tailed (Variable 1 &lt; Variable 2)</option>
              </select>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                Difference tested: <strong>{colA} − {colB}</strong>.{" "}
                {alt === "greater" ? `H₁: ${colA} is higher on average than ${colB}.` : alt === "less" ? `H₁: ${colA} is lower on average than ${colB}.` : "H₁: the mean difference is not zero."}
              </div>
            </div>
          )}
        </>
      )}

      {dialog === "summarized_test" && (
        <>
          <div className="modal-hint">Summarized hypothesis calculator: run Z, 1-t, 2-t, 1-Proportion, 2-Proportions, or 1-Variance tests directly from summary numbers.</div>
          <div className="field-row">
            <div className="field">
              <label>Test Type</label>
              <select value={sumType} onChange={(e) => setSumType(e.target.value)}>
                <option value="one_sample_z">1-Sample Z-Test (Known σ)</option>
                <option value="one_sample_t">1-Sample t-Test</option>
                <option value="two_sample_t">2-Sample t-Test (Student &amp; Welch)</option>
                <option value="one_proportion">1-Proportion Exact Test</option>
                <option value="two_proportions">2-Proportions Pooled z-Test</option>
                <option value="one_variance">1-Variance Chi-Square Test</option>
              </select>
            </div>
            <div className="field">
              <label>Alternative (H₁)</label>
              <select value={alt} onChange={(e) => setAlt(e.target.value as "two-sided" | "greater" | "less")}>
                <option value="two-sided">Two-sided (≠)</option>
                <option value="greater">Greater (&gt;)</option>
                <option value="less">Less (&lt;)</option>
              </select>
            </div>
          </div>
          {sumType === "one_sample_z" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample Mean</label><input type="number" step="any" value={sumP.mean} onChange={(e) => setSP("mean", e.target.value)} /></div><div className="field"><label>Known σ</label><input type="number" step="any" value={sumP.sigma} onChange={(e) => setSP("sigma", e.target.value)} /></div><div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={sumP.mu0} onChange={(e) => setSP("mu0", e.target.value)} /></div></div>)}
          {sumType === "one_sample_t" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample Mean</label><input type="number" step="any" value={sumP.mean} onChange={(e) => setSP("mean", e.target.value)} /></div><div className="field"><label>Sample SD</label><input type="number" step="any" value={sumP.sd} onChange={(e) => setSP("sd", e.target.value)} /></div><div className="field"><label>Test Value (μ₀)</label><input type="number" step="any" value={sumP.mu0} onChange={(e) => setSP("mu0", e.target.value)} /></div></div>)}
          {sumType === "two_sample_t" && (<div className="field-row"><div className="field"><label>N₁</label><input type="number" value={sumP.n1} onChange={(e) => setSP("n1", e.target.value)} /></div><div className="field"><label>N₂</label><input type="number" value={sumP.n2} onChange={(e) => setSP("n2", e.target.value)} /></div><div className="field"><label>Mean₁</label><input type="number" step="any" value={sumP.mean1} onChange={(e) => setSP("mean1", e.target.value)} /></div><div className="field"><label>Mean₂</label><input type="number" step="any" value={sumP.mean2} onChange={(e) => setSP("mean2", e.target.value)} /></div><div className="field"><label>SD₁</label><input type="number" step="any" value={sumP.sd1} onChange={(e) => setSP("sd1", e.target.value)} /></div><div className="field"><label>SD₂</label><input type="number" step="any" value={sumP.sd2} onChange={(e) => setSP("sd2", e.target.value)} /></div></div>)}
          {sumType === "one_proportion" && (<div className="field-row"><div className="field"><label>Successes (X)</label><input type="number" value={sumP.x} onChange={(e) => setSP("x", e.target.value)} /></div><div className="field"><label>Trials (N)</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Hypothesized p₀</label><input type="number" step="any" value={sumP.p0} onChange={(e) => setSP("p0", e.target.value)} /></div></div>)}
          {sumType === "two_proportions" && (<div className="field-row"><div className="field"><label>X₁</label><input type="number" value={sumP.x1} onChange={(e) => setSP("x1", e.target.value)} /></div><div className="field"><label>N₁</label><input type="number" value={sumP.n1} onChange={(e) => setSP("n1", e.target.value)} /></div><div className="field"><label>X₂</label><input type="number" value={sumP.x2} onChange={(e) => setSP("x2", e.target.value)} /></div><div className="field"><label>N₂</label><input type="number" value={sumP.n2} onChange={(e) => setSP("n2", e.target.value)} /></div></div>)}
          {sumType === "one_variance" && (<div className="field-row"><div className="field"><label>N</label><input type="number" value={sumP.n} onChange={(e) => setSP("n", e.target.value)} /></div><div className="field"><label>Sample SD (s)</label><input type="number" step="any" value={sumP.sd} onChange={(e) => setSP("sd", e.target.value)} /></div><div className="field"><label>Hypothesized σ₀</label><input type="number" step="any" value={sumP.sigma0} onChange={(e) => setSP("sigma0", e.target.value)} /></div></div>)}
        </>
      )}
    </>
  );
}

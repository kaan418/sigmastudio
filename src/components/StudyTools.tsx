import { useState } from "react";
import { AlertTriangle, ArrowLeft, CheckCircle2, Compass, Info, X } from "lucide-react";
import type { AnalysisResult, AssumptionGuard, ColumnPeek, DialogKind } from "../types";

interface WizardProps {
  open: boolean;
  onClose: () => void;
  onPick: (kind: Exclude<DialogKind, null | "value_labels">) => void;
}

type WizStep =
  | "root"
  | "compare"
  | "compare_2"
  | "compare_3"
  | "relate"
  | "categorical"
  | "describe";

export function WhichTestWizard({ open, onClose, onPick }: WizardProps) {
  const [step, setStep] = useState<WizStep>("root");
  if (!open) return null;

  const choose = (kind: Exclude<DialogKind, null | "value_labels">) => {
    setStep("root");
    onClose();
    onPick(kind);
  };

  const close = () => {
    setStep("root");
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={close}>
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="wizard-modal-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="wizard-modal-title" style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Compass size={16} strokeWidth={1.75} />
            Which Statistical Test Should I Use?
          </span>
          <button className="tb-btn ghost" onClick={close} aria-label="Close"><X size={15} /></button>
        </div>
        <div className="modal-body">
          {step !== "root" && (
            <div>
              <button className="tb-btn" onClick={() => setStep("root")}>
                <ArrowLeft size={13} /> Back to Start
              </button>
            </div>
          )}

          {step === "root" && (
            <>
              <div className="modal-hint">Pick your research goal in 2 clicks — SigmaStudio will open the right test with its assumptions ready.</div>
              <div className="wiz-grid">
                <button className="wiz-card" onClick={() => setStep("compare")}>
                  <strong>Compare Group Means / Medians</strong>
                  <span>Test 1 sample vs target, 2 groups (e.g. Male vs Female), or 3+ groups.</span>
                </button>
                <button className="wiz-card" onClick={() => setStep("relate")}>
                  <strong>Relationships &amp; Prediction</strong>
                  <span>Correlation, Linear/Logistic Regression, PCA, or Clustering.</span>
                </button>
                <button className="wiz-card" onClick={() => setStep("categorical")}>
                  <strong>Categorical &amp; Proportions</strong>
                  <span>Crosstabs Chi-Square, Goodness-of-Fit, 1/2 Proportions, McNemar.</span>
                </button>
                <button className="wiz-card" onClick={() => setStep("describe")}>
                  <strong>Explore, Quality &amp; Time Series</strong>
                  <span>Descriptives, Normality checks, SPC I-MR, Forecasting, Power.</span>
                </button>
              </div>
            </>
          )}

          {step === "compare" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("one_sample_t")}>
                <strong>1 Sample vs Known Value (μ₀)</strong>
                <span>One-Sample t-Test (e.g. is average claim = 25,000?).</span>
              </button>
              <button className="wiz-card" onClick={() => setStep("compare_2")}>
                <strong>2 Groups or Before/After</strong>
                <span>Independent t, Paired t, Mann-Whitney U, or Wilcoxon.</span>
              </button>
              <button className="wiz-card" onClick={() => setStep("compare_3")}>
                <strong>3+ Groups or Repeated Measures</strong>
                <span>One-Way ANOVA, Two-Way ANOVA, Kruskal-Wallis, or Friedman.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("summarized_test")}>
                <strong>No Raw Data (Only N, Mean, SD)</strong>
                <span>Summarized Hypothesis Tests calculator (from N, Mean, SD).</span>
              </button>
            </div>
          )}

          {step === "compare_2" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("two_sample_t")}>
                <strong>2 Independent Groups (Normal)</strong>
                <span>Independent Samples t-Test (includes Levene &amp; Welch).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("mann_whitney")}>
                <strong>2 Independent Groups (Non-Normal)</strong>
                <span>Mann-Whitney U Test (compares medians / ranks).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("paired_t")}>
                <strong>Paired / Before-After (Normal)</strong>
                <span>Paired-Samples t-Test on matched observations.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("wilcoxon")}>
                <strong>Paired / Before-After (Non-Normal)</strong>
                <span>Wilcoxon Signed-Rank Test.</span>
              </button>
            </div>
          )}

          {step === "compare_3" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("one_way_anova")}>
                <strong>3+ Independent Groups (Normal)</strong>
                <span>One-Way ANOVA + Welch + Tukey / Bonferroni / Games-Howell.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("kruskal_wallis")}>
                <strong>3+ Independent Groups (Non-Normal)</strong>
                <span>Kruskal-Wallis H Test + Dunn Bonferroni Post-Hoc.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("two_way_anova")}>
                <strong>2 Categorical Factors (Interaction)</strong>
                <span>Two-Way ANOVA + Interaction Profile Plot.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("repeated_anova")}>
                <strong>3+ Repeated Measurements (Normal)</strong>
                <span>Repeated Measures ANOVA + Greenhouse-Geisser ε &amp; Bonferroni.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("friedman")}>
                <strong>3+ Repeated Measurements (Non-Normal)</strong>
                <span>Friedman Test + Kendall's W.</span>
              </button>
            </div>
          )}

          {step === "relate" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("correlation")}>
                <strong>Strength of Association</strong>
                <span>Correlation Matrix (Pearson r, Spearman ρ, Kendall τ-b).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("regression")}>
                <strong>Predict a Numeric Outcome (Y)</strong>
                <span>Linear Regression (OLS, R², VIF, Durbin-Watson, PRE_/RES_).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("logistic")}>
                <strong>Predict a Binary Outcome (0/1)</strong>
                <span>Binary Logistic Regression with Odds Ratios Exp(B).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("factor_pca")}>
                <strong>Reduce Dimensions / Scale Check</strong>
                <span>Factor Analysis / PCA (+ Varimax, KMO, Scree Plot).</span>
              </button>
            </div>
          )}

          {step === "categorical" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("chisquare")}>
                <strong>Independence of 2 Categories</strong>
                <span>Crosstabs &amp; Pearson Chi-Square + Cramér's V.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("gof_chisquare")}>
                <strong>Observed vs Expected Proportions</strong>
                <span>Chi-Square Goodness-of-Fit Test.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("two_proportions")}>
                <strong>Compare Rates Across 2 Groups</strong>
                <span>2-Proportions Pooled z-Test (Raw Data).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("mcnemar")}>
                <strong>Paired 2×2 Binary Change</strong>
                <span>McNemar Test (Yates χ² + Exact Binomial p).</span>
              </button>
            </div>
          )}

          {step === "describe" && (
            <div className="wiz-grid">
              <button className="wiz-card" onClick={() => choose("normality")}>
                <strong>Check Normality First</strong>
                <span>Shapiro-Wilk, Anderson-Darling, K-S + Normal Q-Q Plot.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("graphical_summary")}>
                <strong>All-in-One Numeric Profile</strong>
                <span>Graphical Summary (Anderson-Darling + 95% CIs + Histogram).</span>
              </button>
              <button className="wiz-card" onClick={() => choose("imr_chart")}>
                <strong>Process Stability (SPC)</strong>
                <span>I-MR Control Chart with 3σ UCL/LCL limits.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("process_capability")}>
                <strong>Process Capability (Six Sigma)</strong>
                <span>Cp, Cpk, Pp, Ppk, and Expected PPM vs LSL / USL.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("kaplan_meier")}>
                <strong>Time-to-Event / Survival</strong>
                <span>Kaplan-Meier Survival Curve S(t) + Mantel-Cox Log-Rank.</span>
              </button>
              <button className="wiz-card" onClick={() => choose("power")}>
                <strong>How Many Samples Do I Need?</strong>
                <span>Power &amp; Sample Size Analysis + Power Curve.</span>
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

interface PeekProps {
  peek: ColumnPeek | null;
  onClose: () => void;
  onQuickAction: (kind: DialogKind) => void;
}

export function ColumnPeekBar({ peek, onClose, onQuickAction }: PeekProps) {
  if (!peek) return null;
  const maxBin = Math.max(1, ...peek.bins);
  return (
    <div className="peek-bar">
      <div className="peek-meta">
        <span className="peek-name">{peek.name}</span>
        {peek.label && <span style={{ fontSize: 11.5, color: "var(--text-muted)" }}>({peek.label})</span>}
        <span className="peek-stat">N=<strong>{peek.valid_n}</strong></span>
        {peek.missing_n > 0 && <span className="peek-stat">Miss=<strong>{peek.missing_n}</strong></span>}
        {peek.is_numeric && peek.mean !== null && (
          <>
            <span className="peek-stat">Mean=<strong>{peek.mean.toFixed(2)}</strong></span>
            <span className="peek-stat">SD=<strong>{peek.sd?.toFixed(2)}</strong></span>
            <span className="peek-stat">Med=<strong>{peek.median?.toFixed(2)}</strong></span>
            <span className="peek-stat">Range=<strong>[{peek.min?.toFixed(1)}, {peek.max?.toFixed(1)}]</strong></span>
          </>
        )}
        {!peek.is_numeric && peek.top_cats.length > 0 && (
          <span className="peek-stat">
            Top: {peek.top_cats.slice(0, 3).map(([k, c]) => `${k} (${c})`).join(" · ")}
          </span>
        )}
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
        {peek.is_numeric && peek.bins.length > 0 && (
          <svg className="spark-svg" viewBox="0 0 108 26" aria-label="Mini histogram">
            {peek.bins.map((b, i) => {
              const h = Math.max(2, Math.round((b / maxBin) * 24));
              return (
                <rect
                  key={i}
                  x={i * 9 + 1}
                  y={25 - h}
                  width={7}
                  height={h}
                  rx={1.5}
                  fill="var(--primary)"
                  opacity={0.85}
                />
              );
            })}
          </svg>
        )}
        <button className="tb-btn" onClick={() => onQuickAction(peek.is_numeric ? "normality" : "frequencies")}>
          {peek.is_numeric ? "Normality" : "Frequencies"}
        </button>
        <button className="tb-btn" onClick={() => onQuickAction(peek.is_numeric ? "g_histogram" : "g_pareto")}>
          {peek.is_numeric ? "Histogram" : "Pareto"}
        </button>
        <button className="tb-btn ghost" onClick={onClose} title="Close Quick Peek"><X size={14} /></button>
      </div>
    </div>
  );
}

interface BadgeSpec {
  ok: boolean;
  text: string;
  actionLabel?: string;
  actionKind?: Exclude<DialogKind, null | "value_labels">;
}

/** p cell or text ("0.0461", "< .001") → number for comparison + label for display. */
function readP(raw: unknown): { value: number; label: string } | null {
  if (raw === null || raw === undefined || raw === "") return null;
  const s = String(raw).trim();
  if (s.startsWith("<")) return { value: 0, label: "p < .001" };
  const value = Number(s);
  return Number.isNaN(value) ? null : { value, label: `p = ${value.toFixed(4)}` };
}

export function AssumptionBadges({
  res,
  alpha = 0.05,
  onOpenDialog,
}: {
  res: AnalysisResult;
  alpha?: number;
  onOpenDialog: (kind: Exclude<DialogKind, null | "value_labels">) => void;
}) {
  const badges: BadgeSpec[] = [];
  const tLower = res.title.toLowerCase();
  const splitPrefix = (caption: string) => {
    const m = caption.match(/^(\[[^\]]+\])\s*/);
    return m ? `${m[1]} ` : "";
  };

  // Independent t-Test Levene check (supports Split File multiple tables)
  if (tLower.includes("independent samples t-test")) {
    for (const tbl of res.tables) {
      if (tbl.caption.includes("Independent Samples Test") && tbl.rows[0]) {
        const levP = readP(tbl.rows[0][2]);
        if (levP) {
          const pfx = splitPrefix(tbl.caption);
          if (levP.value >= alpha) {
            badges.push({ ok: true, text: `${pfx}Equal variances plausible (Levene ${levP.label} ≥ α=${alpha})` });
          } else {
            badges.push({ ok: false, text: `${pfx}Unequal variances (Levene ${levP.label} < α=${alpha}) — read Welch row` });
          }
        }
      }
    }
    badges.push({ ok: true, text: "Non-normal data?", actionLabel: "Try Mann-Whitney U", actionKind: "mann_whitney" });
  }

  // One-Way ANOVA Levene check (supports Split File multiple tables)
  if (tLower.includes("one-way anova")) {
    for (const tbl of res.tables) {
      const m = tbl.caption.match(/Levene p (?:= )?(< \.001|[0-9.]+)/);
      const lp = m ? readP(m[1]) : null;
      if (lp) {
        const pfx = splitPrefix(tbl.caption);
        badges.push(
          lp.value >= alpha
            ? { ok: true, text: `${pfx}Homogeneity of variances met (Levene ${lp.label} ≥ α=${alpha})` }
            : { ok: false, text: `${pfx}Unequal variances (Levene ${lp.label} < α=${alpha}) — use Welch & Games-Howell` }
        );
      }
    }
    badges.push({ ok: true, text: "Skewed groups?", actionLabel: "Try Kruskal-Wallis H", actionKind: "kruskal_wallis" });
  }

  // Normality check
  if (tLower.includes("normality")) {
    if (res.reject_h0) {
      badges.push({
        ok: false,
        text: "Departure from normality detected",
        actionLabel: "Use Nonparametric Tests",
        actionKind: "mann_whitney",
      });
    } else if (res.reject_h0 === false) {
      badges.push({ ok: true, text: "Normality assumption holds — parametric tests appropriate" });
    }
  }

  // Linear Regression Durbin-Watson (supports Split File multiple tables)
  if (tLower.includes("linear regression")) {
    for (const tbl of res.tables) {
      if (tbl.caption.includes("Model Summary") && tbl.rows[0]) {
        const dw = Number(tbl.rows[0][4]);
        if (!Number.isNaN(dw)) {
          const pfx = splitPrefix(tbl.caption);
          badges.push(
            dw >= 1.5 && dw <= 2.5
              ? { ok: true, text: `${pfx}Independent residuals (Durbin-Watson = ${dw.toFixed(2)})` }
              : { ok: false, text: `${pfx}Possible residual autocorrelation (DW = ${dw.toFixed(2)})` }
          );
        }
      }
    }
  }

  // PCA KMO (supports Split File multiple tables)
  if (tLower.includes("factor analysis")) {
    for (const tbl of res.tables) {
      if (tbl.caption.includes("KMO") && tbl.rows[0]) {
        const kmo = Number(tbl.rows[0][0]);
        if (!Number.isNaN(kmo)) {
          const pfx = splitPrefix(tbl.caption);
          badges.push(
            kmo >= 0.6
              ? { ok: true, text: `${pfx}Sampling adequacy met (KMO = ${kmo.toFixed(3)})` }
              : { ok: false, text: `${pfx}Low sampling adequacy (KMO = ${kmo.toFixed(3)} < 0.60)` }
          );
        }
      }
    }
  }

  if (badges.length === 0) return null;

  return (
    <div className="assumption-row">
      {badges.map((b, i) => (
        <span key={i} className={`assump-badge ${b.ok ? "ok" : "warn"}`}>
          {b.ok ? <CheckCircle2 size={13} /> : <AlertTriangle size={13} />}
          <span>{b.text}</span>
          {b.actionLabel && b.actionKind && (
            <button className="assump-action" onClick={() => onOpenDialog(b.actionKind!)}>
              {b.actionLabel}
            </button>
          )}
        </span>
      ))}
    </div>
  );
}

export function AssumptionGuardBanner({
  guards,
  onRunRequest,
}: {
  guards?: AssumptionGuard[];
  onRunRequest: (req: Record<string, unknown>, label: string) => void;
}) {
  if (!guards || guards.length === 0) return null;

  return (
    <div className="guard-stack">
      {guards.map((g, i) => (
        <div key={i} className={`guard-banner ${g.severity === "warning" ? "warning" : "info"}`}>
          {g.severity === "warning" ? <AlertTriangle size={15} /> : <Info size={15} />}
          <span className="guard-text">
            <strong>{g.assumption}:</strong> {g.message}
          </span>
          {g.action_label && g.action_request && (
            <button
              type="button"
              className="guard-action-btn"
              onClick={() => onRunRequest(g.action_request!, g.action_label!)}
            >
              {g.action_label}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

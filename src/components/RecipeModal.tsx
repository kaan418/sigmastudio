import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  FileSpreadsheet,
  FolderOpen,
  ListChecks,
  Play,
  Save,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { api, type ExternalFileInfo } from "../api";
import { PLOT_THEMES } from "./EChartBox";
import type {
  ApplyRecipeDto,
  OutputItem,
  PlotThemeId,
  RecipeCompatibility,
  RecipeRunResult,
  RecipeStep,
  SigmaRecipe,
} from "../types";

interface RecipeModalProps {
  open: boolean;
  initialRecipe: SigmaRecipe | null;
  outputs: OutputItem[];
  onClose: () => void;
  onApplied: (dto: ApplyRecipeDto, replaceOutputs: boolean) => Promise<void>;
  notify: (msg: string, err?: boolean) => void;
}

const RECIPE_FORMAT = "sigmastudio-recipe-v1";

function stepKindLabel(step: RecipeStep): { tag: string; cls: string; title: string } {
  switch (step.step_type) {
    case "Transform":
      return { tag: "Transform", cls: "transform", title: step.label };
    case "SetFilter":
      return {
        tag: "Filter",
        cls: "view",
        title: `${step.col_name} ${step.operator} ${step.value}`.trim(),
      };
    case "ClearFilter":
      return { tag: "Filter", cls: "view", title: "Clear Active Filter" };
    case "SetSplit":
      return {
        tag: "Split",
        cls: "view",
        title: step.col_name ? `Split by ${step.col_name}` : "Clear Split File",
      };
    case "Analysis":
      return { tag: "Analysis", cls: "analysis", title: step.label };
  }
}

export function RecipeModal({
  open,
  initialRecipe,
  outputs,
  onClose,
  onApplied,
  notify,
}: RecipeModalProps) {
  const [tab, setTab] = useState<"build" | "apply">("build");
  const [recipe, setRecipe] = useState<SigmaRecipe>({
    format: RECIPE_FORMAT,
    version: "0.3.0",
    name: "Workflow Recipe",
    description: "",
    created_at: "",
    steps: [],
  });
  const [enabled, setEnabled] = useState<boolean[]>([]);
  const [targetMode, setTargetMode] = useState<"current" | "external">("current");
  const [externalFile, setExternalFile] = useState<ExternalFileInfo | null>(null);
  const [compat, setCompat] = useState<RecipeCompatibility | null>(null);
  const [compatErr, setCompatErr] = useState<string | null>(null);
  const [columnMap, setColumnMap] = useState<Record<string, string>>({});
  const [stopOnTransformErr, setStopOnTransformErr] = useState(true);
  const [replaceOutputs, setReplaceOutputs] = useState(false);
  const [running, setRunning] = useState(false);
  const [runReport, setRunReport] = useState<RecipeRunResult | null>(null);

  useEffect(() => {
    if (!open) return;
    let active = true;
    setRunReport(null);
    setCompatErr(null);

    if (initialRecipe) {
      setRecipe(initialRecipe);
      setEnabled(initialRecipe.steps.map(() => true));
      setTab("apply");
      return;
    }

    (async () => {
      try {
        const viewAndTransformSteps = await api.getSessionRecipeSteps();
        if (!active) return;
        const analysisSteps: RecipeStep[] = [...outputs]
          .reverse()
          .filter((o) => Boolean(o.request))
          .map((o) => ({
            step_type: "Analysis",
            label: o.result.title,
            request: o.request!,
            chart_styles: (o.result.charts ?? []).map((c) => c.style ?? null),
          }));
        const allSteps = [...viewAndTransformSteps, ...analysisSteps];
        setRecipe({
          format: RECIPE_FORMAT,
          version: "0.3.0",
          name: "Workflow Recipe",
          description: "",
          created_at: new Date().toISOString().slice(0, 10),
          steps: allSteps,
        });
        setEnabled(allSteps.map(() => true));
        setTab("build");
      } catch (e) {
        if (active) notify(String(e), true);
      }
    })();

    return () => {
      active = false;
    };
  }, [open, initialRecipe, outputs, notify]);

  const activeRecipe: SigmaRecipe = useMemo(
    () => ({
      ...recipe,
      steps: recipe.steps.filter((_, i) => enabled[i] !== false),
    }),
    [recipe, enabled]
  );

  const extPath = targetMode === "external" ? externalFile?.path ?? null : null;

  useEffect(() => {
    if (!open || tab !== "apply") return;
    if (activeRecipe.steps.length === 0) {
      setCompat(null);
      setCompatErr(null);
      return;
    }
    if (targetMode === "external" && !extPath) {
      setCompat(null);
      setCompatErr(null);
      return;
    }
    let cancelled = false;
    api
      .inspectRecipeCompatibility(activeRecipe, extPath)
      .then((res) => {
        if (cancelled) return;
        setCompat(res);
        setCompatErr(null);
        setColumnMap((prev) => {
          const next: Record<string, string> = {};
          for (const missing of res.missing_columns) {
            const existing = prev[missing];
            if (existing && res.available_columns.includes(existing)) {
              next[missing] = existing;
            } else if (res.suggested_map[missing]) {
              next[missing] = res.suggested_map[missing];
            }
          }
          return next;
        });
      })
      .catch((err) => {
        if (cancelled) return;
        setCompat(null);
        setCompatErr(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [open, tab, activeRecipe, targetMode, extPath]);

  if (!open) return null;

  const moveStep = (idx: number, dir: -1 | 1) => {
    const target = idx + dir;
    if (target < 0 || target >= recipe.steps.length) return;
    const nextSteps = [...recipe.steps];
    const nextEnabled = [...enabled];
    [nextSteps[idx], nextSteps[target]] = [nextSteps[target], nextSteps[idx]];
    [nextEnabled[idx], nextEnabled[target]] = [nextEnabled[target], nextEnabled[idx]];
    setRecipe({ ...recipe, steps: nextSteps });
    setEnabled(nextEnabled);
  };

  const removeStep = (idx: number) => {
    setRecipe({ ...recipe, steps: recipe.steps.filter((_, i) => i !== idx) });
    setEnabled(enabled.filter((_, i) => i !== idx));
  };

  const handleSaveRecipe = async () => {
    if (activeRecipe.steps.length === 0) {
      notify("Enable or load at least one recipe step before saving.", true);
      return;
    }
    if (!activeRecipe.name.trim()) {
      notify("Enter a recipe name before saving.", true);
      return;
    }
    try {
      const msg = await api.saveRecipeDialog(activeRecipe);
      if (msg) notify(msg);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handleLoadRecipe = async () => {
    try {
      const loaded = await api.loadRecipeDialog();
      if (!loaded) return;
      setRecipe(loaded);
      setEnabled(loaded.steps.map(() => true));
      setRunReport(null);
      notify(`Loaded recipe "${loaded.name}" (${loaded.steps.length} steps)`);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handleClearSessionSteps = async () => {
    try {
      await api.clearSessionRecipeSteps();
      const nonSession = recipe.steps.filter((s) => s.step_type === "Analysis");
      setRecipe({ ...recipe, steps: nonSession });
      setEnabled(nonSession.map(() => true));
      notify("Cleared recorded transform & filter steps");
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handlePickExternalFile = async () => {
    try {
      const info = await api.pickDataFileForRecipe();
      if (info) {
        setExternalFile(info);
        setTargetMode("external");
        setRunReport(null);
      }
    } catch (e) {
      notify(String(e), true);
    }
  };

  const unmappedCount = compat
    ? compat.missing_columns.filter((m) => !columnMap[m]).length
    : 0;

  const handleRunRecipe = async () => {
    if (activeRecipe.steps.length === 0) {
      notify("No active recipe steps to run.", true);
      return;
    }
    if (targetMode === "external" && !extPath) {
      notify("Choose a target Excel/CSV/SAV file first.", true);
      return;
    }
    setRunning(true);
    try {
      const dto = await api.applyRecipe(
        activeRecipe,
        columnMap,
        extPath,
        stopOnTransformErr
      );
      setRunReport(dto.report);
      if (dto.report.aborted) {
        notify(
          `Recipe aborted after transform error (${dto.report.succeeded_steps}/${dto.report.total_steps} steps ok). Original data unchanged.`,
          true
        );
      } else {
        await onApplied(dto, replaceOutputs);
      }
    } catch (e) {
      notify(String(e), true);
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal recipe-modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <ListChecks size={16} /> Analysis Recipes — Reproducible Workflow
          </span>
          <button className="tb-btn ghost" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="recipe-tabs">
          <button
            className={`recipe-tab ${tab === "build" ? "active" : ""}`}
            onClick={() => setTab("build")}
          >
            1. Build &amp; Save Recipe ({activeRecipe.steps.length})
          </button>
          <button
            className={`recipe-tab ${tab === "apply" ? "active" : ""}`}
            onClick={() => setTab("apply")}
          >
            2. Apply Recipe to Data
          </button>
        </div>

        <div className="modal-body">
          {tab === "build" ? (
            <>
              <div className="field-row">
                <div className="field">
                  <label>Recipe Name</label>
                  <input
                    value={recipe.name}
                    onChange={(e) => setRecipe({ ...recipe, name: e.target.value })}
                    placeholder="e.g. Monthly QC & Regression Pipeline"
                  />
                </div>
                <div className="field">
                  <label>Description (optional)</label>
                  <input
                    value={recipe.description}
                    onChange={(e) => setRecipe({ ...recipe, description: e.target.value })}
                    placeholder="Notes about cleaning or target dataset..."
                  />
                </div>
              </div>

              <div className="recipe-step-toolbar">
                <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  Steps recorded chronologically from session transforms, filters, splits, and outputs:
                </span>
                <div className="tb-group">
                  <button className="tb-btn" onClick={handleLoadRecipe}>
                    <FolderOpen size={13} /> Load .sigmarecipe / .sigma...
                  </button>
                  <button
                    className="tb-btn ghost"
                    onClick={handleClearSessionSteps}
                    title="Clear recorded transform & filter steps from current session"
                  >
                    <Trash2 size={13} /> Clear Recorded Transforms
                  </button>
                </div>
              </div>

              {recipe.steps.length === 0 ? (
                <div className="modal-hint" style={{ margin: 0 }}>
                  No steps captured yet. Run data cleaning transforms or statistical analyses, or click{" "}
                  <strong>Load .sigmarecipe / .sigma</strong> above to import a saved workflow.
                </div>
              ) : (
                <div className="recipe-step-list">
                  {recipe.steps.map((step, idx) => {
                    const metaInfo = stepKindLabel(step);
                    const isEnabled = enabled[idx] !== false;
                    const themeBadges =
                      step.step_type === "Analysis" && step.chart_styles
                        ? step.chart_styles
                            .map((s) => s?.theme)
                            .filter((t): t is PlotThemeId => Boolean(t && t !== "default"))
                        : [];
                    return (
                      <div
                        key={idx}
                        className={`recipe-step-row ${isEnabled ? "" : "disabled"}`}
                      >
                        <input
                          type="checkbox"
                          checked={isEnabled}
                          onChange={(e) =>
                            setEnabled(enabled.map((v, i) => (i === idx ? e.target.checked : v)))
                          }
                        />
                        <span className="recipe-step-num">{idx + 1}</span>
                        <span className={`recipe-badge ${metaInfo.cls}`}>{metaInfo.tag}</span>
                        <span className="recipe-step-title">{metaInfo.title}</span>
                        {themeBadges.length > 0 && (
                          <span className="chart-theme-badge">
                            Plot: {PLOT_THEMES[themeBadges[0]]?.label ?? themeBadges[0]}
                          </span>
                        )}
                        <div className="recipe-step-actions">
                          <button
                            className="tb-btn ghost"
                            disabled={idx === 0}
                            onClick={() => moveStep(idx, -1)}
                            title="Move up"
                          >
                            <ArrowUp size={12} />
                          </button>
                          <button
                            className="tb-btn ghost"
                            disabled={idx === recipe.steps.length - 1}
                            onClick={() => moveStep(idx, 1)}
                            title="Move down"
                          >
                            <ArrowDown size={12} />
                          </button>
                          <button
                            className="tb-btn ghost"
                            onClick={() => removeStep(idx)}
                            title="Remove step"
                          >
                            <X size={12} />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          ) : (
            <>
              <div className="recipe-target-box">
                <div className="check-row" style={{ paddingTop: 0 }}>
                  <label>
                    <input
                      type="radio"
                      name="recipeTarget"
                      checked={targetMode === "current"}
                      onChange={() => {
                        setTargetMode("current");
                        setRunReport(null);
                      }}
                    />
                    Apply to <strong>Current Open Dataset</strong>
                  </label>
                  <label>
                    <input
                      type="radio"
                      name="recipeTarget"
                      checked={targetMode === "external"}
                      onChange={() => {
                        setTargetMode("external");
                        setRunReport(null);
                      }}
                    />
                    Load &amp; Apply to <strong>New File (.csv / .xlsx / .sav)</strong>
                  </label>
                </div>

                {targetMode === "external" && (
                  <div className="recipe-ext-row">
                    <button className="tb-btn" onClick={handlePickExternalFile}>
                      <FileSpreadsheet size={13} />{" "}
                      {externalFile ? "Change Data File..." : "Choose Excel / CSV / SAV File..."}
                    </button>
                    {externalFile ? (
                      <span style={{ fontSize: 12 }}>
                        <strong>{externalFile.file_name}</strong> ({externalFile.n_rows} rows ×{" "}
                        {externalFile.variables.length} cols)
                      </span>
                    ) : (
                      <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                        No external dataset selected yet
                      </span>
                    )}
                  </div>
                )}
              </div>

              {compatErr && (
                <div className="guard-banner warning">
                  <AlertTriangle size={15} />
                  <span>{compatErr}</span>
                </div>
              )}

              {compat && (
                <div className="recipe-compat-box">
                  <div className="recipe-compat-head">
                    <span>
                      <strong>Column Compatibility:</strong>{" "}
                      {compat.matched_columns.length}/{compat.required_columns.length} required
                      column(s) matched ({compat.transform_count} transform, {compat.view_step_count}{" "}
                      view, {compat.analysis_count} analysis)
                    </span>
                    {compat.missing_columns.length === 0 ? (
                      <span className="recipe-status-ok">
                        <CheckCircle2 size={13} /> Ready to run
                      </span>
                    ) : (
                      <span className="recipe-status-warn">
                        <AlertTriangle size={13} />{" "}
                        {unmappedCount > 0
                          ? `${unmappedCount} column(s) need mapping`
                          : "All missing columns mapped"}
                      </span>
                    )}
                  </div>

                  {compat.missing_columns.length > 0 && (
                    <div className="recipe-map-grid">
                      {compat.missing_columns.map((missing) => (
                        <div key={missing} className="recipe-map-row">
                          <span className="recipe-map-src">
                            <code>{missing}</code> →
                          </span>
                          <select
                            value={columnMap[missing] ?? ""}
                            onChange={(e) => {
                              const val = e.target.value;
                              setColumnMap((prev) => {
                                const next = { ...prev };
                                if (val) next[missing] = val;
                                else delete next[missing];
                                return next;
                              });
                            }}
                          >
                            <option value="">-- Keep original / Select target column --</option>
                            {compat.available_columns.map((avail) => (
                              <option key={avail} value={avail}>
                                {avail}
                              </option>
                            ))}
                          </select>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              <div className="check-row">
                <label>
                  <input
                    type="checkbox"
                    checked={stopOnTransformErr}
                    onChange={(e) => setStopOnTransformErr(e.target.checked)}
                  />
                  Stop &amp; roll back dataset if any transform/filter fails
                </label>
                <label>
                  <input
                    type="checkbox"
                    checked={replaceOutputs}
                    onChange={(e) => setReplaceOutputs(e.target.checked)}
                  />
                  Replace existing Output Viewer cards
                </label>
              </div>

              {runReport && (
                <div className="recipe-report-box">
                  <div className="recipe-compat-head">
                    <strong>
                      Execution Report ({runReport.succeeded_steps}/{runReport.total_steps} succeeded
                      {runReport.aborted ? " · Aborted & rolled back" : ""})
                    </strong>
                  </div>
                  <div className="recipe-report-list">
                    {runReport.step_reports.map((rep) => (
                      <div key={rep.step_index} className="recipe-report-row">
                        {rep.ok ? (
                          <CheckCircle2 size={14} color="#16a34a" />
                        ) : (
                          <XCircle size={14} color="var(--danger)" />
                        )}
                        <span className="recipe-step-num">{rep.step_index + 1}</span>
                        <strong>{rep.label}:</strong>
                        <span>{rep.message}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </>
          )}
        </div>

        <div className="modal-foot">
          {tab === "build" ? (
            <>
              <button className="tb-btn" onClick={onClose}>
                Close
              </button>
              <button
                className="tb-btn"
                onClick={handleSaveRecipe}
                disabled={activeRecipe.steps.length === 0}
              >
                <Save size={13} /> Save Recipe (.sigmarecipe)...
              </button>
              <button
                className="tb-btn primary"
                onClick={() => setTab("apply")}
                disabled={activeRecipe.steps.length === 0}
              >
                Continue to Apply →
              </button>
            </>
          ) : (
            <>
              <button className="tb-btn" onClick={() => setTab("build")}>
                ← Back to Steps
              </button>
              <button className="tb-btn" onClick={onClose}>
                Close
              </button>
              <button
                className="tb-btn primary"
                onClick={handleRunRecipe}
                disabled={
                  running ||
                  activeRecipe.steps.length === 0 ||
                  (targetMode === "external" && !extPath)
                }
              >
                <Play size={13} /> {running ? "Running Recipe..." : "Run Recipe"}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

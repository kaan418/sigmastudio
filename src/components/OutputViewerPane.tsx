import { Compass, Copy, Download, FileText, PanelLeftClose, PanelLeftOpen, Palette, Printer, RotateCw, Trash2, X } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import type { AnalysisResult, ChartSpec, DialogKind, OutputItem } from "../types";
import { ANALYSIS_CATALOG } from "./dialogs/catalog";
import { EChartBox, PLOT_THEMES } from "./EChartBox";
import { ErrorBoundary } from "./ErrorBoundary";
import { SigmaLogo } from "./SigmaLogo";
import { AssumptionBadges, AssumptionGuardBanner } from "./StudyTools";

interface OutputViewerPaneProps {
  compact?: boolean;
  outputs: OutputItem[];
  dark: boolean;
  showHints: boolean;
  defaultAlpha: number;
  isWebDemo: boolean;
  onClearOutputs: () => void;
  onRerunAll: () => void;
  onRerunOne: (item: OutputItem) => void;
  onRemoveOutput: (id: string) => void;
  onExportReport: (items: AnalysisResult[], ext: "docx" | "html") => void;
  onExportMarkdown: (item: OutputItem) => void;
  onCopyText: (text: string, label: string) => void;
  onCopyTableTsv: (headers: string[], rows: (string | number | null)[][]) => void;
  onOpenWizard: () => void;
  onOpenDialog: (kind: DialogKind) => void;
  onOpenPlotStudio: (outputId: string, chartIdx: number) => void;
  onSaveChartPng: (ch: ChartSpec) => void;
  onSaveChartSvg: (ch: ChartSpec) => void;
  onRunGuardRequest: (req: Record<string, unknown>, label: string) => void;
}

export function OutputViewerPane({
  compact = false,
  outputs,
  dark,
  showHints,
  defaultAlpha,
  isWebDemo,
  onClearOutputs,
  onRerunAll,
  onRerunOne,
  onRemoveOutput,
  onExportReport,
  onExportMarkdown,
  onCopyText,
  onCopyTableTsv,
  onOpenWizard,
  onOpenDialog,
  onOpenPlotStudio,
  onSaveChartPng,
  onSaveChartSvg,
  onRunGuardRequest,
}: OutputViewerPaneProps) {
  // Split view starts collapsed to leave room for results; each view remembers its own choice.
  const treeKey = compact ? "sigma.outputTree.collapsed.split" : "sigma.outputTree.collapsed";
  const [treeCollapsed, setTreeCollapsed] = useState(() => {
    try {
      const saved = localStorage.getItem(treeKey);
      return saved === null ? compact : saved === "1";
    } catch {
      return compact;
    }
  });
  const toggleTree = () => {
    const next = !treeCollapsed;
    setTreeCollapsed(next);
    try {
      localStorage.setItem(treeKey, next ? "1" : "0");
    } catch {
      /* storage unavailable: keep the choice for this session only */
    }
  };

  // A new result goes on top: show it, also when an older one was being read.
  const mainRef = useRef<HTMLDivElement>(null);
  const shownCount = useRef(outputs.length);
  useLayoutEffect(() => {
    if (outputs.length > shownCount.current) mainRef.current?.scrollTo(0, 0);
    shownCount.current = outputs.length;
  }, [outputs.length]);

  return (
    <div className="output-layout">
      {treeCollapsed ? (
        <aside className="output-sidebar collapsed" aria-label="Output Tree">
          <button className="tb-btn ghost" onClick={toggleTree} title="Show Output Tree" aria-label="Show Output Tree" aria-expanded={false}>
            <PanelLeftOpen size={14} />
          </button>
        </aside>
      ) : (
        <aside className={`output-sidebar ${compact ? "compact" : ""}`} aria-label="Output Tree">
          <div className="output-side-head">
            <span>Output Tree</span>
            <div style={{ display: "flex", gap: 2 }}>
              <button className="tb-btn ghost" onClick={onClearOutputs} title="Clear all outputs" aria-label="Clear all outputs">
                <Trash2 size={13} />
              </button>
              <button className="tb-btn ghost" onClick={toggleTree} title="Hide Output Tree" aria-label="Hide Output Tree" aria-expanded={true}>
                <PanelLeftClose size={14} />
              </button>
            </div>
          </div>
          {outputs.length > 0 && (
            <div style={{ padding: "8px 8px 6px", display: "flex", flexDirection: "column", gap: 6, borderBottom: "1px solid var(--border)" }}>
              {outputs.some((o) => o.request) && (
                <button className="tb-btn primary" style={{ width: "100%", justifyContent: "center" }} onClick={onRerunAll} title="Re-run every analysis on latest data">
                  <RotateCw size={12} /> Re-run All ({outputs.filter((o) => o.request).length})
                </button>
              )}
              <div style={{ display: "flex", gap: 6 }}>
                <button className="tb-btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => onExportReport(outputs.map((o) => o.result), "docx")}>
                  <FileText size={12} /> .docx
                </button>
                <button className="tb-btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => onExportReport(outputs.map((o) => o.result), "html")}>
                  <Download size={12} /> .html
                </button>
              </div>
            </div>
          )}
          <div className="output-list">
            {outputs.map((o) => (
              <button
                key={o.id}
                className="out-nav"
                onClick={() => document.getElementById(o.id)?.scrollIntoView({ behavior: "smooth" })}
              >
                <div style={{ fontWeight: 600, fontSize: 12 }}>{o.result.title}</div>
                <div style={{ fontSize: 11, color: "var(--text-muted)", fontFamily: "var(--mono)" }}>{o.time}</div>
              </button>
            ))}
          </div>
        </aside>
      )}
      <div className="output-main" ref={mainRef} role="region" aria-label="Analysis Results">
        {outputs.length === 0 && (
          <div className="welcome-card">
            <div style={{ display: "flex", justifyContent: "center" }}><SigmaLogo size={42} /></div>
            <h3>Ready to Analyze</h3>
            <p>
              Run any statistical test from <strong>Analyze</strong>, press <strong>Ctrl+K</strong> to search {ANALYSIS_CATALOG.length} commands,
              or drop a {isWebDemo ? <strong>.sav / .csv / .sigma / .sigmarecipe</strong> : <strong>.sav / .xlsx / .csv</strong>} file anywhere onto this window.
            </p>
            <div className="welcome-chips">
              <button className="tb-btn primary" onClick={onOpenWizard}><Compass size={13} /> Which Test Should I Use?</button>
              <button className="tb-btn" onClick={() => onOpenDialog("descriptives")}>Descriptives</button>
              <button className="tb-btn" onClick={() => onOpenDialog("normality")}>Normality</button>
              <button className="tb-btn" onClick={() => onOpenDialog("one_way_anova")}>One-Way ANOVA</button>
              <button className="tb-btn" onClick={() => onOpenDialog("regression")}>Regression</button>
            </div>
          </div>
        )}
        {outputs.map((item) => (
          <ErrorBoundary
            key={item.id}
            resetKey={item.result}
            fallback={
              <article id={item.id} className="out-card">
                <div className="out-head">
                  <strong style={{ fontSize: 13 }}>{item.result.title}</strong>
                  <button className="tb-btn ghost" onClick={() => onRemoveOutput(item.id)} title="Close card" aria-label="Close card">
                    <X size={13} />
                  </button>
                </div>
                <div className="out-body">
                  <div className="decision-box error">This saved result is damaged and cannot be shown. Run the analysis again.</div>
                </div>
              </article>
            }
          >
          <article id={item.id} className="out-card">
            <div className="out-head">
              <strong style={{ fontSize: 13 }}>{item.result.title}</strong>
              <div className="tb-group">
                {item.request && (
                  <button className="tb-btn" onClick={() => onRerunOne(item)} title="Re-run on current data">
                    <RotateCw size={12} /> Re-run
                  </button>
                )}
                <button className="tb-btn" onClick={() => onExportReport([item.result], "docx")} title="Export Word .docx">
                  <FileText size={12} /> .docx
                </button>
                <button className="tb-btn" onClick={() => onExportReport([item.result], "html")} title="Export HTML">
                  HTML
                </button>
                <button className="tb-btn" onClick={() => onExportMarkdown(item)} title="Export Markdown">
                  .md
                </button>
                <button className="tb-btn ghost" onClick={() => window.print()} title="Print / PDF" aria-label="Print">
                  <Printer size={13} />
                </button>
                <button className="tb-btn ghost" onClick={() => onRemoveOutput(item.id)} title="Close card" aria-label="Close card">
                  <X size={13} />
                </button>
              </div>
            </div>
            <div className="out-body">
              <div
                className={`decision-box ${
                  item.result.decision_tone
                    ? item.result.decision_tone
                    : item.result.reject_h0
                      ? "reject"
                      : ""
                }`}
              >
                <strong>Interpretation:</strong> {item.result.decision}
              </div>

              {item.result.sample_note && (
                <div
                  className={`sample-note ${
                    (item.result.sample_note.includes("excluded") ||
                      item.result.sample_note.includes("contain missing values")) &&
                    /\([1-9]\d*\s/.test(item.result.sample_note)
                      ? "has-missing"
                      : ""
                  }`}
                >
                  {item.result.sample_note}
                </div>
              )}

              <AssumptionGuardBanner
                guards={item.result.guards}
                onRunRequest={onRunGuardRequest}
              />

              {showHints && !(item.result.guards && item.result.guards.length > 0) && (
                <AssumptionBadges
                  res={item.result}
                  alpha={typeof item.request?.alpha === "number" ? item.request.alpha : defaultAlpha}
                  onOpenDialog={onOpenDialog}
                />
              )}

              {item.result.apa && (
                <div className="apa-box">
                  <span><strong>APA 7:</strong> {item.result.apa}</span>
                  <button className="tb-btn ghost" onClick={() => onCopyText(item.result.apa!, "APA 7 summary")} title="Copy APA 7">
                    <Copy size={12} /> Copy
                  </button>
                </div>
              )}

              {item.result.tables.map((t, ti) => (
                <div key={ti}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                    <strong style={{ fontSize: 12.5 }}>{t.caption}</strong>
                    <button className="tb-btn ghost" onClick={() => onCopyTableTsv(t.headers, t.rows)}>
                      <Copy size={12} /> Copy Table
                    </button>
                  </div>
                  <div className="table-scroll" tabIndex={0} aria-label={t.caption}>
                  <table className="spss-table">
                    <thead>
                      <tr>{t.headers.map((h, hi) => <th key={hi}>{h}</th>)}</tr>
                    </thead>
                    <tbody>
                      {t.rows.map((row, ri) => (
                        <tr key={ri}>{row.map((val, ci) => <td key={ci}>{val ?? ""}</td>)}</tr>
                      ))}
                    </tbody>
                  </table>
                  </div>
                </div>
              ))}

              {item.result.charts.map((ch, ci) => {
                const activeTheme = ch.style?.theme && ch.style.theme !== "default" ? PLOT_THEMES[ch.style.theme]?.label : null;
                return (
                  <div key={ci} className="chart-card">
                    <div className="chart-card-bar">
                      <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                        <strong>{ch.style?.title?.trim() || ch.title}</strong>
                        {activeTheme && <span className="chart-theme-badge">{activeTheme}</span>}
                      </span>
                      <div className="chart-card-actions">
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() => onOpenPlotStudio(item.id, ci)}
                          title="Customize title, axes, journal themes, font, and export"
                        >
                          <Palette size={12} /> Plot Studio
                        </button>
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() => onSaveChartPng(ch)}
                          title="Export 300 DPI PNG"
                        >
                          <Download size={12} /> PNG
                        </button>
                        <button
                          type="button"
                          className="tb-btn ghost"
                          onClick={() => onSaveChartSvg(ch)}
                          title="Export Vector SVG"
                        >
                          <Download size={12} /> SVG
                        </button>
                      </div>
                    </div>
                    <EChartBox spec={ch} dark={dark} />
                  </div>
                );
              })}

              {(item.result.r_code || item.result.spss_syntax) && (
                <details>
                  <summary style={{ cursor: "pointer", fontWeight: 600, fontSize: 12, color: "var(--text-muted)" }}>
                    Equivalent R Code &amp; Command Syntax
                  </summary>
                  <div className="field-row" style={{ marginTop: 8 }}>
                    <div className="code-block-wrap">
                      <div className="code-block-head">
                        <span>R Code</span>
                        {item.result.r_code && (
                          <button className="tb-btn ghost" onClick={() => onCopyText(item.result.r_code, "R code")}>
                            <Copy size={11} /> Copy
                          </button>
                        )}
                      </div>
                      <pre className="code-pre">{item.result.r_code || "# —"}</pre>
                    </div>
                    <div className="code-block-wrap">
                      <div className="code-block-head">
                        <span>Command Syntax</span>
                        {item.result.spss_syntax && (
                          <button className="tb-btn ghost" onClick={() => onCopyText(item.result.spss_syntax, "Command syntax")}>
                            <Copy size={11} /> Copy
                          </button>
                        )}
                      </div>
                      <pre className="code-pre">{item.result.spss_syntax || "* —"}</pre>
                    </div>
                  </div>
                </details>
              )}
            </div>
          </article>
          </ErrorBoundary>
        ))}
      </div>
    </div>
  );
}

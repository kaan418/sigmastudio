import { useEffect, useState } from "react";
import { Download, Palette, RotateCcw, X } from "lucide-react";
import { api } from "../api";
import type { ChartSpec, PlotStyle, PlotThemeId } from "../types";
import { EChartBox, exportDimensions, PLOT_THEMES } from "./EChartBox";

interface PlotStudioProps {
  spec: ChartSpec | null;
  dark: boolean;
  onClose: () => void;
  onApply: (style: PlotStyle) => void;
  notify: (msg: string, err?: boolean) => void;
}

const DEFAULT_STYLE: PlotStyle = {
  title: "",
  subtitle: "",
  xLabel: "",
  yLabel: "",
  theme: "default",
  fontSize: 13,
  fontFamily: "sans",
  showGrid: true,
  showLegend: true,
  aspect: "wide",
};

export function PlotStudioModal({ spec, dark, onClose, onApply, notify }: PlotStudioProps) {
  const [draft, setDraft] = useState<PlotStyle>(DEFAULT_STYLE);
  const [busyExport, setBusyExport] = useState<"png" | "svg" | null>(null);

  useEffect(() => {
    if (!spec) return;
    const s = spec.style ?? {};
    const themeId: PlotThemeId = s.theme ?? "default";
    setDraft({
      title: s.title ?? spec.title ?? "",
      subtitle: s.subtitle ?? "",
      xLabel: s.xLabel ?? "",
      yLabel: s.yLabel ?? "",
      theme: themeId,
      fontSize: s.fontSize ?? 13,
      fontFamily: s.fontFamily ?? PLOT_THEMES[themeId].defaultFont,
      showGrid: s.showGrid ?? true,
      showLegend: s.showLegend ?? true,
      aspect: s.aspect ?? "wide",
    });
  }, [spec]);

  if (!spec) return null;

  const previewSpec: ChartSpec = {
    ...spec,
    style: draft,
  };
  const themeId = draft.theme ?? "default";
  const isDarkPreview = themeId === "minimal_dark" || (themeId === "default" && dark);
  const dims = exportDimensions(draft.aspect);

  const handleExport = async (fmt: "png" | "svg") => {
    setBusyExport(fmt);
    try {
      const msg =
        fmt === "png"
          ? await api.saveChartPngDialog(previewSpec)
          : await api.saveChartSvgDialog(previewSpec);
      if (msg) notify(msg);
    } catch (e) {
      notify(String(e), true);
    } finally {
      setBusyExport(null);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal plot-studio-modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Palette size={16} /> Plot Studio — Publication Chart Editor
          </span>
          <button className="tb-btn ghost" onClick={onClose}><X size={15} /></button>
        </div>

        <div className="modal-body">
          <div className="plot-studio-grid">
            {/* Left Style Controls */}
            <div className="plot-studio-controls">
              <div className="field">
                <label>Chart Title</label>
                <input
                  value={draft.title ?? ""}
                  onChange={(e) => setDraft((p) => ({ ...p, title: e.target.value }))}
                  placeholder={spec.title}
                />
              </div>

              <div className="field">
                <label>Subtitle / Note (Optional)</label>
                <input
                  value={draft.subtitle ?? ""}
                  onChange={(e) => setDraft((p) => ({ ...p, subtitle: e.target.value }))}
                  placeholder="e.g. Mean ± 95% CI (N = 80)"
                />
              </div>

              <div className="field-row">
                <div className="field">
                  <label>X-Axis Label (Override)</label>
                  <input
                    value={draft.xLabel ?? ""}
                    onChange={(e) => setDraft((p) => ({ ...p, xLabel: e.target.value }))}
                    placeholder="Auto"
                  />
                </div>
                <div className="field">
                  <label>Y-Axis Label (Override)</label>
                  <input
                    value={draft.yLabel ?? ""}
                    onChange={(e) => setDraft((p) => ({ ...p, yLabel: e.target.value }))}
                    placeholder="Auto"
                  />
                </div>
              </div>

              <div className="field">
                <label>Publication Theme</label>
                <div className="plot-theme-grid">
                  {(Object.keys(PLOT_THEMES) as PlotThemeId[]).map((tid) => {
                    const meta = PLOT_THEMES[tid];
                    const active = themeId === tid;
                    return (
                      <button
                        key={tid}
                        type="button"
                        className={`plot-theme-pill ${active ? "active" : ""}`}
                        onClick={() =>
                          setDraft((p) => ({
                            ...p,
                            theme: tid,
                            fontFamily: meta.defaultFont,
                          }))
                        }
                      >
                        <span>{meta.label}</span>
                        <span className="plot-swatch-row">
                          {meta.palette.slice(0, 4).map((hex, i) => (
                            <span key={i} className="plot-swatch-dot" style={{ background: hex }} />
                          ))}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="field-row">
                <div className="field">
                  <label>Font Family</label>
                  <select
                    value={draft.fontFamily ?? "sans"}
                    onChange={(e) => setDraft((p) => ({ ...p, fontFamily: e.target.value as "sans" | "serif" | "mono" }))}
                  >
                    <option value="sans">Sans-Serif (Modern)</option>
                    <option value="serif">Serif (APA / Print)</option>
                    <option value="mono">Monospace (Technical)</option>
                  </select>
                </div>
                <div className="field">
                  <label>Export Aspect Ratio</label>
                  <select
                    value={draft.aspect ?? "wide"}
                    onChange={(e) => setDraft((p) => ({ ...p, aspect: e.target.value as "wide" | "standard" | "square" }))}
                  >
                    <option value="wide">Wide 16:9 (960×540)</option>
                    <option value="standard">Standard 4:3 (840×630)</option>
                    <option value="square">Square 1:1 (720×720)</option>
                  </select>
                </div>
              </div>

              <div className="field">
                <label style={{ display: "flex", justifyContent: "space-between" }}>
                  <span>Base Font Size</span>
                  <strong>{draft.fontSize ?? 13} px</strong>
                </label>
                <input
                  type="range"
                  min={11}
                  max={18}
                  value={draft.fontSize ?? 13}
                  onChange={(e) => setDraft((p) => ({ ...p, fontSize: Number(e.target.value) }))}
                />
              </div>

              <div className="check-row" style={{ justifyContent: "space-between", alignItems: "center" }}>
                <div style={{ display: "flex", gap: 14 }}>
                  <label>
                    <input
                      type="checkbox"
                      checked={draft.showGrid ?? true}
                      onChange={(e) => setDraft((p) => ({ ...p, showGrid: e.target.checked }))}
                    />
                    Gridlines
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={draft.showLegend ?? true}
                      onChange={(e) => setDraft((p) => ({ ...p, showLegend: e.target.checked }))}
                    />
                    Legend
                  </label>
                </div>
                <button
                  type="button"
                  className="tb-btn"
                  onClick={() =>
                    setDraft({
                      ...DEFAULT_STYLE,
                      title: spec.title,
                    })
                  }
                >
                  <RotateCcw size={12} /> Reset
                </button>
              </div>
            </div>

            {/* Right Live Print Preview */}
            <div className="plot-preview-pane">
              <div className={`plot-preview-canvas ${isDarkPreview ? "dark-canvas" : "light-canvas"}`}>
                <EChartBox spec={previewSpec} dark={isDarkPreview} height={380} />
              </div>
              <div className="plot-preview-meta">
                Export resolution: <strong>{dims.width * 3} × {dims.height * 3} px</strong> @ 300 DPI PNG · Crisp Vector SVG
              </div>
            </div>
          </div>
        </div>

        <div className="modal-foot" style={{ justifyContent: "space-between" }}>
          <div style={{ display: "flex", gap: 8 }}>
            <button
              type="button"
              className="tb-btn"
              disabled={busyExport !== null}
              onClick={() => handleExport("svg")}
            >
              <Download size={13} /> {busyExport === "svg" ? "Exporting..." : "Export SVG"}
            </button>
            <button
              type="button"
              className="tb-btn"
              disabled={busyExport !== null}
              onClick={() => handleExport("png")}
            >
              <Download size={13} /> {busyExport === "png" ? "Rendering..." : "Export 300 DPI PNG"}
            </button>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button type="button" className="tb-btn" onClick={onClose}>Cancel</button>
            <button
              type="button"
              className="tb-btn primary"
              onClick={() => {
                onApply(draft);
                onClose();
              }}
            >
              Apply to Output
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

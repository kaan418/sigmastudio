import { useEffect, useRef } from "react";
import * as echarts from "echarts";
import type { ChartSpec, PlotStyle, PlotThemeId } from "../types";

interface Props {
  spec: ChartSpec;
  dark: boolean;
  height?: number;
}

export interface PlotThemeMeta {
  id: PlotThemeId;
  label: string;
  palette: string[];
  defaultFont: "sans" | "serif" | "mono";
  darkCanvas: boolean;
}

export const PLOT_THEMES: Record<PlotThemeId, PlotThemeMeta> = {
  default: {
    id: "default",
    label: "Default",
    palette: ["#2563eb", "#f59e0b", "#10b981", "#ef4444", "#8b5cf6", "#06b6d4", "#ec4899"],
    defaultFont: "sans",
    darkCanvas: false,
  },
  apa_grayscale: {
    id: "apa_grayscale",
    label: "APA Grayscale",
    palette: ["#1f2937", "#4b5563", "#6b7280", "#9ca3af", "#374151", "#111827", "#d1d5db"],
    defaultFont: "serif",
    darkCanvas: false,
  },
  nature: {
    id: "nature",
    label: "Nature / NPG",
    palette: ["#0f766e", "#2563eb", "#d97706", "#dc2626", "#7c3aed", "#0284c7", "#059669"],
    defaultFont: "sans",
    darkCanvas: false,
  },
  colorblind: {
    id: "colorblind",
    label: "Colorblind-Safe",
    palette: ["#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442"],
    defaultFont: "sans",
    darkCanvas: false,
  },
  minimal_dark: {
    id: "minimal_dark",
    label: "Minimal Dark",
    palette: ["#38bdf8", "#fbbf24", "#34d399", "#f87171", "#a78bfa", "#22d3ee", "#f472b6"],
    defaultFont: "sans",
    darkCanvas: true,
  },
};

export function exportDimensions(aspect?: PlotStyle["aspect"]): { width: number; height: number } {
  if (aspect === "wide") return { width: 960, height: 540 };
  if (aspect === "standard") return { width: 840, height: 630 };
  if (aspect === "square") return { width: 720, height: 720 };
  return { width: 840, height: 460 };
}

const FONT_FAMILIES: Record<"sans" | "serif" | "mono", string> = {
  sans: "Inter, 'Segoe UI', system-ui, -apple-system, sans-serif",
  serif: "'Times New Roman', Georgia, Cambria, serif",
  mono: "Consolas, 'Fira Code', ui-monospace, monospace",
};

const PALETTE = PLOT_THEMES.default.palette;

function arrayMinMax(arr: number[]): [number, number] {
  let mn = Number.POSITIVE_INFINITY;
  let mx = Number.NEGATIVE_INFINITY;
  for (let i = 0; i < arr.length; i++) {
    const v = arr[i];
    if (typeof v === "number" && Number.isFinite(v)) {
      if (v < mn) mn = v;
      if (v > mx) mx = v;
    }
  }
  return [mn, mx];
}

/** Axis limits on round numbers that hold both ends. */
function niceBounds(lo: number, hi: number): [number, number] {
  const rough = (hi - lo) / 5 || 1;
  const base = 10 ** Math.floor(Math.log10(rough));
  const step = base * ([1, 2, 5].find((m) => m * base >= rough) ?? 10);
  const round = (v: number) => Number(v.toPrecision(12));
  return [round(Math.floor(lo / step) * step), round(Math.ceil(hi / step) * step)];
}

/** Two decimals, or more for small numbers that would otherwise read as 0.00. */
const shortNumber = (v: number) => (v === 0 || Math.abs(v) >= 1 ? v.toFixed(2) : String(Number(v.toPrecision(3))));

/** Axis name beside the axis, clear of the title and of long numbers. */
function sideName(values: number[], fg: string) {
  const [lo, hi] = arrayMinMax(values);
  const chars = Number.isFinite(hi) ? Math.max(...[lo, hi].map((v) => String(Number(v.toPrecision(3))).length)) : 4;
  const gap = Math.min(84, 22 + 7 * chars);
  return {
    left: gap + 22,
    axis: { nameLocation: "middle" as const, nameGap: gap, nameTextStyle: { color: fg }, axisLine: { onZero: false } },
  };
}

function escapeHtml(raw: string): string {
  return String(raw)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function buildOption(spec: ChartSpec, dark: boolean): echarts.EChartsOption {
  const style = spec.style;
  const themeId: PlotThemeId = style?.theme ?? "default";
  const theme = PLOT_THEMES[themeId] ?? PLOT_THEMES.default;
  const effDark = themeId === "minimal_dark" ? true : themeId === "default" ? dark : false;
  const raw = buildRawOption(spec, effDark, theme.palette);
  if (!style) return raw;
  return applyPlotStyle(raw, spec, effDark, theme);
}

function buildRawOption(spec: ChartSpec, dark: boolean, themePalette: string[] = PALETTE): echarts.EChartsOption {
  const fg = dark ? "#e2e8f0" : "#1e293b";
  const gridLine = dark ? "#334155" : "#e2e8f0";
  const base: echarts.EChartsOption = {
    backgroundColor: "transparent",
    color: themePalette,
    title: { text: spec.title, left: "center", textStyle: { color: fg, fontSize: 13 } },
    tooltip: { trigger: "item" },
    toolbox: {
      feature: {
        saveAsImage: { title: "Save PNG", pixelRatio: 2 },
      },
      right: 8,
      top: 4,
    },
    grid: { left: 58, right: 26, top: 48, bottom: 44 },
  };

  const p = spec.payload;

  if (spec.chart_type === "bar") {
    return {
      ...base,
      tooltip: { trigger: "axis" },
      xAxis: { type: "category", data: p.labels as string[], axisLabel: { color: fg } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [{ type: "bar", data: p.values as number[], itemStyle: { color: "#3b82f6", borderRadius: [4, 4, 0, 0] } }],
    };
  }

  if (spec.chart_type === "grouped_bar") {
    const labels = (p.labels as string[]) || [];
    const seriesInput = (p.series as { name: string; data: number[] }[]) || [];
    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 56, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: seriesInput.map((s, idx) => ({
        name: s.name,
        type: "bar",
        data: s.data,
        itemStyle: { color: PALETTE[idx % PALETTE.length], borderRadius: [4, 4, 0, 0] },
      })),
    };
  }

  if (spec.chart_type === "pie") {
    const labels = (p.labels as string[]) || [];
    const vals = (p.values as number[]) || [];
    return {
      ...base,
      series: [
        {
          type: "pie",
          radius: ["36%", "68%"],
          label: { color: fg, formatter: "{b}: {d}%" },
          data: labels.map((name, i) => ({ name, value: vals[i] })),
        },
      ],
    };
  }

  if (spec.chart_type === "histogram") {
    const values = (p.values as number[]) || [];
    if (values.length === 0) return base;
    const [min, max] = arrayMinMax(values);
    if (!Number.isFinite(min) || !Number.isFinite(max)) return base;
    const bins = Math.min(18, Math.max(6, Math.ceil(Math.sqrt(values.length))));
    const step = (max - min) / bins || 1;
    const counts = new Array<number>(bins).fill(0);
    values.forEach((v) => {
      const idx = Math.min(bins - 1, Math.max(0, Math.floor((v - min) / step)));
      counts[idx]++;
    });
    const refLine = typeof p.ref_line === "number" && Number.isFinite(p.ref_line) ? p.ref_line : undefined;
    const meanVal = typeof p.mean === "number" && Number.isFinite(p.mean) ? p.mean : undefined;
    const barData = counts.map((c, i) => [Number((min + (i + 0.5) * step).toPrecision(12)), c]);
    const decimals = Math.min(12, Math.max(2, 1 - Math.floor(Math.log10(step))));
    // A tested value outside the data must still be on the chart
    const outside = refLine !== undefined && (refLine < min || refLine > max);
    const [axisMin, axisMax] = outside ? niceBounds(Math.min(min, refLine), Math.max(max, refLine)) : [undefined, undefined];
    const markData: Record<string, unknown>[] = [];
    if (refLine !== undefined) {
      markData.push({
        xAxis: refLine,
        name: `μ₀ = ${refLine}`,
        lineStyle: { color: "#dc2626", type: "dashed", width: 2 },
        label: { formatter: `μ₀ = ${refLine}`, color: "#dc2626", position: "insideEndTop" },
      });
    }
    if (meanVal !== undefined) {
      markData.push({
        xAxis: meanVal,
        name: `Mean = ${shortNumber(meanVal)}`,
        lineStyle: { color: "#10b981", type: "solid", width: 2 },
        label: { formatter: `M = ${shortNumber(meanVal)}`, color: "#10b981", position: "insideStartTop" },
      });
    }
    return {
      ...base,
      tooltip: {
        trigger: "axis",
        formatter: (params: unknown) => {
          const arr = Array.isArray(params) ? params : [params];
          const first = arr[0] as { data?: [number, number] };
          if (!first?.data) return "";
          const center = first.data[0];
          const lo = (center - step / 2).toFixed(decimals);
          const hi = (center + step / 2).toFixed(decimals);
          return `Bin [${lo}, ${hi}]<br/>Count: <b>${first.data[1]}</b>`;
        },
      },
      xAxis: {
        type: "value",
        scale: true,
        min: axisMin,
        max: axisMax,
        axisLabel: { color: fg },
        splitLine: { show: false },
      },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        {
          type: "bar",
          barWidth: "88%",
          data: barData,
          itemStyle: { color: "#2563eb", borderRadius: [3, 3, 0, 0] },
          markLine:
            markData.length > 0
              ? {
                  silent: true,
                  symbol: "none",
                  data: markData as never,
                }
              : undefined,
        },
      ],
    };
  }

  if (spec.chart_type === "boxplot") {
    const groups = (p.groups as { name: string; values: number[] }[]) || [];
    const isGrayscale = themePalette[0] === "#1f2937";
    const boxFill = isGrayscale ? "#e5e7eb" : dark ? "#1e3a8a" : "#eff6ff";
    const boxBorder = themePalette[0] ?? "#3b82f6";
    const outliers: [number, number][] = [];
    const boxData = groups.map((g, gi) => {
      const s = [...g.values].sort((a, b) => a - b);
      const q = (prob: number) => {
        const pos = prob * (s.length - 1);
        const lo = Math.floor(pos);
        const hi = Math.ceil(pos);
        return s[lo] * (1 - (pos - lo)) + s[hi] * (pos - lo);
      };
      const q1 = q(0.25);
      const q3 = q(0.75);
      const reach = 1.5 * (q3 - q1);
      const inside = s.filter((v) => v >= q1 - reach && v <= q3 + reach);
      s.filter((v) => v < q1 - reach || v > q3 + reach).forEach((v) => outliers.push([gi, v]));
      return [Math.min(inside[0] ?? q1, q1), q1, q(0.5), q3, Math.max(inside[inside.length - 1] ?? q3, q3)];
    });
    return {
      ...base,
      xAxis: { type: "category", data: groups.map((g) => g.name), axisLabel: { color: fg } },
      yAxis: { type: "value", scale: true, axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        { type: "boxplot", data: boxData, itemStyle: { color: boxFill, borderColor: boxBorder } },
        { type: "scatter", name: "Outlier", data: outliers, symbol: "emptyCircle", symbolSize: 8, itemStyle: { color: isGrayscale ? "#1f2937" : "#dc2626" } },
      ],
    };
  }

  if (spec.chart_type === "qq") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const line = (p.line as number[]) || [];
    const xName = (p.x_name as string) || "Theoretical Quantiles";
    const yName = (p.y_name as string) || "Observed";
    const lineName = (p.line_name as string) || "Normal Line";
    const pts = x.map((xv, i) => [xv, y[i]]);
    const linePts = x.map((xv, i) => [xv, line[i]]);
    const side = sideName(y, fg);
    return {
      ...base,
      grid: { left: side.left, right: 26, top: 48, bottom: 48 },
      xAxis: { type: "value", scale: true, name: xName, nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, axisLine: { onZero: false }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", scale: true, name: yName, ...side.axis, axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        { type: "scatter", name: yName, data: pts, symbolSize: 6, itemStyle: { color: themePalette[0] ?? "#2563eb" } },
        { type: "line", name: lineName, data: linePts, showSymbol: false, lineStyle: { color: "#ef4444", width: 2 } },
      ],
    };
  }

  if (spec.chart_type === "heatmap") {
    const labels = (p.labels as string[]) || [];
    const mat = (p.matrix as (number | null)[][]) || [];
    const data: [number, number, number | "-"][] = [];
    for (let i = 0; i < mat.length; i++) {
      for (let j = 0; j < mat[i].length; j++) {
        // No correlation exists for a variable whose values are all the same
        const v = mat[i][j];
        data.push([j, i, typeof v === "number" && Number.isFinite(v) ? Number(v.toFixed(3)) : "-"]);
      }
    }
    return {
      ...base,
      grid: { left: 95, right: 64, top: 48, bottom: 56 },
      tooltip: {
        position: "top",
        formatter: (params: unknown) => {
          const d = (params as { data: [number, number, number | "-"] }).data;
          return `${escapeHtml(labels[d[1]] ?? "")} × ${escapeHtml(labels[d[0]] ?? "")}: <b>${d[2] === "-" ? "—" : d[2]}</b>`;
        },
      },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg, rotate: 20 } },
      yAxis: { type: "category", data: labels, axisLabel: { color: fg } },
      visualMap: {
        min: -1,
        max: 1,
        calculable: true,
        orient: "vertical",
        right: 6,
        top: "middle",
        inRange: { color: ["#dc2626", "#f8fafc", "#2563eb"] },
        textStyle: { color: fg },
      },
      series: [
        {
          type: "heatmap",
          data,
          label: { show: labels.length <= 7, color: "#0f172a", fontSize: 11 },
        },
      ],
    };
  }

  if (spec.chart_type === "missing_matrix") {
    const vars = (p.vars as string[]) || [];
    const patterns = (p.patterns as string[]) || [];
    const mat = (p.matrix as number[][]) || [];
    const data: [number, number, number][] = [];
    for (let i = 0; i < mat.length; i++) {
      for (let j = 0; j < mat[i].length; j++) {
        data.push([j, i, mat[i][j]]);
      }
    }
    return {
      ...base,
      grid: { left: 105, right: 90, top: 48, bottom: 64 },
      tooltip: {
        position: "top",
        formatter: (params: unknown) => {
          const d = (params as { data: [number, number, number] }).data;
          const status = d[2] === 1 ? "Missing" : "Present";
          return `${escapeHtml(patterns[d[1]] ?? "")} — <b>${escapeHtml(vars[d[0]] ?? "")}</b>: ${status}`;
        },
      },
      xAxis: { type: "category", data: vars, axisLabel: { color: fg, rotate: 22 } },
      yAxis: { type: "category", data: patterns, inverse: true, axisLabel: { color: fg } },
      visualMap: {
        type: "piecewise",
        orient: "vertical",
        right: 6,
        top: "middle",
        pieces: [
          { value: 0, label: "Present", color: dark ? "#0284c7" : "#38bdf8" },
          { value: 1, label: "Missing", color: "#ef4444" },
        ],
        textStyle: { color: fg },
      },
      series: [
        {
          type: "heatmap",
          data,
          itemStyle: { borderColor: dark ? "#0f172a" : "#ffffff", borderWidth: 1.5 },
        },
      ],
    };
  }

  if (spec.chart_type === "scatter_reg") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const fitted = p.fitted as number[] | undefined;
    const xName = (p.x_name as string) || "X";
    const yName = (p.y_name as string) || "Y";
    const pts = x.map((xv, i) => [xv, y[i]]);
    const series: echarts.SeriesOption[] = [
      { type: "scatter", name: "Observations", data: pts, symbolSize: 7, itemStyle: { color: "#2563eb", opacity: 0.8 } },
    ];
    if (fitted && fitted.length === x.length) {
      const linePts = x.map((xv, i) => [xv, fitted[i]]).sort((a, b) => a[0] - b[0]);
      series.push({ type: "line", name: "OLS Fit", data: linePts, showSymbol: false, lineStyle: { color: "#dc2626", width: 2 } });
    } else {
      series[0] = {
        ...series[0],
        markLine: { silent: true, symbol: "none", lineStyle: { color: "#ef4444", type: "dashed" }, data: [{ yAxis: 0 }] },
      };
    }
    const side = sideName(y, fg);
    return {
      ...base,
      grid: { left: side.left, right: 26, top: 48, bottom: 48 },
      xAxis: { type: "value", scale: true, name: xName, nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, axisLine: { onZero: false }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", scale: true, name: yName, ...side.axis, axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series,
    };
  }

  if (spec.chart_type === "dist_curve") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const mark = p.mark as number | undefined;
    const markY = p.mark_y as number | undefined;
    const xName = (p.x_name as string) || "";
    const yName = (p.y_name as string) || "";
    const pts = x.map((xv, i) => [xv, y[i]]);
    const markData: Record<string, unknown>[] = [];
    if (typeof mark === "number" && Number.isFinite(mark)) {
      markData.push({
        xAxis: mark,
        label: { formatter: `${Number.isInteger(mark) ? mark : mark.toFixed(3)}`, color: "#dc2626" },
        lineStyle: { color: "#dc2626", type: "dashed", width: 2 },
      });
    }
    if (typeof markY === "number" && Number.isFinite(markY)) {
      markData.push({
        yAxis: markY,
        label: { formatter: `1−β = ${markY.toFixed(2)}`, color: "#059669", position: "insideEndTop" },
        lineStyle: { color: "#059669", type: "dashed", width: 1.5 },
      });
    }
    return {
      ...base,
      tooltip: { trigger: "axis" },
      grid: { left: yName ? 68 : 58, right: 26, top: 48, bottom: xName ? 52 : 44 },
      xAxis: {
        type: "value",
        name: xName || undefined,
        nameLocation: "middle",
        nameGap: 26,
        nameTextStyle: { color: fg },
        axisLabel: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      yAxis: {
        type: "value",
        name: yName || undefined,
        nameTextStyle: { color: fg },
        axisLabel: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      series: [
        {
          type: "line",
          smooth: true,
          showSymbol: false,
          data: pts,
          lineStyle: { color: "#2563eb", width: 2.5 },
          areaStyle: { color: "rgba(37, 99, 235, 0.18)" },
          markLine:
            markData.length > 0
              ? {
                  symbol: "none",
                  data: markData as never,
                }
              : undefined,
        },
      ],
    };
  }

  if (spec.chart_type === "cooks_d") {
    const rows = (p.rows as number[]) || [];
    const values = (p.values as number[]) || [];
    const threshold = typeof p.threshold === "number" ? p.threshold : 0;
    const isGrayscale = themePalette[0] === "#1f2937";
    const normalColor = themePalette[0] ?? "#2563eb";
    const flagColor = isGrayscale ? "#111827" : (themePalette[3] ?? "#dc2626");
    return {
      ...base,
      tooltip: {
        trigger: "axis",
        formatter: (params: unknown) => {
          const arr = Array.isArray(params) ? params : [params];
          const first = arr[0] as { name?: string; value?: number };
          if (!first) return "";
          const v = Number(first.value ?? 0);
          return `Row ${escapeHtml(String(first.name ?? ""))}<br/>Cook's D: <b>${v.toFixed(4)}</b>${v > threshold ? " (Influential)" : ""}`;
        },
      },
      grid: { left: 66, right: 26, top: 48, bottom: 52 },
      xAxis: {
        type: "category",
        name: "Observation Row #",
        nameLocation: "middle",
        nameGap: 26,
        nameTextStyle: { color: fg },
        data: rows.map((r) => String(r)),
        axisLabel: { color: fg },
      },
      yAxis: {
        type: "value",
        name: "Cook's Distance (D)",
        nameTextStyle: { color: fg },
        axisLabel: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      series: [
        {
          type: "bar",
          data: values.map((v) => ({
            value: v,
            itemStyle: { color: v > threshold ? flagColor : normalColor, borderRadius: [3, 3, 0, 0] },
          })),
          markLine:
            threshold > 0
              ? {
                  silent: true,
                  symbol: "none",
                  lineStyle: { color: flagColor, type: "dashed", width: 1.8 },
                  label: { formatter: `4/n = ${threshold.toFixed(4)}`, color: flagColor, position: "insideEndTop" },
                  data: [{ yAxis: threshold }],
                }
              : undefined,
        },
      ],
    };
  }

  if (spec.chart_type === "line_multi") {
    const labels = (p.labels as string[]) || [];
    const seriesInput = (p.series as { name: string; data: (number | null)[] }[]) || [];
    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 62, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: seriesInput.map((s, idx) => ({
        name: s.name,
        type: "line",
        data: s.data,
        symbolSize: 6,
        lineStyle: { width: 2.2, color: PALETTE[idx % PALETTE.length] },
        itemStyle: { color: PALETTE[idx % PALETTE.length] },
      })),
    };
  }

  if (spec.chart_type === "scree") {
    const comps = (p.components as number[]) || [];
    const eigs = (p.eigenvalues as number[]) || [];
    return {
      ...base,
      tooltip: { trigger: "axis" },
      xAxis: { type: "category", data: comps.map((c) => `PC${c}`), axisLabel: { color: fg } },
      yAxis: { type: "value", name: "Eigenvalue", axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        {
          type: "line",
          data: eigs,
          symbolSize: 9,
          lineStyle: { color: "#2563eb", width: 2.5 },
          itemStyle: { color: "#2563eb" },
          markLine: {
            silent: true,
            symbol: "none",
            label: { formatter: "Kaiser = 1.0", color: "#dc2626" },
            lineStyle: { color: "#dc2626", type: "dashed" },
            data: [{ yAxis: 1.0 }],
          },
        },
      ],
    };
  }

  if (spec.chart_type === "cluster_scatter") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const clusters = (p.clusters as number[]) || [];
    const xName = (p.x_name as string) || "X";
    const yName = (p.y_name as string) || "Y";
    const groups = new Map<number, [number, number][]>();
    clusters.forEach((c, i) => {
      if (!groups.has(c)) groups.set(c, []);
      groups.get(c)!.push([x[i], y[i]]);
    });
    const series: echarts.SeriesOption[] = Array.from(groups.entries())
      .sort((a, b) => a[0] - b[0])
      .map(([c, pts], idx) => ({
        name: `Cluster ${c}`,
        type: "scatter",
        data: pts,
        symbolSize: 8,
        itemStyle: { color: PALETTE[idx % PALETTE.length] },
      }));
    return {
      ...base,
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 62, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "value", name: xName, nameLocation: "middle", nameGap: 24, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", name: yName, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series,
    };
  }

  if (spec.chart_type === "control_chart") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const cl = p.cl as number;
    const ucl = p.ucl as number;
    const lcl = p.lcl as number;
    const oocArr = Array.isArray(p.ooc) ? (p.ooc as number[]) : null;
    const oocSet = oocArr ? new Set(oocArr) : null;
    const styled = y.map((v, i) => {
      const isOoc = oocSet
        ? oocSet.has(x[i] ?? i + 1)
        : v > ucl + 1e-12 || v < lcl - 1e-12;
      return isOoc
        ? { value: v, itemStyle: { color: "#dc2626" }, symbolSize: 9 }
        : { value: v, itemStyle: { color: "#2563eb" }, symbolSize: 5 };
    });
    const allVals = [...y, cl, ucl, lcl].filter((v) => typeof v === "number" && Number.isFinite(v));
    const [yMinRaw, yMaxRaw] = arrayMinMax(allVals);
    const rawSpan = Math.max(0, yMaxRaw - yMinRaw);
    const span = rawSpan < 1e-4 ? Math.max(Math.abs(cl) * 0.05, 0.5) : rawSpan;
    const dec = span < 2 ? 3 : span < 20 ? 2 : 1;
    const pad = span * 0.14;
    return {
      ...base,
      grid: { left: 68, right: 86, top: 48, bottom: 44 },
      tooltip: { trigger: "axis" },
      xAxis: { type: "category", data: x.map(String), axisLabel: { color: fg } },
      yAxis: {
        type: "value",
        min: Number((yMinRaw - pad).toFixed(dec + 2)),
        max: Number((yMaxRaw + pad).toFixed(dec + 2)),
        axisLabel: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      series: [
        {
          type: "line",
          data: styled,
          lineStyle: { color: "#2563eb", width: 1.8 },
          markLine: {
            silent: true,
            symbol: "none",
            data: [
              { yAxis: ucl, label: { formatter: `UCL ${ucl.toFixed(dec)}`, color: "#dc2626" }, lineStyle: { color: "#dc2626", type: "dashed" } },
              { yAxis: cl, label: { formatter: `CL ${cl.toFixed(dec)}`, color: "#059669" }, lineStyle: { color: "#059669", type: "solid" } },
              { yAxis: lcl, label: { formatter: `LCL ${lcl.toFixed(dec)}`, color: "#dc2626" }, lineStyle: { color: "#dc2626", type: "dashed" } },
            ],
          },
        },
      ],
    };
  }

  if (spec.chart_type === "hist_normal") {
    const labels = (p.labels as string[]) || [];
    const counts = (p.counts as number[]) || [];
    const curve = (p.curve as number[]) || [];
    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 56, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg, rotate: labels.length > 10 ? 25 : 0 } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        { name: "Frequency", type: "bar", barCategoryGap: "6%", data: counts, itemStyle: { color: "#3b82f6", opacity: 0.8 } },
        { name: "Normal Curve", type: "line", smooth: true, showSymbol: false, data: curve, itemStyle: { color: "#dc2626" }, lineStyle: { color: "#dc2626", width: 2.5 } },
      ],
    };
  }

  if (spec.chart_type === "pareto") {
    const labels = (p.labels as string[]) || [];
    const counts = (p.counts as number[]) || [];
    const cumPct = (p.cum_pct as number[]) || [];
    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 56, right: 56, top: 48, bottom: 58 },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg } },
      yAxis: [
        { type: "value", name: "Count", axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
        { type: "value", name: "Cumulative %", min: 0, max: 100, axisLabel: { color: fg, formatter: "{value}%" }, nameTextStyle: { color: fg }, splitLine: { show: false } },
      ],
      series: [
        { name: "Count", type: "bar", data: counts, itemStyle: { color: "#2563eb", borderRadius: [4, 4, 0, 0] } },
        {
          name: "Cumulative %",
          type: "line",
          yAxisIndex: 1,
          data: cumPct,
          symbolSize: 7,
          lineStyle: { color: "#dc2626", width: 2.5 },
          itemStyle: { color: "#dc2626" },
          markLine: { silent: true, symbol: "none", lineStyle: { color: "#f59e0b", type: "dashed" }, data: [{ yAxis: 80, label: { formatter: "80%" } }] },
        },
      ],
    };
  }

  if (spec.chart_type === "dotplot") {
    const points = (p.points as [number, number][]) || [];
    const xName = (p.x_name as string) || "Value";
    return {
      ...base,
      xAxis: { type: "value", scale: true, name: xName, nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", name: "Count", minInterval: 1, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [{ type: "scatter", data: points, symbolSize: 9, itemStyle: { color: "#2563eb" } }],
    };
  }

  if (spec.chart_type === "interval_plot") {
    const labels = (p.labels as string[]) || [];
    const means = (p.means as number[]) || [];
    const lowers = (p.lowers as number[]) || [];
    const uppers = (p.uppers as number[]) || [];
    const errData = labels.map((_, i) => [i, lowers[i], uppers[i]]);
    return {
      ...base,
      tooltip: {
        trigger: "axis",
        formatter: (params: unknown) => {
          const arr = params as { dataIndex: number }[];
          const i = arr[0]?.dataIndex ?? 0;
          return `<b>${escapeHtml(labels[i] ?? "")}</b><br/>Mean: ${means[i]}<br/>CI: [${lowers[i]}, ${uppers[i]}]`;
        },
      },
      xAxis: { type: "category", data: labels, axisLabel: { color: fg } },
      yAxis: { type: "value", scale: true, axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        {
          name: "CI",
          type: "custom",
          encode: { x: 0, y: [1, 2] },
          renderItem: (_params, api) => {
            const x = api.coord([api.value(0), 0])[0];
            const yLo = api.coord([0, api.value(1)])[1];
            const yHi = api.coord([0, api.value(2)])[1];
            const cap = 10;
            const ciStroke = themePalette[0] ?? "#2563eb";
            return {
              type: "group",
              children: [
                { type: "line", shape: { x1: x, y1: yLo, x2: x, y2: yHi }, style: { stroke: ciStroke, lineWidth: 2.5 } },
                { type: "line", shape: { x1: x - cap, y1: yLo, x2: x + cap, y2: yLo }, style: { stroke: ciStroke, lineWidth: 2.5 } },
                { type: "line", shape: { x1: x - cap, y1: yHi, x2: x + cap, y2: yHi }, style: { stroke: ciStroke, lineWidth: 2.5 } },
              ],
            };
          },
          data: errData,
        },
        { name: "Mean", type: "scatter", data: means, symbolSize: 10, itemStyle: { color: themePalette[0] === "#1f2937" ? "#111827" : "#dc2626" } },
      ],
    };
  }

  if (spec.chart_type === "forest") {
    const rawItems = (p.items as { label: string; est: number; lo: number; hi: number }[]) || [];
    const items = rawItems.filter(
      (it) => Number.isFinite(it.est) && Number.isFinite(it.lo) && Number.isFinite(it.hi)
    );
    const refX = typeof p.ref_x === "number" && Number.isFinite(p.ref_x) ? p.ref_x : 0;
    const xName = (p.x_name as string) || "Estimate";
    const refLabel = (p.ref_label as string) || `${refX}`;
    const labels = items.map((it) => it.label);
    const allNums = items.flatMap((it) => [it.lo, it.est, it.hi]).concat([refX]);
    const [rawMin, rawMax] = arrayMinMax(allNums);
    const span = Math.max(rawMax - rawMin, 0.2);
    const xMin = Number((rawMin - span * 0.12).toFixed(4));
    const xMax = Number((rawMax + span * 0.12).toFixed(4));
    const errData = items.map((it, idx) => [idx, it.lo, it.hi, it.est]);
    const scatterData = items.map((it, idx) => [it.est, idx]);

    return {
      ...base,
      grid: { left: 112, right: 28, top: 48, bottom: 48 },
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
        formatter: (params: unknown) => {
          const arr = Array.isArray(params) ? params : [params];
          const first = arr[0] as { dataIndex?: number };
          const idx = first?.dataIndex ?? 0;
          const it = items[idx];
          if (!it) return "";
          return `<b>${escapeHtml(it.label)}</b><br/>Estimate: <b>${it.est}</b><br/>CI: [${it.lo}, ${it.hi}]`;
        },
      },
      xAxis: {
        type: "value",
        name: xName,
        nameLocation: "middle",
        nameGap: 26,
        min: xMin,
        max: xMax,
        axisLabel: { color: fg },
        nameTextStyle: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      yAxis: {
        type: "category",
        data: labels,
        axisLabel: { color: fg },
      },
      series: [
        {
          name: "CI",
          type: "custom",
          encode: { y: 0, x: [1, 2] },
          renderItem: (_params, api) => {
            const y = api.coord([0, api.value(0)])[1];
            const xLo = api.coord([api.value(1), 0])[0];
            const xHi = api.coord([api.value(2), 0])[0];
            const cap = 6;
            const ciStroke = themePalette[0] ?? "#2563eb";
            return {
              type: "group",
              children: [
                { type: "line", shape: { x1: xLo, y1: y, x2: xHi, y2: y }, style: { stroke: ciStroke, lineWidth: 2.2 } },
                { type: "line", shape: { x1: xLo, y1: y - cap, x2: xLo, y2: y + cap }, style: { stroke: ciStroke, lineWidth: 2.2 } },
                { type: "line", shape: { x1: xHi, y1: y - cap, x2: xHi, y2: y + cap }, style: { stroke: ciStroke, lineWidth: 2.2 } },
              ],
            };
          },
          data: errData,
          markLine: {
            silent: true,
            symbol: "none",
            lineStyle: { color: themePalette[0] === "#1f2937" ? "#4b5563" : "#dc2626", type: "dashed", width: 1.8 },
            label: { formatter: refLabel, color: themePalette[0] === "#1f2937" ? "#4b5563" : "#dc2626", position: "insideEndTop" },
            data: [{ xAxis: refX }],
          },
        },
        {
          name: "Estimate",
          type: "scatter",
          data: scatterData,
          symbolSize: 8,
          itemStyle: { color: themePalette[0] === "#1f2937" ? "#111827" : "#dc2626" },
        },
      ],
    };
  }

  if (spec.chart_type === "doe_pareto") {
    const labels = (p.labels as string[]) || [];
    const values = (p.values as number[]) || [];
    const crit = typeof p.crit === "number" ? p.crit : 0;
    const critLabel = (p.crit_label as string) || `Crit = ${crit}`;
    const xName = (p.x_name as string) || "Standardized Effect |t|";
    const maxVal = Math.max(crit * 1.15, ...values.map((v) => Math.abs(v)), 1);

    return {
      ...base,
      grid: { left: 130, right: 32, top: 44, bottom: 50 },
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
      },
      xAxis: {
        type: "value",
        name: xName,
        nameLocation: "middle",
        nameGap: 26,
        min: 0,
        max: Number((maxVal * 1.08).toFixed(4)),
        axisLabel: { color: fg },
        nameTextStyle: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      yAxis: {
        type: "category",
        inverse: true,
        data: labels,
        axisLabel: { color: fg },
      },
      series: [
        {
          name: xName,
          type: "bar",
          data: values.map((v) => ({
            value: v,
            itemStyle: {
              color: v >= crit ? "#dc2626" : "#3b82f6",
              borderRadius: [0, 3, 3, 0],
            },
          })),
          markLine: {
            silent: true,
            symbol: "none",
            lineStyle: { color: "#dc2626", type: "dashed", width: 2 },
            label: { formatter: critLabel, color: "#dc2626", position: "insideEndTop" },
            data: [{ xAxis: crit }],
          },
        },
      ],
    };
  }

  if (spec.chart_type === "capability") {
    const bars = (p.bars as [number, number][]) || [];
    const overall = (p.overall as [number, number][]) || [];
    const within = (p.within as [number, number][]) || [];
    const lsl = typeof p.lsl === "number" ? p.lsl : undefined;
    const usl = typeof p.usl === "number" ? p.usl : undefined;
    const target = typeof p.target === "number" ? p.target : undefined;
    const meanVal = typeof p.mean === "number" ? p.mean : undefined;
    const xName = (p.x_name as string) || "Measurement";

    const meanColor = dark ? "#60a5fa" : "#2563eb";
    const fmtNum = (v: number) => {
      const av = Math.abs(v);
      if (av > 0 && av < 0.1) return v.toFixed(4);
      if (av < 10) return v.toFixed(3);
      return v.toFixed(2);
    };

    const markData: Record<string, unknown>[] = [];
    if (lsl !== undefined) {
      markData.push({
        xAxis: lsl,
        lineStyle: { color: "#dc2626", type: "dashed", width: 2.2 },
        label: { formatter: `LSL ${fmtNum(lsl)}`, color: "#ef4444", position: "insideEndTop" },
      });
    }
    if (usl !== undefined) {
      markData.push({
        xAxis: usl,
        lineStyle: { color: "#dc2626", type: "dashed", width: 2.2 },
        label: { formatter: `USL ${fmtNum(usl)}`, color: "#ef4444", position: "insideEndTop" },
      });
    }
    if (target !== undefined) {
      markData.push({
        xAxis: target,
        lineStyle: { color: "#10b981", type: "dotted", width: 2 },
        label: { formatter: `T ${fmtNum(target)}`, color: "#10b981", position: "insideMiddleTop" },
      });
    }
    if (meanVal !== undefined) {
      markData.push({
        xAxis: meanVal,
        lineStyle: { color: meanColor, type: "solid", width: 1.5 },
        label: { formatter: `x̄ ${fmtNum(meanVal)}`, color: meanColor, position: "insideStartTop" },
      });
    }

    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 56, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "value", scale: true, name: xName, nameLocation: "middle", nameGap: 24, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { show: false } },
      yAxis: { type: "value", name: "Count", axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        {
          name: "Observed",
          type: "bar",
          barWidth: "85%",
          data: bars,
          itemStyle: { color: "rgba(37, 99, 235, 0.35)", borderColor: "#2563eb", borderWidth: 1 },
          markLine: markData.length > 0 ? { silent: true, symbol: "none", data: markData as never } : undefined,
        },
        {
          name: "Overall Normal",
          type: "line",
          smooth: true,
          showSymbol: false,
          data: overall,
          itemStyle: { color: "#dc2626" },
          lineStyle: { color: "#dc2626", width: 2.4 },
        },
        {
          name: "Within Normal",
          type: "line",
          smooth: true,
          showSymbol: false,
          data: within,
          itemStyle: { color: "#10b981" },
          lineStyle: { color: "#10b981", width: 2.2, type: "dashed" },
        },
      ],
    };
  }

  if (spec.chart_type === "km_curve") {
    const seriesIn = (p.series as { name: string; steps: [number, number][]; censored: [number, number][] }[]) || [];
    const xName = (p.x_name as string) || "Time";
    const yName = (p.y_name as string) || "Survival S(t)";
    const series: echarts.SeriesOption[] = [];
    seriesIn.forEach((s, idx) => {
      const col = PALETTE[idx % PALETTE.length];
      series.push({
        name: s.name,
        type: "line",
        step: "end",
        showSymbol: false,
        data: s.steps,
        lineStyle: { color: col, width: 2.5 },
        itemStyle: { color: col },
      });
      if (s.censored && s.censored.length > 0) {
        series.push({
          name: `${s.name} (Censored)`,
          type: "scatter",
          symbol: "diamond",
          symbolSize: 7,
          data: s.censored,
          itemStyle: { color: col, borderColor: dark ? "#0f172a" : "#ffffff", borderWidth: 1 },
        });
      }
    });
    return {
      ...base,
      tooltip: { trigger: "axis" },
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 60, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "value", name: xName, nameLocation: "middle", nameGap: 24, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", min: 0, max: 1.02, name: yName, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series,
    };
  }

  if (spec.chart_type === "var_control_chart") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const ucls = (p.ucls as number[]) || [];
    const lcls = (p.lcls as number[]) || [];
    const cl = p.cl as number;
    const yName = (p.y_name as string) || "Value";
    const styled = y.map((v, i) => {
      const hi = ucls[i] ?? Number.POSITIVE_INFINITY;
      const lo = lcls[i] ?? Number.NEGATIVE_INFINITY;
      return v > hi + 1e-12 || v < lo - 1e-12
        ? { value: v, itemStyle: { color: "#dc2626" }, symbolSize: 9 }
        : { value: v, itemStyle: { color: "#2563eb" }, symbolSize: 5 };
    });
    const allVals = [...y, ...ucls, ...lcls, cl].filter((v) => typeof v === "number" && Number.isFinite(v));
    const [yMinRaw, yMaxRaw] = arrayMinMax(allVals);
    const span = Math.max(yMaxRaw - yMinRaw, 1e-4);
    const pad = span * 0.14;
    return {
      ...base,
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 64, right: 30, top: 48, bottom: 58 },
      tooltip: { trigger: "axis" },
      xAxis: { type: "category", data: x.map(String), axisLabel: { color: fg } },
      yAxis: {
        type: "value",
        name: yName,
        min: Math.max(0, Number((yMinRaw - pad).toFixed(4))),
        max: Number((yMaxRaw + pad).toFixed(4)),
        axisLabel: { color: fg },
        nameTextStyle: { color: fg },
        splitLine: { lineStyle: { color: gridLine } },
      },
      series: [
        {
          name: yName,
          type: "line",
          data: styled,
          itemStyle: { color: "#2563eb" },
          lineStyle: { color: "#2563eb", width: 2 },
        },
        {
          name: "UCL",
          type: "line",
          step: "middle",
          showSymbol: false,
          data: ucls,
          itemStyle: { color: "#dc2626" },
          lineStyle: { color: "#dc2626", type: "dashed", width: 1.6 },
        },
        {
          name: `CL (${cl.toFixed(4)})`,
          type: "line",
          showSymbol: false,
          data: x.map(() => cl),
          itemStyle: { color: "#059669" },
          lineStyle: { color: "#059669", width: 1.8 },
        },
        {
          name: "LCL",
          type: "line",
          step: "middle",
          showSymbol: false,
          data: lcls,
          itemStyle: { color: "#dc2626" },
          lineStyle: { color: "#dc2626", type: "dashed", width: 1.6 },
        },
      ],
    };
  }

  if (spec.chart_type === "ancova_plot") {
    const groups = (p.groups as { name: string; points: [number, number][]; line: [number, number][] }[]) || [];
    const xName = (p.x_name as string) || "Covariate";
    const yName = (p.y_name as string) || "Response";
    const series: echarts.SeriesOption[] = [];
    groups.forEach((g, idx) => {
      const col = PALETTE[idx % PALETTE.length];
      series.push({
        name: g.name,
        type: "scatter",
        data: g.points,
        symbolSize: 7,
        itemStyle: { color: col, opacity: 0.78 },
      });
      series.push({
        name: `${g.name} (fit)`,
        type: "line",
        data: g.line,
        showSymbol: false,
        itemStyle: { color: col },
        lineStyle: { color: col, width: 2.3 },
      });
    });
    return {
      ...base,
      legend: { bottom: 4, textStyle: { color: fg } },
      grid: { left: 62, right: 24, top: 48, bottom: 58 },
      xAxis: { type: "value", scale: true, name: xName, nameLocation: "middle", nameGap: 24, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", scale: true, name: yName, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series,
    };
  }

  return base;
}

function applyPlotStyle(
  opt: echarts.EChartsOption,
  spec: ChartSpec,
  effDark: boolean,
  theme: PlotThemeMeta
): echarts.EChartsOption {
  const s = spec.style;
  if (!s) return opt;

  const fg = effDark ? "#f1f5f9" : theme.id === "apa_grayscale" ? "#111827" : "#1e293b";
  const mutedFg = effDark ? "#94a3b8" : "#475569";
  const fontSize = Math.min(18, Math.max(11, s.fontSize ?? 12));
  const fontKey = s.fontFamily ?? theme.defaultFont;
  const fontFamily = FONT_FAMILIES[fontKey];
  const hasSubtitle = Boolean(s.subtitle?.trim());
  const titleText = s.title !== undefined ? s.title : spec.title;

  const patchAxis = (ax: unknown, isY: boolean, customLabel?: string) => {
    if (!ax || typeof ax !== "object") return ax;
    const obj = ax as Record<string, unknown>;
    const existingLabel = (obj.axisLabel as Record<string, unknown> | undefined) ?? {};
    const existingNameStyle = (obj.nameTextStyle as Record<string, unknown> | undefined) ?? {};
    const existingSplit = (obj.splitLine as Record<string, unknown> | undefined) ?? {};
    const patched: Record<string, unknown> = {
      ...obj,
      axisLabel: { ...existingLabel, color: fg, fontSize: Math.max(11, fontSize - 1), fontFamily },
      nameTextStyle: { ...existingNameStyle, color: fg, fontSize, fontFamily, fontWeight: 600 },
    };
    if (s.showGrid !== undefined) {
      patched.splitLine = { ...existingSplit, show: s.showGrid };
    }
    if (customLabel !== undefined && customLabel.trim() !== "") {
      patched.name = customLabel.trim();
      patched.nameLocation = "middle";
      patched.nameGap = isY ? Math.max(42, fontSize * 2.8, Number(obj.nameGap) || 0) : Math.max(28, fontSize * 2.1);
    }
    return patched;
  };

  const mapAxis = (ax: unknown, isY: boolean, label?: string) =>
    Array.isArray(ax) ? ax.map((a) => patchAxis(a, isY, label)) : patchAxis(ax, isY, label);

  const curGrid = (!Array.isArray(opt.grid) && opt.grid ? opt.grid : {}) as Record<string, unknown>;
  const curLeft = typeof curGrid.left === "number" ? curGrid.left : 58;
  const curBottom = typeof curGrid.bottom === "number" ? curGrid.bottom : 44;
  const curTop = typeof curGrid.top === "number" ? curGrid.top : 48;

  const gridTop = hasSubtitle ? Math.max(curTop, 64) : curTop;
  const gridLeft = s.yLabel?.trim() ? Math.max(curLeft, 66) : curLeft;
  const gridBottom = s.xLabel?.trim() ? Math.max(curBottom, 54) : curBottom;

  const prevTitle = (!Array.isArray(opt.title) && opt.title ? opt.title : {}) as Record<string, unknown>;
  const prevLegend = (!Array.isArray(opt.legend) && opt.legend ? opt.legend : {}) as Record<string, unknown>;

  let nextSeries = opt.series;
  if (theme.id !== "default" && Array.isArray(nextSeries)) {
    nextSeries = nextSeries.map((ser, idx) => {
      if (!ser || typeof ser !== "object") return ser;
      const rec = ser as Record<string, unknown>;
      const t = rec.type;
      const c = theme.palette[idx % theme.palette.length];
      if (t === "bar" || t === "line" || t === "scatter") {
        const prevItem = (rec.itemStyle as Record<string, unknown> | undefined) ?? {};
        const prevLine = (rec.lineStyle as Record<string, unknown> | undefined) ?? {};
        const hasMarkLine = Boolean(rec.markLine);
        const keepSemanticRed = prevItem.color === "#ef4444" || prevLine.color === "#ef4444";
        const patched: Record<string, unknown> = { ...rec };
        if (!keepSemanticRed || theme.id === "apa_grayscale") {
          if (rec.itemStyle !== undefined || !hasMarkLine) {
            patched.itemStyle = { ...prevItem, color: c };
          }
          if (rec.lineStyle !== undefined) {
            patched.lineStyle = { ...prevLine, color: c };
          }
        }
        return patched as typeof ser;
      }
      return ser;
    });
  }

  let nextVisualMap = opt.visualMap;
  if (spec.chart_type === "missing_matrix" && theme.id === "apa_grayscale" && nextVisualMap && !Array.isArray(nextVisualMap)) {
    nextVisualMap = {
      ...(nextVisualMap as Record<string, unknown>),
      pieces: [
        { value: 0, label: "Present", color: "#e5e7eb" },
        { value: 1, label: "Missing", color: "#1f2937" },
      ],
    } as echarts.EChartsOption["visualMap"];
  }

  return {
    ...opt,
    backgroundColor: theme.darkCanvas ? "#0f172a" : opt.backgroundColor,
    color: theme.palette,
    textStyle: { fontFamily, fontSize, color: fg },
    title: {
      ...prevTitle,
      text: titleText,
      subtext: hasSubtitle ? s.subtitle?.trim() : undefined,
      textStyle: { color: fg, fontSize: fontSize + 2, fontFamily, fontWeight: 700 },
      subtextStyle: { color: mutedFg, fontSize: Math.max(11, fontSize - 1), fontFamily },
    },
    grid: { ...curGrid, top: gridTop, left: gridLeft, bottom: gridBottom },
    xAxis: mapAxis(opt.xAxis, false, s.xLabel) as echarts.EChartsOption["xAxis"],
    yAxis: mapAxis(opt.yAxis, true, s.yLabel) as echarts.EChartsOption["yAxis"],
    legend:
      s.showLegend !== undefined || opt.legend
        ? {
            ...prevLegend,
            show: s.showLegend ?? true,
            textStyle: { color: fg, fontSize: Math.max(11, fontSize - 1), fontFamily },
          }
        : undefined,
    series: nextSeries,
    visualMap: nextVisualMap,
  };
}

/**
 * Render any ChartSpec offscreen in clean print styling and return a PNG data URL.
 * Used when embedding charts into Word (.docx) / HTML reports (pixelRatio=2) and 300 DPI PNG export (pixelRatio=3).
 */
export function renderChartToPngBase64(spec: ChartSpec, pixelRatio = 2): string | null {
  if (typeof document === "undefined") return null;
  const { width, height } = exportDimensions(spec.style?.aspect);
  const isDarkTheme = spec.style?.theme === "minimal_dark";
  const bg = isDarkTheme ? "#0f172a" : "#ffffff";
  const host = document.createElement("div");
  host.style.position = "fixed";
  host.style.left = "-99999px";
  host.style.top = "0";
  host.style.width = `${width}px`;
  host.style.height = `${height}px`;
  host.style.pointerEvents = "none";
  document.body.appendChild(host);
  let inst: echarts.ECharts | null = null;
  try {
    inst = echarts.init(host, undefined, { renderer: "canvas", width, height });
    const opt = buildOption(spec, isDarkTheme);
    inst.setOption({
      ...opt,
      animation: false,
      backgroundColor: bg,
      toolbox: { show: false },
    });
    return inst.getDataURL({
      type: "png",
      pixelRatio,
      backgroundColor: bg,
    });
  } catch {
    return null;
  } finally {
    inst?.dispose();
    host.remove();
  }
}

/**
 * Render any ChartSpec offscreen using ECharts SVG renderer for crisp vector export.
 */
export function renderChartToSvgString(spec: ChartSpec): string | null {
  if (typeof document === "undefined") return null;
  const { width, height } = exportDimensions(spec.style?.aspect);
  const isDarkTheme = spec.style?.theme === "minimal_dark";
  const bg = isDarkTheme ? "#0f172a" : "#ffffff";
  const host = document.createElement("div");
  host.style.position = "fixed";
  host.style.left = "-99999px";
  host.style.top = "0";
  host.style.width = `${width}px`;
  host.style.height = `${height}px`;
  host.style.pointerEvents = "none";
  document.body.appendChild(host);
  let inst: echarts.ECharts | null = null;
  try {
    inst = echarts.init(host, undefined, { renderer: "svg", width, height });
    const opt = buildOption(spec, isDarkTheme);
    inst.setOption({
      ...opt,
      animation: false,
      backgroundColor: bg,
      toolbox: { show: false },
    });
    return inst.renderToSVGString();
  } catch {
    return null;
  } finally {
    inst?.dispose();
    host.remove();
  }
}

export function EChartBox({ spec, dark, height }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const inst = echarts.init(el);
    inst.setOption(buildOption(spec, dark), true);
    const onResize = () => inst.resize();
    window.addEventListener("resize", onResize);
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(() => inst.resize()) : null;
    ro?.observe(el);
    return () => {
      window.removeEventListener("resize", onResize);
      ro?.disconnect();
      inst.dispose();
    };
  }, [spec, dark]);

  return <div ref={ref} className="chart-box" style={height ? { height } : undefined} />;
}

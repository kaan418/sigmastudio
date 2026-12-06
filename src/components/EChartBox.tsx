import { useEffect, useRef } from "react";
import * as echarts from "echarts";
import type { ChartSpec } from "../types";

interface Props {
  spec: ChartSpec;
  dark: boolean;
}

const PALETTE = ["#2563eb", "#f59e0b", "#10b981", "#ef4444", "#8b5cf6", "#06b6d4", "#ec4899"];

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

function escapeHtml(raw: string): string {
  return String(raw)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function buildOption(spec: ChartSpec, dark: boolean): echarts.EChartsOption {
  const fg = dark ? "#e2e8f0" : "#1e293b";
  const gridLine = dark ? "#334155" : "#e2e8f0";
  const base: echarts.EChartsOption = {
    backgroundColor: "transparent",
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
    const barData = counts.map((c, i) => [Number((min + (i + 0.5) * step).toFixed(4)), c]);
    const markData: Record<string, unknown>[] = [];
    if (refLine !== undefined) {
      markData.push({
        xAxis: refLine,
        name: `μ₀ = ${refLine.toFixed(2)}`,
        lineStyle: { color: "#dc2626", type: "dashed", width: 2 },
        label: { formatter: `μ₀ = ${refLine.toFixed(2)}`, color: "#dc2626", position: "insideEndTop" },
      });
    }
    if (meanVal !== undefined) {
      markData.push({
        xAxis: meanVal,
        name: `Mean = ${meanVal.toFixed(2)}`,
        lineStyle: { color: "#10b981", type: "solid", width: 2 },
        label: { formatter: `M = ${meanVal.toFixed(2)}`, color: "#10b981", position: "insideStartTop" },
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
          const lo = (center - step / 2).toFixed(2);
          const hi = (center + step / 2).toFixed(2);
          return `Bin [${lo}, ${hi}]<br/>Count: <b>${first.data[1]}</b>`;
        },
      },
      xAxis: {
        type: "value",
        scale: true,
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
    const boxData = groups.map((g) => {
      const s = [...g.values].sort((a, b) => a - b);
      const q = (prob: number) => {
        const pos = prob * (s.length - 1);
        const lo = Math.floor(pos);
        const hi = Math.ceil(pos);
        return s[lo] * (1 - (pos - lo)) + s[hi] * (pos - lo);
      };
      return [s[0], q(0.25), q(0.5), q(0.75), s[s.length - 1]];
    });
    return {
      ...base,
      xAxis: { type: "category", data: groups.map((g) => g.name), axisLabel: { color: fg } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [{ type: "boxplot", data: boxData, itemStyle: { color: dark ? "#1e3a8a" : "#eff6ff", borderColor: "#3b82f6" } }],
    };
  }

  if (spec.chart_type === "qq") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const line = (p.line as number[]) || [];
    const pts = x.map((xv, i) => [xv, y[i]]);
    const linePts = x.map((xv, i) => [xv, line[i]]);
    return {
      ...base,
      xAxis: { type: "value", name: "Theoretical Quantiles", nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", name: "Observed", axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        { type: "scatter", name: "Observed", data: pts, symbolSize: 6, itemStyle: { color: "#2563eb" } },
        { type: "line", name: "Normal Line", data: linePts, showSymbol: false, lineStyle: { color: "#ef4444", width: 2 } },
      ],
    };
  }

  if (spec.chart_type === "heatmap") {
    const labels = (p.labels as string[]) || [];
    const mat = (p.matrix as number[][]) || [];
    const data: [number, number, number][] = [];
    for (let i = 0; i < mat.length; i++) {
      for (let j = 0; j < mat[i].length; j++) {
        data.push([j, i, Number(mat[i][j].toFixed(3))]);
      }
    }
    return {
      ...base,
      grid: { left: 95, right: 64, top: 48, bottom: 56 },
      tooltip: {
        position: "top",
        formatter: (params: unknown) => {
          const d = (params as { data: [number, number, number] }).data;
          return `${escapeHtml(labels[d[1]] ?? "")} × ${escapeHtml(labels[d[0]] ?? "")}: <b>${d[2]}</b>`;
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
    return {
      ...base,
      xAxis: { type: "value", name: xName, nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", name: yName, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series,
    };
  }

  if (spec.chart_type === "dist_curve") {
    const x = (p.x as number[]) || [];
    const y = (p.y as number[]) || [];
    const mark = p.mark as number | undefined;
    const pts = x.map((xv, i) => [xv, y[i]]);
    return {
      ...base,
      tooltip: { trigger: "axis" },
      xAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      yAxis: { type: "value", axisLabel: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
      series: [
        {
          type: "line",
          smooth: true,
          showSymbol: false,
          data: pts,
          lineStyle: { color: "#2563eb", width: 2.5 },
          areaStyle: { color: "rgba(37, 99, 235, 0.18)" },
          markLine:
            mark !== undefined
              ? {
                  symbol: "none",
                  label: { formatter: `${mark.toFixed(2)}`, color: "#dc2626" },
                  lineStyle: { color: "#dc2626", type: "dashed", width: 2 },
                  data: [{ xAxis: mark }],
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
      xAxis: { type: "value", name: xName, nameLocation: "middle", nameGap: 26, axisLabel: { color: fg }, nameTextStyle: { color: fg }, splitLine: { lineStyle: { color: gridLine } } },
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
            return {
              type: "group",
              children: [
                { type: "line", shape: { x1: x, y1: yLo, x2: x, y2: yHi }, style: { stroke: "#2563eb", lineWidth: 2.5 } },
                { type: "line", shape: { x1: x - cap, y1: yLo, x2: x + cap, y2: yLo }, style: { stroke: "#2563eb", lineWidth: 2.5 } },
                { type: "line", shape: { x1: x - cap, y1: yHi, x2: x + cap, y2: yHi }, style: { stroke: "#2563eb", lineWidth: 2.5 } },
              ],
            };
          },
          data: errData,
        },
        { name: "Mean", type: "scatter", data: means, symbolSize: 10, itemStyle: { color: "#dc2626" } },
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

/**
 * Render any ChartSpec offscreen in clean light-mode print styling and return a PNG data URL.
 * Used when embedding charts directly into Word (.docx) and standalone HTML reports.
 */
export function renderChartToPngBase64(spec: ChartSpec): string | null {
  if (typeof document === "undefined") return null;
  const host = document.createElement("div");
  host.style.position = "fixed";
  host.style.left = "-99999px";
  host.style.top = "0";
  host.style.width = "840px";
  host.style.height = "460px";
  host.style.pointerEvents = "none";
  document.body.appendChild(host);
  let inst: echarts.ECharts | null = null;
  try {
    inst = echarts.init(host, undefined, { renderer: "canvas", width: 840, height: 460 });
    const opt = buildOption(spec, false);
    inst.setOption({
      ...opt,
      animation: false,
      backgroundColor: "#ffffff",
      toolbox: { show: false },
    });
    return inst.getDataURL({
      type: "png",
      pixelRatio: 2,
      backgroundColor: "#ffffff",
    });
  } catch {
    return null;
  } finally {
    inst?.dispose();
    host.remove();
  }
}

export function EChartBox({ spec, dark }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const inst = echarts.init(el);
    inst.setOption(buildOption(spec, dark));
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

  return <div ref={ref} className="chart-box" />;
}

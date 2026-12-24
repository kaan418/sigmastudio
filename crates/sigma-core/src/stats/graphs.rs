use crate::dataset::Dataset;
use crate::stats::{mean, round2, round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use statrs::distribution::{Continuous, ContinuousCDF, Normal, StudentsT};
use std::collections::BTreeMap;

pub fn standalone_graph(
    ds: &Dataset,
    graph_type: &str,
    x_col: &str,
    y_col: Option<&str>,
    grp_col: Option<&str>,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    match graph_type {
        "histogram" => {
            let vals = ds.numeric_values(x_col)?;
            if vals.len() < 3 {
                return Err("Histogram requires at least 3 numeric values.".into());
            }
            let m = mean(&vals);
            let sd = sample_var(&vals).sqrt();
            let norm = if sd > 1e-12 { Normal::new(m, sd).ok() } else { None };
            let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let bins = (vals.len() as f64).sqrt().ceil().clamp(6.0, 20.0) as usize;
            let step = if (max - min).abs() > 1e-12 { (max - min) / bins as f64 } else { 1.0 };
            let mut counts = vec![0usize; bins];
            for &v in &vals {
                let bi = (((v - min) / step).floor() as usize).min(bins - 1);
                counts[bi] += 1;
            }
            let labels: Vec<String> = {
                let digits = (1.0 - step.log10().floor()).clamp(1.0, 8.0) as usize;
                (0..bins).map(|i| format!("{:.digits$}", min + (i as f64 + 0.5) * step)).collect()
            };
            let curve: Vec<f64> = (0..bins)
                .map(|i| {
                    let cx = min + (i as f64 + 0.5) * step;
                    norm.as_ref().map(|d| round4(d.pdf(cx) * vals.len() as f64 * step)).unwrap_or(0.0)
                })
                .collect();
            Ok(AnalysisResult {
                title: format!("Histogram (+ Normal Curve) — {x_col}"),
                decision: format!("N = {}, Mean = {m:.4}, SD = {sd:.4}, Range = [{min:.2}, {max:.2}].", vals.len()),
                apa: None,
                reject_h0: None,
                decision_tone: None,
                tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("Histogram of {x_col} (Normal Overlay)"),
                    chart_type: "hist_normal".into(),
                    payload: serde_json::json!({ "labels": labels, "counts": counts, "curve": curve }),
                }],
                r_code: format!("hist(data[[\"{x_col}\"]], prob = TRUE, main = \"{x_col}\")"),
                spss_syntax: format!("GRAPH /HISTOGRAM(NORMAL)={x_col}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "boxplot" => {
            let mut groups_json = Vec::new();
            let mut summary_rows = Vec::new();
            if let Some(gc) = grp_col.filter(|s| !s.is_empty()) {
                for (lbl, sub) in ds.split_by_column(gc)? {
                    let vs = sub.numeric_values(x_col)?;
                    if !vs.is_empty() {
                        summary_rows.push(vec![
                            serde_json::json!(lbl),
                            serde_json::json!(vs.len()),
                            serde_json::json!(round4(mean(&vs))),
                            serde_json::json!(round4(crate::stats::median(&vs))),
                            serde_json::json!(round4(sample_var(&vs).sqrt())),
                        ]);
                        groups_json.push(serde_json::json!({ "name": lbl, "values": vs }));
                    }
                }
            } else {
                let vs = ds.numeric_values(x_col)?;
                if vs.is_empty() { return Err("No numeric data found.".into()); }
                summary_rows.push(vec![
                    serde_json::json!(x_col),
                    serde_json::json!(vs.len()),
                    serde_json::json!(round4(mean(&vs))),
                    serde_json::json!(round4(crate::stats::median(&vs))),
                    serde_json::json!(round4(sample_var(&vs).sqrt())),
                ]);
                groups_json.push(serde_json::json!({ "name": x_col, "values": vs }));
            }
            Ok(AnalysisResult {
                title: format!("Boxplot — {x_col}{}", grp_col.filter(|s| !s.is_empty()).map(|g| format!(" by {g}")).unwrap_or_default()),
                decision: format!("Displayed boxplot across {} group(s).", groups_json.len()),
                apa: None,
                reject_h0: None,
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "Boxplot Summary".into(),
                    headers: vec!["Group", "N", "Mean", "Median", "SD"].into_iter().map(String::from).collect(),
                    rows: summary_rows,
                }],
                charts: vec![ChartSpec {
                    title: format!("Boxplot of {x_col}"),
                    chart_type: "boxplot".into(),
                    payload: serde_json::json!({ "groups": groups_json }),
                }],
                r_code: match grp_col.filter(|s| !s.is_empty()) {
                    Some(gc) => format!("boxplot(data[[\"{x_col}\"]] ~ data[[\"{gc}\"]], xlab = \"{gc}\", ylab = \"{x_col}\")"),
                    None => format!("boxplot(data[[\"{x_col}\"]])"),
                },
                spss_syntax: format!("EXAMINE VARIABLES={x_col} /PLOT=BOXPLOT."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "scatter" => {
            let yc = y_col.filter(|s| !s.is_empty()).ok_or_else(|| "Select a Y variable for Scatter Plot.".to_string())?;
            let xi = ds.col_index(x_col).ok_or_else(|| format!("Column not found: {x_col}"))?;
            let yi = ds.col_index(yc).ok_or_else(|| format!("Column not found: {yc}"))?;
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            for r in 0..ds.n_rows {
                if let (Some(xv), Some(yv)) = (ds.valid_numeric_at(xi, r), ds.valid_numeric_at(yi, r)) {
                    xs.push(xv);
                    ys.push(yv);
                }
            }
            if xs.len() < 2 { return Err("Need at least 2 complete (X, Y) pairs.".into()); }
            let mx = mean(&xs);
            let my = mean(&ys);
            let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
            let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
            let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
            let intercept = my - slope * mx;
            let fitted: Vec<f64> = xs.iter().map(|x| intercept + slope * x).collect();
            Ok(AnalysisResult {
                title: format!("Scatter Plot — {yc} vs {x_col}"),
                decision: format!("N = {} pairs. Linear fit: {yc} = {intercept:.3} + {slope:.4}·{x_col}.", xs.len()),
                apa: None,
                reject_h0: None,
                decision_tone: None,
                tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("{yc} vs {x_col}"),
                    chart_type: "scatter_reg".into(),
                    payload: serde_json::json!({ "x": xs, "y": ys, "fitted": fitted, "x_name": x_col, "y_name": yc }),
                }],
                r_code: format!("plot(data[[\"{x_col}\"]], data[[\"{yc}\"]]); abline(lm(data[[\"{yc}\"]] ~ data[[\"{x_col}\"]]), col=\"red\")"),
                spss_syntax: format!("GRAPH /SCATTERPLOT(BIVAR)={x_col} WITH {yc}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "bar" => {
            if let Some(yc) = y_col.filter(|s| !s.is_empty()) {
                let mut labels = Vec::new();
                let mut means_v = Vec::new();
                for (lbl, sub) in ds.split_by_column(x_col)? {
                    let vs = sub.numeric_values(yc)?;
                    if !vs.is_empty() {
                        labels.push(lbl);
                        means_v.push(round4(mean(&vs)));
                    }
                }
                return Ok(AnalysisResult {
                    title: format!("Bar Chart — Mean of {yc} by {x_col}"),
                    decision: format!("Plotted group means of {yc} across {} categories of {x_col}.", labels.len()),
                    apa: None, reject_h0: None, decision_tone: None, tables: vec![],
                    charts: vec![ChartSpec {
                        title: format!("Mean {yc} by {x_col}"),
                        chart_type: "bar".into(),
                        payload: serde_json::json!({ "labels": labels, "values": means_v }),
                    }],
                    r_code: format!("barplot(tapply(data[[\"{yc}\"]], data[[\"{x_col}\"]], mean, na.rm=TRUE))"),
                    spss_syntax: format!("GRAPH /BAR(SIMPLE)=MEAN({yc}) BY {x_col}."),
                    save_columns: None,
                    guards: Vec::new(), sample_note: None });
            }
            let vals = ds.labeled_values(x_col)?;
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for v in vals.into_iter().flatten() {
                *counts.entry(v).or_insert(0) += 1;
            }
            let labels = crate::dataset::sorted_levels(counts.keys().cloned());
            let cv: Vec<usize> = labels.iter().map(|l| counts[l]).collect();
            Ok(AnalysisResult {
                title: format!("Bar Chart — {x_col}"),
                decision: format!("Plotted frequency counts across {} categories of {x_col}.", labels.len()),
                apa: None, reject_h0: None, decision_tone: None, tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("Counts of {x_col}"),
                    chart_type: "bar".into(),
                    payload: serde_json::json!({ "labels": labels, "values": cv }),
                }],
                r_code: format!("barplot(table(data[[\"{x_col}\"]]))"),
                spss_syntax: format!("GRAPH /BAR(SIMPLE)=COUNT BY {x_col}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "interval_plot" => {
            let gc = grp_col.filter(|s| !s.is_empty()).ok_or_else(|| "Select a Grouping Variable for Interval Plot.".to_string())?;
            let pct = crate::stats::ci_level(alpha);
            let mut labels = Vec::new();
            let mut means_v = Vec::new();
            let mut lowers = Vec::new();
            let mut uppers = Vec::new();
            let mut rows = Vec::new();
            let mut lone = Vec::new();

            for (lbl, sub) in ds.split_by_column(gc)? {
                let vs = sub.numeric_values(x_col)?;
                if vs.len() < 2 {
                    if !vs.is_empty() { lone.push(lbl); }
                    continue;
                }
                let n = vs.len();
                let m = mean(&vs);
                let sd = sample_var(&vs).sqrt();
                let se = sd / (n as f64).sqrt();
                let tc = StudentsT::new(0.0, 1.0, (n - 1) as f64)
                    .map_err(|e| e.to_string())?
                    .inverse_cdf(1.0 - alpha / 2.0);
                let lo = m - tc * se;
                let hi = m + tc * se;
                labels.push(lbl.clone());
                means_v.push(round4(m));
                lowers.push(round4(lo));
                uppers.push(round4(hi));
                rows.push(vec![
                    serde_json::json!(lbl),
                    serde_json::json!(n),
                    serde_json::json!(round4(m)),
                    serde_json::json!(round4(sd)),
                    serde_json::json!(round4(lo)),
                    serde_json::json!(round4(hi)),
                ]);
            }
            if labels.is_empty() { return Err("Need groups with at least 2 numeric values.".into()); }
            let left_out = if lone.is_empty() {
                String::new()
            } else {
                format!(" Not shown, because one value gives no interval: {}.", lone.join(", "))
            };
            Ok(AnalysisResult {
                title: format!("Interval Plot ({pct}% CI) — {x_col} by {gc}"),
                decision: format!("Computed {pct}% confidence intervals for group means of {x_col} across {} groups.{left_out}", labels.len()),
                apa: None, reject_h0: None, decision_tone: None,
                tables: vec![StatTable {
                    caption: format!("Group Means & {pct}% Confidence Intervals"),
                    headers: vec!["Group".into(), "N".into(), "Mean".into(), "SD".into(), format!("{pct}% CI Lower"), format!("{pct}% CI Upper")],
                    rows,
                }],
                charts: vec![ChartSpec {
                    title: format!("Interval Plot: {x_col} ({pct}% CI for the Mean)"),
                    chart_type: "interval_plot".into(),
                    payload: serde_json::json!({ "labels": labels, "means": means_v, "lowers": lowers, "uppers": uppers }),
                }],
                r_code: format!("# {pct}% CI Interval plot for {x_col} by {gc}"),
                spss_syntax: format!("GRAPH /ERRORBAR(CI {pct})={x_col} BY {gc}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "dotplot" => {
            let mut vals = ds.numeric_values(x_col)?;
            if vals.is_empty() { return Err("No numeric data found.".into()); }
            vals.sort_by(|a, b| a.total_cmp(b));
            let min = vals[0];
            let max = vals[vals.len() - 1];
            let bins = 24usize;
            let step = if (max - min).abs() > 1e-12 { (max - min) / bins as f64 } else { 1.0 };
            let mut bin_cnt = vec![0usize; bins];
            let mut pts: Vec<[f64; 2]> = Vec::with_capacity(vals.len());
            for v in &vals {
                let bi = (((v - min) / step).floor() as usize).min(bins - 1);
                bin_cnt[bi] += 1;
                pts.push([round4(min + (bi as f64 + 0.5) * step), bin_cnt[bi] as f64]);
            }
            Ok(AnalysisResult {
                title: format!("Dotplot — {x_col}"),
                decision: format!("Stacked dotplot for N = {} observations of {x_col}.", vals.len()),
                apa: None, reject_h0: None, decision_tone: None, tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("Dotplot of {x_col}"),
                    chart_type: "dotplot".into(),
                    payload: serde_json::json!({ "points": pts, "x_name": x_col }),
                }],
                r_code: format!("stripchart(data[[\"{x_col}\"]], method = \"stack\", pch = 19)"),
                spss_syntax: format!("GGRAPH /GRAPHDATASET NAME=\"g\" VARIABLES={x_col}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "pareto" => {
            let vals = ds.labeled_values(x_col)?;
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for v in vals.into_iter().flatten() {
                *counts.entry(v).or_insert(0) += 1;
            }
            if counts.is_empty() { return Err("No categorical data found for Pareto chart.".into()); }
            let mut pairs: Vec<(String, usize)> = counts.into_iter().collect();
            pairs.sort_by_key(|a| std::cmp::Reverse(a.1));
            let total: f64 = pairs.iter().map(|p| p.1 as f64).sum();
            let mut labels = Vec::new();
            let mut cnts = Vec::new();
            let mut cum_pct = Vec::new();
            let mut rows = Vec::new();
            let mut running = 0.0;
            for (k, c) in pairs {
                running += c as f64;
                let pct = c as f64 / total * 100.0;
                let cp = running / total * 100.0;
                labels.push(k.clone());
                cnts.push(c);
                cum_pct.push(round2(cp));
                rows.push(vec![serde_json::json!(k), serde_json::json!(c), serde_json::json!(round2(pct)), serde_json::json!(round2(cp))]);
            }
            Ok(AnalysisResult {
                title: format!("Pareto Chart (80/20) — {x_col}"),
                decision: format!("Sorted {} categories by descending frequency (Total N = {}).", labels.len(), total as usize),
                apa: None, reject_h0: None, decision_tone: None,
                tables: vec![StatTable {
                    caption: "Pareto Frequency Table".into(),
                    headers: vec!["Category", "Count", "Percent (%)", "Cumulative (%)"].into_iter().map(String::from).collect(),
                    rows,
                }],
                charts: vec![ChartSpec {
                    title: format!("Pareto Chart of {x_col}"),
                    chart_type: "pareto".into(),
                    payload: serde_json::json!({ "labels": labels, "counts": cnts, "cum_pct": cum_pct }),
                }],
                r_code: format!("qcc::pareto.chart(table(data[[\"{x_col}\"]]))"),
                spss_syntax: format!("GRAPH /PARETO={x_col}."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "pp_plot" => {
            let mut vals = ds.numeric_values(x_col)?;
            let n = vals.len();
            if n < 4 { return Err("P-P Plot requires at least 4 numeric values.".into()); }
            vals.sort_by(|a, b| a.total_cmp(b));
            let m = mean(&vals);
            let sd = sample_var(&vals).sqrt();
            if sd <= 1e-12 { return Err("Variable has zero variance.".into()); }
            let norm = Normal::new(m, sd).map_err(|e| e.to_string())?;
            let obs_p: Vec<f64> = (1..=n).map(|i| round4((i as f64 - 0.5) / n as f64)).collect();
            let exp_p: Vec<f64> = vals.iter().map(|&v| round4(norm.cdf(v))).collect();
            Ok(AnalysisResult {
                title: format!("Normal P-P Plot — {x_col}"),
                decision: format!("Compared observed cumulative probabilities against Normal(μ={m:.2}, σ={sd:.2}) for N={n}."),
                apa: None, reject_h0: None, decision_tone: None, tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("Normal P-P Plot of {x_col}"),
                    chart_type: "qq".into(),
                    payload: serde_json::json!({ "x": obs_p, "y": exp_p, "line": obs_p, "x_name": "Observed Cumulative Probability", "y_name": "Expected Cumulative Probability" }),
                }],
                r_code: format!("# Normal P-P Plot for {x_col}"),
                spss_syntax: format!("PPLOT /VARIABLES={x_col} /TYPE=P-P /DIST=NORMAL."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "qq_plot" => {
            let mut vals = ds.numeric_values(x_col)?;
            let n = vals.len();
            if n < 4 { return Err("Q-Q Plot requires at least 4 numeric values.".into()); }
            vals.sort_by(|a, b| a.total_cmp(b));
            let m = mean(&vals);
            let sd = sample_var(&vals).sqrt();
            let stdn = Normal::standard();
            let qq_x: Vec<f64> = (1..=n).map(|i| round4(stdn.inverse_cdf((i as f64 - 0.375) / (n as f64 + 0.25)))).collect();
            let qq_line: Vec<f64> = qq_x.iter().map(|&z| round4(m + sd * z)).collect();
            Ok(AnalysisResult {
                title: format!("Normal Q-Q Plot — {x_col}"),
                decision: format!("Compared observed quantiles against theoretical Normal quantiles for N={n}."),
                apa: None, reject_h0: None, decision_tone: None, tables: vec![],
                charts: vec![ChartSpec {
                    title: format!("Normal Q-Q Plot of {x_col}"),
                    chart_type: "qq".into(),
                    payload: serde_json::json!({ "x": qq_x, "y": vals, "line": qq_line }),
                }],
                r_code: format!("qqnorm(data[[\"{x_col}\"]]); qqline(data[[\"{x_col}\"]], col = \"red\")"),
                spss_syntax: format!("PPLOT /VARIABLES={x_col} /TYPE=Q-Q /DIST=NORMAL."),
                save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        other => Err(format!("Unsupported graph type: {other}")),
    }
}

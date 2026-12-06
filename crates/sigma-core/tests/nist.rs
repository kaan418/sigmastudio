//! Official NIST Statistical Reference Datasets (StRD) Certification Suite.
//!
//! Reads the verbatim public-domain ASCII `.dat` files published by NIST/ITL
//! (<https://www.itl.nist.gov/div898/strd/>) from `tests/nist_data/` and checks
//! `sigma-core`'s full-precision numerical engines against NIST's 15-digit
//! certified values (computed with 500-digit multiple-precision arithmetic).

use sigma_core::stats::{mean_f64, ols_fit_core, one_way_anova_core, sample_sd_f64};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn nist_path(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("nist_data")
        .join(file)
}

fn read_data_lines(file: &str) -> Vec<String> {
    let raw = std::fs::read_to_string(nist_path(file))
        .unwrap_or_else(|e| panic!("failed to read NIST file {file}: {e}"));
    // In official NIST StRD ASCII files, the data section begins at line 61 (after "Data:" on line 60).
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with("Data:") && l.len() > 5 && !l.contains("Response") && !l.contains("1 Factor") && !l.contains("Values"))
        .map(|i| i + 1)
        .unwrap_or(60);
    lines[start..]
        .iter()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn assert_rel_close(got: f64, certified: f64, rel_tol: f64, label: &str) {
    let scale = certified.abs().max(1.0);
    let err = (got - certified).abs() / scale;
    assert!(
        err <= rel_tol,
        "NIST {label}: got={got:.15e}, certified={certified:.15e}, rel_err={err:.3e} > tol={rel_tol:.1e}"
    );
}

fn load_univariate(file: &str) -> Vec<f64> {
    let raw = std::fs::read_to_string(nist_path(file)).expect("read univ");
    let lines: Vec<&str> = raw.lines().collect();
    // NIST univariate .dat files put data starting on line 61 (0-indexed 60)
    lines[60..]
        .iter()
        .filter_map(|l| l.trim().parse::<f64>().ok())
        .collect()
}

#[test]
fn nist_univariate_numacc1_to_numacc4() {
    // NumAcc1 (Lower — 3 obs around 1e7)
    let x1 = load_univariate("NumAcc1.dat");
    assert_eq!(x1.len(), 3);
    assert_rel_close(mean_f64(&x1), 10_000_002.0, 1e-14, "NumAcc1.mean");
    assert_rel_close(sample_sd_f64(&x1), 1.0, 1e-12, "NumAcc1.sd");

    // NumAcc2 (Average — 1001 obs around 1.2)
    let x2 = load_univariate("NumAcc2.dat");
    assert_eq!(x2.len(), 1001);
    assert_rel_close(mean_f64(&x2), 1.2, 1e-14, "NumAcc2.mean");
    assert_rel_close(sample_sd_f64(&x2), 0.1, 1e-12, "NumAcc2.sd");

    // NumAcc3 (Average — 1001 obs around 1,000,000.2)
    let x3 = load_univariate("NumAcc3.dat");
    assert_eq!(x3.len(), 1001);
    assert_rel_close(mean_f64(&x3), 1_000_000.2, 1e-14, "NumAcc3.mean");
    assert_rel_close(sample_sd_f64(&x3), 0.1, 1e-9, "NumAcc3.sd");

    // NumAcc4 (Higher — 1001 obs around 10,000,000.2; classic cancellation torture test)
    let x4 = load_univariate("NumAcc4.dat");
    assert_eq!(x4.len(), 1001);
    assert_rel_close(mean_f64(&x4), 10_000_000.2, 1e-14, "NumAcc4.mean");
    assert_rel_close(sample_sd_f64(&x4), 0.1, 1e-8, "NumAcc4.sd");
}

fn load_anova_groups(file: &str) -> Vec<Vec<f64>> {
    let mut map: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for line in read_data_lines(file) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            if let Ok(v) = parts[1].parse::<f64>() {
                map.entry(parts[0].to_string()).or_default().push(v);
            }
        }
    }
    map.into_values().collect()
}

#[test]
fn nist_anova_sirstv_and_atmwtag() {
    // SiRstv (Lower — 5 instruments x 5 reps = 25 obs, 3 constant leading digits)
    let g_si = load_anova_groups("SiRstv.dat");
    assert_eq!(g_si.len(), 5);
    let si = one_way_anova_core(&g_si).expect("SiRstv ANOVA");
    assert_eq!(si.df_between, 4);
    assert_eq!(si.df_within, 20);
    assert_rel_close(si.ss_between, 5.11462616000000e-02, 1e-10, "SiRstv.SS_between");
    assert_rel_close(si.ss_within, 2.16636560000000e-01, 1e-10, "SiRstv.SS_within");
    assert_rel_close(si.f_stat, 1.18046237440255e+00, 1e-10, "SiRstv.F");
    assert_rel_close(si.r_squared, 1.90999039051129e-01, 1e-10, "SiRstv.R2");
    assert_rel_close(si.residual_sd, 1.04076068334656e-01, 1e-10, "SiRstv.ResSD");

    // AtmWtAg (Average — 2 instruments x 24 reps = 48 obs, 7 constant leading digits: 107.8681xxx)
    let g_ag = load_anova_groups("AtmWtAg.dat");
    assert_eq!(g_ag.len(), 2);
    let ag = one_way_anova_core(&g_ag).expect("AtmWtAg ANOVA");
    assert_eq!(ag.df_between, 1);
    assert_eq!(ag.df_within, 46);
    assert_rel_close(ag.f_stat, 1.59467335677930e+01, 1e-7, "AtmWtAg.F");
    assert_rel_close(ag.r_squared, 2.57426544538321e-01, 1e-7, "AtmWtAg.R2");
    assert_rel_close(ag.residual_sd, 1.51048314446410e-05, 1e-7, "AtmWtAg.ResSD");
}

#[test]
fn nist_ols_norris() {
    // Norris (Lower — 36 obs, simple linear regression: y = B0 + B1*x)
    let mut ys = Vec::new();
    let mut xs = Vec::new();
    for line in read_data_lines("Norris.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 2 {
            ys.push(p[0]);
            xs.push(p[1]);
        }
    }
    assert_eq!(ys.len(), 36);
    let fit = ols_fit_core(&ys, &[xs]).expect("Norris OLS");
    assert_rel_close(fit.beta[0], -0.262323073774029, 1e-10, "Norris.B0");
    assert_rel_close(fit.beta[1], 1.00211681802045, 1e-11, "Norris.B1");
    assert_rel_close(fit.std_errors[0], 0.232818234301152, 1e-10, "Norris.SE0");
    assert_rel_close(fit.std_errors[1], 0.429796848199937e-03, 1e-10, "Norris.SE1");
    assert_rel_close(fit.residual_sd, 0.884796396144373, 1e-10, "Norris.ResSD");
    assert_rel_close(fit.r_squared, 0.999993745883712, 1e-12, "Norris.R2");
    assert_rel_close(fit.f_stat, 5436385.54079785, 1e-10, "Norris.F");
}

#[test]
fn nist_ols_pontius_quadratic() {
    // Pontius (Lower — 40 obs, quadratic regression: y = B0 + B1*x + B2*x^2, x up to 3e6)
    let mut ys = Vec::new();
    let mut x1 = Vec::new();
    let mut x2 = Vec::new();
    for line in read_data_lines("Pontius.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 2 {
            ys.push(p[0]);
            x1.push(p[1]);
            x2.push(p[1] * p[1]);
        }
    }
    assert_eq!(ys.len(), 40);
    let fit = ols_fit_core(&ys, &[x1, x2]).expect("Pontius OLS");
    assert_rel_close(fit.beta[0], 0.673565789473684e-03, 1e-9, "Pontius.B0");
    assert_rel_close(fit.beta[1], 0.732059160401003e-06, 1e-10, "Pontius.B1");
    assert_rel_close(fit.beta[2], -0.316081871345029e-14, 1e-10, "Pontius.B2");
    assert_rel_close(fit.residual_sd, 0.205177424076185e-03, 1e-9, "Pontius.ResSD");
    assert_rel_close(fit.r_squared, 0.999999900178537, 1e-12, "Pontius.R2");
    assert_rel_close(fit.f_stat, 185330865.995752, 1e-9, "Pontius.F");
}

#[test]
fn nist_ols_longley_high_collinearity() {
    // Longley (Higher — 16 obs, 6 highly collinear US macroeconomic predictors)
    let mut ys = Vec::new();
    let mut x_cols: Vec<Vec<f64>> = vec![Vec::new(); 6];
    for line in read_data_lines("Longley.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 7 {
            ys.push(p[0]);
            for j in 0..6 {
                x_cols[j].push(p[j + 1]);
            }
        }
    }
    assert_eq!(ys.len(), 16);
    let fit = ols_fit_core(&ys, &x_cols).expect("Longley OLS");

    let cert_b = [
        -3482258.63459582,
        15.0618722713733,
        -0.358191792925910e-01,
        -2.02022980381683,
        -1.03322686717359,
        -0.511041056535807e-01,
        1829.15146461355,
    ];
    let cert_se = [
        890420.383607373,
        84.9149257747669,
        0.334910077722432e-01,
        0.488399681651699,
        0.214274163161675,
        0.226073200069370,
        455.478499142212,
    ];
    for j in 0..7 {
        assert_rel_close(fit.beta[j], cert_b[j], 1e-8, &format!("Longley.B{j}"));
        assert_rel_close(fit.std_errors[j], cert_se[j], 1e-8, &format!("Longley.SE{j}"));
    }
    assert_rel_close(fit.residual_sd, 304.854073561965, 1e-9, "Longley.ResSD");
    assert_rel_close(fit.r_squared, 0.995479004577296, 1e-11, "Longley.R2");
    assert_rel_close(fit.f_stat, 330.285339234588, 1e-9, "Longley.F");
}

#[test]
fn nist_ols_wampler1_degree5_polynomial() {
    // Wampler1 (Higher — 21 obs, exact degree-5 polynomial: y = 1 + x + x^2 + x^3 + x^4 + x^5)
    let mut ys = Vec::new();
    let mut x_cols: Vec<Vec<f64>> = vec![Vec::new(); 5];
    for line in read_data_lines("Wampler1.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 2 {
            ys.push(p[0]);
            let x = p[1];
            for d in 1..=5 {
                x_cols[d - 1].push(x.powi(d as i32));
            }
        }
    }
    assert_eq!(ys.len(), 21);
    let fit = ols_fit_core(&ys, &x_cols).expect("Wampler1 OLS");
    for (j, &b) in fit.beta.iter().enumerate().take(6) {
        assert_rel_close(b, 1.0, 1e-6, &format!("Wampler1.B{j}"));
    }
    assert_rel_close(fit.r_squared, 1.0, 1e-12, "Wampler1.R2");
    assert!(fit.residual_sd < 1e-6, "Wampler1.ResSD expected ~0, got {}", fit.residual_sd);
}

#[test]
fn nist_print_live_benchmark_rows() {
    let x4 = load_univariate("NumAcc4.dat");
    let g_ag = load_anova_groups("AtmWtAg.dat");
    let ag = one_way_anova_core(&g_ag).expect("AtmWtAg");

    let mut ys_l = Vec::new();
    let mut xs_l: Vec<Vec<f64>> = vec![Vec::new(); 6];
    for line in read_data_lines("Longley.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 7 {
            ys_l.push(p[0]);
            for j in 0..6 { xs_l[j].push(p[j + 1]); }
        }
    }
    let longley = ols_fit_core(&ys_l, &xs_l).expect("Longley");

    let mut ys_n = Vec::new();
    let mut xs_n = Vec::new();
    for line in read_data_lines("Norris.dat") {
        let p: Vec<f64> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        if p.len() >= 2 { ys_n.push(p[0]); xs_n.push(p[1]); }
    }
    let norris = ols_fit_core(&ys_n, &[xs_n]).expect("Norris");

    println!("BENCH|NumAcc4.mean|{:.10}|10000000.2000000000", mean_f64(&x4));
    println!("BENCH|NumAcc4.sd|{:.10}|0.1000000000", sample_sd_f64(&x4));
    println!("BENCH|AtmWtAg.F|{:.10}|15.9467335678", ag.f_stat);
    println!("BENCH|Norris.B1|{:.10}|1.0021168180", norris.beta[1]);
    println!("BENCH|Longley.B0|{:.6}|-3482258.634596", longley.beta[0]);
    println!("BENCH|Longley.B6|{:.8}|1829.15146461", longley.beta[6]);
    println!("BENCH|Longley.R2|{:.10}|0.9954790046", longley.r_squared);
    println!("BENCH|Longley.F|{:.8}|330.28533923", longley.f_stat);
}

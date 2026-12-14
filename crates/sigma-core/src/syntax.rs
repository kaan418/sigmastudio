use crate::dataset::Dataset;
use crate::pipeline::{ActiveFilter, AnalysisRequest, TransformRequest};
use crate::recipe::{execute_recipe, RecipeRunResult, RecipeStep, SigmaRecipe, RECIPE_FORMAT};

pub const MAX_SYNTAX_BYTES: usize = 512 * 1024;
pub const MAX_SYNTAX_STEPS: usize = 200;

fn tokenize_line(line: &str, line_no: usize) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quote: Option<char> = None;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if let Some(q) = in_quote {
            if c == q {
                in_quote = None;
                tokens.push(std::mem::take(&mut cur));
            } else if c == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                } else {
                    return Err(format!("Line {line_no}: trailing backslash in quoted token."));
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' || c == '\'' {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
            in_quote = Some(c);
        } else if c.is_whitespace() || c == ',' {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if in_quote.is_some() {
        return Err(format!("Line {line_no}: unterminated string quote."));
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    Ok(tokens)
}

fn split_statements(script: &str) -> Vec<(usize, String)> {
    let mut stmts = Vec::new();
    for (idx, raw_line) in script.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("//")
            || trimmed.starts_with('*')
        {
            continue;
        }
        // Split on semicolons outside quotes
        let mut cur = String::new();
        let mut in_q: Option<char> = None;
        for c in trimmed.chars() {
            if let Some(q) = in_q {
                cur.push(c);
                if c == q {
                    in_q = None;
                }
            } else if c == '"' || c == '\'' {
                in_q = Some(c);
                cur.push(c);
            } else if c == ';' {
                let s = cur.trim().to_string();
                if !s.is_empty() {
                    stmts.push((line_no, s));
                }
                cur.clear();
            } else {
                cur.push(c);
            }
        }
        let tail = cur.trim().to_string();
        if !tail.is_empty() {
            stmts.push((line_no, tail));
        }
    }
    stmts
}

fn find_kw(tokens: &[String], kw: &str) -> Option<usize> {
    tokens.iter().position(|t| t.eq_ignore_ascii_case(kw))
}

fn parse_kv_opt(tok: &str, key: &str) -> Option<String> {
    let t = tok.strip_prefix('/').unwrap_or(tok);
    let prefix = format!("{key}=");
    if t.len() > prefix.len()
        && t.get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(&prefix))
    {
        t.get(prefix.len()..).map(str::to_string)
    } else {
        None
    }
}

fn require_cols(cols: &[String], line_no: usize, cmd: &str, min_n: usize) -> Result<(), String> {
    if cols.len() < min_n {
        return Err(format!(
            "Line {line_no} ({cmd}): expected at least {min_n} variable(s), got {}.",
            cols.len()
        ));
    }
    Ok(())
}

/// Parse a SigmaStudio Mini-Syntax script into a sequence of reproducible `RecipeStep`s.
pub fn parse_syntax_script(script: &str) -> Result<Vec<RecipeStep>, String> {
    if script.len() > MAX_SYNTAX_BYTES {
        return Err(format!(
            "Syntax script ({} bytes) exceeds the {MAX_SYNTAX_BYTES}-byte limit.",
            script.len()
        ));
    }
    let stmts = split_statements(script);
    if stmts.is_empty() {
        return Err("Script contains no executable statements.".into());
    }
    if stmts.len() > MAX_SYNTAX_STEPS {
        return Err(format!(
            "Script has {} statements, exceeding the {MAX_SYNTAX_STEPS}-statement limit.",
            stmts.len()
        ));
    }

    let mut steps = Vec::with_capacity(stmts.len());
    for (line_no, stmt) in stmts {
        let tokens = tokenize_line(&stmt, line_no)?;
        if tokens.is_empty() {
            continue;
        }
        let cmd = tokens[0].to_ascii_uppercase();
        let args = &tokens[1..];

        match cmd.as_str() {
            "COMPUTE" => {
                let Some(eq_pos) = stmt.find('=') else {
                    return Err(format!(
                        "Line {line_no} (COMPUTE): expected `COMPUTE target = expression`."
                    ));
                };
                let lhs = stmt[..eq_pos].trim();
                let lhs_tokens = tokenize_line(lhs, line_no)?;
                if lhs_tokens.len() != 2 {
                    return Err(format!(
                        "Line {line_no} (COMPUTE): expected a single target variable name before `=`."
                    ));
                }
                let target_name = lhs_tokens[1].clone();
                let formula = stmt[eq_pos + 1..].trim().to_string();
                if formula.is_empty() {
                    return Err(format!("Line {line_no} (COMPUTE): formula after `=` cannot be empty."));
                }
                steps.push(RecipeStep::Transform {
                    label: format!("Compute {target_name} = {formula}"),
                    request: TransformRequest::Compute {
                        target_name,
                        formula,
                    },
                });
            }
            "FILTER" => {
                if args.len() == 1 && args[0].eq_ignore_ascii_case("CLEAR") {
                    steps.push(RecipeStep::ClearFilter);
                } else if args.len() >= 2 {
                    let col_name = args[0].clone();
                    let operator = args[1].clone();
                    let value = if args.len() > 2 {
                        args[2..].join(" ")
                    } else {
                        String::new()
                    };
                    steps.push(RecipeStep::SetFilter {
                        col_name,
                        operator,
                        value,
                    });
                } else {
                    return Err(format!(
                        "Line {line_no} (FILTER): expected `FILTER col op value` or `FILTER CLEAR`."
                    ));
                }
            }
            "SPLIT" => {
                if args.len() == 1
                    && (args[0].eq_ignore_ascii_case("CLEAR")
                        || args[0].eq_ignore_ascii_case("OFF"))
                {
                    steps.push(RecipeStep::SetSplit { col_name: None });
                } else if args.len() == 1 {
                    steps.push(RecipeStep::SetSplit {
                        col_name: Some(args[0].clone()),
                    });
                } else {
                    return Err(format!(
                        "Line {line_no} (SPLIT): expected `SPLIT col` or `SPLIT CLEAR` / `SPLIT OFF`."
                    ));
                }
            }
            "SORT" => {
                if args.is_empty() {
                    return Err(format!("Line {line_no} (SORT): specify a column name."));
                }
                let ascending = !args.get(1).is_some_and(|s| s.eq_ignore_ascii_case("DESC"));
                steps.push(RecipeStep::Transform {
                    label: format!("Sort by {} ({})", args[0], if ascending { "ASC" } else { "DESC" }),
                    request: TransformRequest::Sort {
                        col_name: args[0].clone(),
                        ascending,
                    },
                });
            }
            "STANDARDIZE" => {
                let cols = args.to_vec();
                require_cols(&cols, line_no, "STANDARDIZE", 1)?;
                steps.push(RecipeStep::Transform {
                    label: format!("Standardize {}", cols.join(", ")),
                    request: TransformRequest::Standardize { columns: cols },
                });
            }
            "LN" | "SQRT" => {
                let cols = args.to_vec();
                require_cols(&cols, line_no, &cmd, 1)?;
                let op = if cmd == "LN" { "ln" } else { "sqrt" }.to_string();
                steps.push(RecipeStep::Transform {
                    label: format!("{cmd} {}", cols.join(", ")),
                    request: TransformRequest::MathTransform { columns: cols, op },
                });
            }
            "RANK" => {
                let cols = args.to_vec();
                require_cols(&cols, line_no, "RANK", 1)?;
                steps.push(RecipeStep::Transform {
                    label: format!("Rank {}", cols.join(", ")),
                    request: TransformRequest::RankCases { columns: cols },
                });
            }
            "IMPUTE" => {
                let mut strategy_opt: Option<String> = None;
                let mut cols: Vec<String> = Vec::new();
                for tok in args {
                    if let Some(v) = parse_kv_opt(tok, "STRATEGY") {
                        strategy_opt = Some(v);
                    } else {
                        cols.push(tok.clone());
                    }
                }
                let (strat_raw, cols) = if let Some(s) = strategy_opt {
                    if cols.is_empty() {
                        return Err(format!(
                            "Line {line_no} (IMPUTE): expected `IMPUTE col1 ... /STRATEGY=<mean|median|zero>`."
                        ));
                    }
                    (s.to_ascii_lowercase(), cols)
                } else {
                    if args.len() < 2 {
                        return Err(format!(
                            "Line {line_no} (IMPUTE): expected `IMPUTE <mean|median|zero> col1 ...` or `IMPUTE col1 ... /STRATEGY=<mean|median|zero>`."
                        ));
                    }
                    (args[0].to_ascii_lowercase(), args[1..].to_vec())
                };
                let (strategy, constant) = match strat_raw.as_str() {
                    "mean" | "median" => (strat_raw, None),
                    "zero" => ("constant".to_string(), Some(0.0)),
                    _ => {
                        return Err(format!(
                            "Line {line_no} (IMPUTE): strategy must be mean, median, or zero."
                        ));
                    }
                };
                steps.push(RecipeStep::Transform {
                    label: format!("Impute ({strategy}) {}", cols.join(", ")),
                    request: TransformRequest::Impute {
                        columns: cols,
                        strategy,
                        constant,
                    },
                });
            }
            "OUTLIERS" => {
                if args.len() < 3 {
                    return Err(format!(
                        "Line {line_no} (OUTLIERS): expected `OUTLIERS <iqr|zscore|mad> <flag|remove|missing|winsorize> col1 ...`."
                    ));
                }
                let method = args[0].to_ascii_lowercase();
                let action_in = args[1].to_ascii_lowercase();
                let action = match action_in.as_str() {
                    "remove" | "filter_remove" => "filter_remove".to_string(),
                    "missing" | "set_missing" => "set_missing".to_string(),
                    "flag" | "winsorize" => action_in,
                    _ => {
                        return Err(format!(
                            "Line {line_no} (OUTLIERS): action must be flag, remove, missing, or winsorize."
                        ));
                    }
                };
                let mut threshold = if method == "iqr" { 1.5 } else { 3.0 };
                let mut cols = Vec::new();
                for tok in &args[2..] {
                    if let Some(v) = parse_kv_opt(tok, "THRESHOLD") {
                        threshold = v.parse::<f64>().map_err(|_| {
                            format!("Line {line_no} (OUTLIERS): invalid THRESHOLD value '{v}'.")
                        })?;
                    } else {
                        cols.push(tok.clone());
                    }
                }
                require_cols(&cols, line_no, "OUTLIERS", 1)?;
                steps.push(RecipeStep::Transform {
                    label: format!("Outliers ({method}/{action}) {}", cols.join(", ")),
                    request: TransformRequest::Outliers {
                        columns: cols,
                        method,
                        threshold,
                        action,
                    },
                });
            }
            "CLEANTEXT" => {
                let cols = args.to_vec();
                require_cols(&cols, line_no, "CLEANTEXT", 1)?;
                steps.push(RecipeStep::Transform {
                    label: format!("CleanText {}", cols.join(", ")),
                    request: TransformRequest::CleanText {
                        columns: cols,
                        trim: true,
                        collapse_spaces: true,
                        case_mode: "none".to_string(),
                    },
                });
            }
            "DEDUPLICATE" => {
                steps.push(RecipeStep::Transform {
                    label: "Remove Duplicate Rows".to_string(),
                    request: TransformRequest::RemoveDuplicates {
                        columns: args.to_vec(),
                    },
                });
            }
            "CLEANEMPTY" => {
                steps.push(RecipeStep::Transform {
                    label: "Clean Empty Rows".to_string(),
                    request: TransformRequest::CleanEmptyRows,
                });
            }
            "DESCRIPTIVES" => {
                let (cols, grp_col) = if let Some(bi) = find_kw(args, "BY") {
                    if bi + 1 >= args.len() {
                        return Err(format!("Line {line_no} (DESCRIPTIVES): missing group column after BY."));
                    }
                    (args[..bi].to_vec(), Some(args[bi + 1].clone()))
                } else {
                    (args.to_vec(), None)
                };
                require_cols(&cols, line_no, "DESCRIPTIVES", 1)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("Descriptives — {}", cols.join(", ")),
                    request: AnalysisRequest::Descriptives {
                        columns: cols,
                        grp_col,
                        metrics: None,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "FREQUENCIES" => {
                let cols = args.to_vec();
                require_cols(&cols, line_no, "FREQUENCIES", 1)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("Frequencies — {}", cols.join(", ")),
                    request: AnalysisRequest::Frequencies {
                        columns: cols,
                        chart_type: "bar".to_string(),
                        display_tables: true,
                        stats: None,
                        grp_col: None,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "NORMALITY" => {
                require_cols(args, line_no, "NORMALITY", 1)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("Normality — {}", args[0]),
                    request: AnalysisRequest::Normality {
                        column: args[0].clone(),
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "TTEST" => {
                if let Some(bi) = find_kw(args, "BY") {
                    if bi != 1 || bi + 1 >= args.len() {
                        return Err(format!(
                            "Line {line_no} (TTEST): expected `TTEST val_col BY grp_col [G1=a G2=b]`."
                        ));
                    }
                    let val_col = args[0].clone();
                    let grp_col = args[bi + 1].clone();
                    let mut g1 = String::new();
                    let mut g2 = String::new();
                    for tok in &args[bi + 2..] {
                        if let Some(v) = parse_kv_opt(tok, "G1") {
                            g1 = v;
                        } else if let Some(v) = parse_kv_opt(tok, "G2") {
                            g2 = v;
                        }
                    }
                    steps.push(RecipeStep::Analysis {
                        label: format!("Independent t-Test — {val_col} by {grp_col}"),
                        request: AnalysisRequest::TwoSampleT {
                            val_col,
                            grp_col,
                            g1,
                            g2,
                            alternative: "two-sided".to_string(),
                            alpha: 0.05,
                            assume_equal_var: false,
                        },
                        chart_styles: Vec::new(),
                    });
                } else if args.len() >= 2 {
                    let col = args[0].clone();
                    let mu_str = parse_kv_opt(&args[1], "MU").unwrap_or_else(|| args[1].clone());
                    let mu0 = mu_str.parse::<f64>().map_err(|_| {
                        format!("Line {line_no} (TTEST): invalid μ₀ value '{mu_str}'.")
                    })?;
                    steps.push(RecipeStep::Analysis {
                        label: format!("One-Sample t-Test — {col} vs {mu0}"),
                        request: AnalysisRequest::OneSampleT {
                            column: col,
                            mu0,
                            alternative: "two-sided".to_string(),
                            alpha: 0.05,
                        },
                        chart_styles: Vec::new(),
                    });
                } else {
                    return Err(format!(
                        "Line {line_no} (TTEST): expected `TTEST val BY grp` or `TTEST col MU=0`."
                    ));
                }
            }
            "PAIRED" => {
                if args.len() < 2 {
                    return Err(format!("Line {line_no} (PAIRED): expected `PAIRED col1 col2`."));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Paired t-Test — {} vs {}", args[0], args[1]),
                    request: AnalysisRequest::PairedT {
                        col1: args[0].clone(),
                        col2: args[1].clone(),
                        alternative: "two-sided".to_string(),
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "ANOVA" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!("Line {line_no} (ANOVA): expected `ANOVA val_col BY grp_col`."));
                };
                if bi != 1 || bi + 1 >= args.len() {
                    return Err(format!("Line {line_no} (ANOVA): expected `ANOVA val_col BY grp_col`."));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("One-Way ANOVA — {} by {}", args[0], args[bi + 1]),
                    request: AnalysisRequest::OneWayAnova {
                        val_col: args[0].clone(),
                        grp_col: args[bi + 1].clone(),
                        alpha: 0.05,
                        show_tukey: true,
                        show_bonferroni: true,
                        show_games_howell: true,
                        show_holm: false,
                        show_fdr: false,
                        show_lsd: false,
                        show_scheffe: false,
                        show_tamhane_t2: false,
                        show_dunnett: false,
                        dunnett_control: None,
                        dunnett_side: "two-sided".into(),
                        show_duncan: false,
                        levene_method: "mean".into(),
                        show_descriptives: true,
                        show_homogeneity: true,
                        show_welch: true,
                        show_brown_forsythe: false,
                        show_means_plot: false,
                        missing_mode: "analysis".into(),
                    },
                    chart_styles: Vec::new(),
                });
            }
            "TWOWAY" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!("Line {line_no} (TWOWAY): expected `TWOWAY val_col BY f1 f2`."));
                };
                if bi != 1 || bi + 2 >= args.len() {
                    return Err(format!("Line {line_no} (TWOWAY): expected `TWOWAY val_col BY f1 f2`."));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Two-Way ANOVA — {}", args[0]),
                    request: AnalysisRequest::TwoWayAnova {
                        val_col: args[0].clone(),
                        factor1: args[bi + 1].clone(),
                        factor2: args[bi + 2].clone(),
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "ANCOVA" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!(
                        "Line {line_no} (ANCOVA): expected `ANCOVA val BY factor WITH cov1 ...`."
                    ));
                };
                let Some(wi) = find_kw(args, "WITH") else {
                    return Err(format!(
                        "Line {line_no} (ANCOVA): expected `ANCOVA val BY factor WITH cov1 ...`."
                    ));
                };
                if bi != 1 || wi <= bi + 1 || wi + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} (ANCOVA): expected `ANCOVA val BY factor WITH cov1 ...`."
                    ));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("ANCOVA — {} by {}", args[0], args[bi + 1]),
                    request: AnalysisRequest::Ancova {
                        val_col: args[0].clone(),
                        factor_col: args[bi + 1].clone(),
                        cov_cols: args[wi + 1..].to_vec(),
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "MANOVA" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!("Line {line_no} (MANOVA): expected `MANOVA dv1 dv2 ... BY grp`."));
                };
                if bi < 2 || bi + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} (MANOVA): provide ≥ 2 DVs before BY and 1 grouping factor."
                    ));
                }
                let dvs = args[..bi].to_vec();
                let grp = args[bi + 1].clone();
                steps.push(RecipeStep::Analysis {
                    label: format!("MANOVA — {} by {grp}", dvs.join(", ")),
                    request: AnalysisRequest::Manova {
                        dv_cols: dvs,
                        grp_col: grp,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "MIXED" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!(
                        "Line {line_no} (MIXED): expected `MIXED y [WITH x1 ...] BY cluster [ML|REML]`."
                    ));
                };
                if bi < 1 || bi + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} (MIXED): expected `MIXED y [WITH x1 ...] BY cluster`."
                    ));
                }
                let y_col = args[0].clone();
                let x_cols = if let Some(wi) = find_kw(&args[..bi], "WITH") {
                    args[wi + 1..bi].to_vec()
                } else {
                    Vec::new()
                };
                let grp_col = args[bi + 1].clone();
                let reml = !args[bi + 2..].iter().any(|s| s.eq_ignore_ascii_case("ML"));
                steps.push(RecipeStep::Analysis {
                    label: format!("Linear Mixed Model — {y_col} | (1 | {grp_col})"),
                    request: AnalysisRequest::MixedModel {
                        y_col,
                        x_cols,
                        grp_col,
                        reml,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "CORR" => {
                let mut method = "pearson".to_string();
                let mut cols = Vec::new();
                for tok in args {
                    if tok.eq_ignore_ascii_case("SPEARMAN") {
                        method = "spearman".to_string();
                    } else if tok.eq_ignore_ascii_case("KENDALL") {
                        method = "kendall".to_string();
                    } else if tok.eq_ignore_ascii_case("PEARSON") {
                        method = "pearson".to_string();
                    } else {
                        cols.push(tok.clone());
                    }
                }
                require_cols(&cols, line_no, "CORR", 2)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("Correlation ({method}) — {}", cols.join(", ")),
                    request: AnalysisRequest::Correlation {
                        columns: cols,
                        method,
                        p_adjust: "none".to_string(),
                    },
                    chart_styles: Vec::new(),
                });
            }
            "REGRESSION" | "LOGISTIC" => {
                let sep = find_kw(args, "~").or_else(|| find_kw(args, "WITH"));
                let Some(si) = sep else {
                    return Err(format!(
                        "Line {line_no} ({cmd}): expected `{cmd} y ~ x1 x2 ...`."
                    ));
                };
                if si != 1 || si + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} ({cmd}): expected `{cmd} y ~ x1 x2 ...`."
                    ));
                }
                let y_col = args[0].clone();
                let x_cols = args[si + 1..].to_vec();
                let req = if cmd == "REGRESSION" {
                    AnalysisRequest::LinearRegression {
                        y_col: y_col.clone(),
                        x_cols,
                        alpha: 0.05,
                        save_cols: false,
                        reference_levels: std::collections::BTreeMap::new(),
                        robust_se: false,
                    }
                } else {
                    AnalysisRequest::LogisticRegression {
                        y_col: y_col.clone(),
                        x_cols,
                        alpha: 0.05,
                        reference_levels: std::collections::BTreeMap::new(),
                    }
                };
                steps.push(RecipeStep::Analysis {
                    label: format!("{cmd} — {y_col}"),
                    request: req,
                    chart_styles: Vec::new(),
                });
            }
            "CHISQUARE" => {
                if args.len() < 2 {
                    return Err(format!("Line {line_no} (CHISQUARE): expected `CHISQUARE row_col col_col`."));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Chi-Square — {} × {}", args[0], args[1]),
                    request: AnalysisRequest::ChiSquare {
                        row_col: args[0].clone(),
                        col_col: args[1].clone(),
                        alpha: 0.05,
                        show_expected: true,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "KRUSKAL" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!("Line {line_no} (KRUSKAL): expected `KRUSKAL val BY grp`."));
                };
                if bi != 1 || bi + 1 >= args.len() {
                    return Err(format!("Line {line_no} (KRUSKAL): expected `KRUSKAL val BY grp`."));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Kruskal-Wallis — {} by {}", args[0], args[bi + 1]),
                    request: AnalysisRequest::KruskalWallis {
                        val_col: args[0].clone(),
                        grp_col: args[bi + 1].clone(),
                        alpha: 0.05,
                        show_dunn: true,
                        dunn_adjust: "bonferroni".to_string(),
                    },
                    chart_styles: Vec::new(),
                });
            }
            "MANNWHITNEY" => {
                let Some(bi) = find_kw(args, "BY") else {
                    return Err(format!("Line {line_no} (MANNWHITNEY): expected `MANNWHITNEY val BY grp`."));
                };
                if bi != 1 || bi + 1 >= args.len() {
                    return Err(format!("Line {line_no} (MANNWHITNEY): expected `MANNWHITNEY val BY grp`."));
                }
                let mut g1 = String::new();
                let mut g2 = String::new();
                for tok in &args[bi + 2..] {
                    if let Some(v) = parse_kv_opt(tok, "G1") {
                        g1 = v;
                    } else if let Some(v) = parse_kv_opt(tok, "G2") {
                        g2 = v;
                    }
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Mann-Whitney U — {} by {}", args[0], args[bi + 1]),
                    request: AnalysisRequest::MannWhitney {
                        val_col: args[0].clone(),
                        grp_col: args[bi + 1].clone(),
                        g1,
                        g2,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "PCA" => {
                let mut n_factors: Option<usize> = None;
                let mut use_varimax = true;
                let mut cols = Vec::new();
                for tok in args {
                    if let Some(v) = parse_kv_opt(tok, "NFACTORS") {
                        let k = v.parse::<usize>().map_err(|_| {
                            format!("Line {line_no} (PCA): invalid NFACTORS '{v}'.")
                        })?;
                        if k == 0 {
                            return Err(format!(
                                "Line {line_no} (PCA): NFACTORS must be >= 1."
                            ));
                        }
                        n_factors = Some(k);
                    } else if let Some(v) = parse_kv_opt(tok, "VARIMAX") {
                        use_varimax = match v.to_ascii_lowercase().as_str() {
                            "true" | "1" | "yes" => true,
                            "false" | "0" | "no" => false,
                            _ => {
                                return Err(format!(
                                    "Line {line_no} (PCA): invalid VARIMAX '{v}' (expected true/false)."
                                ));
                            }
                        };
                    } else {
                        cols.push(tok.clone());
                    }
                }
                require_cols(&cols, line_no, "PCA", 2)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("PCA / Factor Analysis — {}", cols.join(", ")),
                    request: AnalysisRequest::FactorPca {
                        columns: cols,
                        n_factors,
                        use_varimax,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "KMEANS" => {
                let mut k = 3usize;
                let mut save_cluster = false;
                let mut cols = Vec::new();
                for tok in args {
                    if let Some(v) = parse_kv_opt(tok, "K") {
                        k = v.parse::<usize>().map_err(|_| {
                            format!("Line {line_no} (KMEANS): invalid K '{v}'.")
                        })?;
                        if k < 2 {
                            return Err(format!("Line {line_no} (KMEANS): K must be >= 2."));
                        }
                    } else if let Some(v) = parse_kv_opt(tok, "SAVE") {
                        save_cluster = matches!(
                            v.to_ascii_lowercase().as_str(),
                            "true" | "1" | "yes"
                        );
                    } else {
                        cols.push(tok.clone());
                    }
                }
                require_cols(&cols, line_no, "KMEANS", 1)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("K-Means (K={k}) — {}", cols.join(", ")),
                    request: AnalysisRequest::KMeans {
                        columns: cols,
                        k,
                        save_cluster,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "IMR" => {
                require_cols(args, line_no, "IMR", 1)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("I-MR Control Chart — {}", args[0]),
                    request: AnalysisRequest::ImrChart {
                        column: args[0].clone(),
                    },
                    chart_styles: Vec::new(),
                });
            }
            "XBARR" => {
                if args.is_empty() {
                    return Err(format!(
                        "Line {line_no} (XBARR): expected `XBARR col [/SUBGROUP=5]`."
                    ));
                }
                let column = args[0].clone();
                let mut subgroup_size = 5usize;
                for tok in &args[1..] {
                    if let Some(v) = parse_kv_opt(tok, "SUBGROUP") {
                        subgroup_size = v.parse::<usize>().map_err(|_| {
                            format!("Line {line_no} (XBARR): invalid SUBGROUP '{v}'.")
                        })?;
                    } else {
                        return Err(format!(
                            "Line {line_no} (XBARR): unexpected option '{tok}' (expected `/SUBGROUP=n`)."
                        ));
                    }
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Xbar-R Control Chart (n={subgroup_size}) — {column}"),
                    request: AnalysisRequest::XbarRChart {
                        column,
                        subgroup_size,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "CAPABILITY" => {
                if args.is_empty() {
                    return Err(format!(
                        "Line {line_no} (CAPABILITY): expected `CAPABILITY col [LSL=...] [USL=...] [TARGET=...] [SUBGROUP=1]`."
                    ));
                }
                let column = args[0].clone();
                let mut lsl = None;
                let mut usl = None;
                let mut target = None;
                let mut subgroup_size = 1usize;
                for tok in &args[1..] {
                    if let Some(v) = parse_kv_opt(tok, "LSL") {
                        lsl = Some(v.parse::<f64>().map_err(|_| format!("Line {line_no}: invalid LSL '{v}'"))?);
                    } else if let Some(v) = parse_kv_opt(tok, "USL") {
                        usl = Some(v.parse::<f64>().map_err(|_| format!("Line {line_no}: invalid USL '{v}'"))?);
                    } else if let Some(v) = parse_kv_opt(tok, "TARGET") {
                        target = Some(v.parse::<f64>().map_err(|_| format!("Line {line_no}: invalid TARGET '{v}'"))?);
                    } else if let Some(v) = parse_kv_opt(tok, "SUBGROUP") {
                        subgroup_size = v.parse::<usize>().map_err(|_| format!("Line {line_no}: invalid SUBGROUP '{v}'"))?;
                    }
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Process Capability — {column}"),
                    request: AnalysisRequest::ProcessCapability {
                        column,
                        lsl,
                        usl,
                        target,
                        subgroup_size,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "KM" => {
                if args.len() < 3 {
                    return Err(format!(
                        "Line {line_no} (KM): expected `KM time_col event_col event_val [BY grp_col]`."
                    ));
                }
                let grp_col = if let Some(bi) = find_kw(args, "BY") {
                    if bi + 1 >= args.len() {
                        return Err(format!("Line {line_no} (KM): missing group column after BY."));
                    }
                    Some(args[bi + 1].clone())
                } else {
                    None
                };
                steps.push(RecipeStep::Analysis {
                    label: format!("Kaplan-Meier — {}", args[0]),
                    request: AnalysisRequest::KaplanMeier {
                        time_col: args[0].clone(),
                        event_col: args[1].clone(),
                        event_val: args[2].clone(),
                        grp_col,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "COX" => {
                let sep = find_kw(args, "~").or_else(|| find_kw(args, "WITH"));
                let Some(si) = sep else {
                    return Err(format!(
                        "Line {line_no} (COX): expected `COX time event event_val ~ x1 x2 ...`."
                    ));
                };
                if si != 3 || si + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} (COX): expected `COX time event event_val ~ x1 x2 ...`."
                    ));
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Cox PH — {}", args[0]),
                    request: AnalysisRequest::CoxPh {
                        time_col: args[0].clone(),
                        event_col: args[1].clone(),
                        event_val: args[2].clone(),
                        x_cols: args[si + 1..].to_vec(),
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "DOE" => {
                let sep = find_kw(args, "~").or_else(|| find_kw(args, "WITH"));
                let Some(si) = sep else {
                    return Err(format!(
                        "Line {line_no} (DOE): expected `DOE response ~ f1 f2 ... [ORDER=2]`."
                    ));
                };
                if si != 1 || si + 1 >= args.len() {
                    return Err(format!(
                        "Line {line_no} (DOE): expected `DOE response ~ f1 f2 ... [ORDER=2]`."
                    ));
                }
                let mut max_order = 2usize;
                let mut factors = Vec::new();
                for tok in &args[si + 1..] {
                    if let Some(v) = parse_kv_opt(tok, "ORDER") {
                        max_order = v.parse::<usize>().map_err(|_| {
                            format!("Line {line_no} (DOE): invalid ORDER '{v}'.")
                        })?;
                    } else {
                        factors.push(tok.clone());
                    }
                }
                require_cols(&factors, line_no, "DOE", 2)?;
                steps.push(RecipeStep::Analysis {
                    label: format!("DoE 2^{} — {}", factors.len(), args[0]),
                    request: AnalysisRequest::DoeFactorial {
                        response_col: args[0].clone(),
                        factor_cols: factors,
                        max_order,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            "WEIBULL" => {
                if args.is_empty() {
                    return Err(format!(
                        "Line {line_no} (WEIBULL): expected `WEIBULL time_col [STATUS event_col event_val | /EVENT=event_col:event_val]`."
                    ));
                }
                let time_col = args[0].clone();
                let mut event_col: Option<String> = None;
                let mut event_val: Option<String> = None;
                if let Some(si) = find_kw(args, "STATUS") {
                    if si != 1 || si + 3 != args.len() {
                        return Err(format!(
                            "Line {line_no} (WEIBULL): expected `WEIBULL time_col STATUS event_col event_val`."
                        ));
                    }
                    event_col = Some(args[si + 1].clone());
                    event_val = Some(args[si + 2].clone());
                } else if args.len() > 1 {
                    for tok in &args[1..] {
                        if let Some(v) = parse_kv_opt(tok, "EVENT") {
                            let Some((ec, ev)) = v.split_once(':') else {
                                return Err(format!(
                                    "Line {line_no} (WEIBULL): expected `/EVENT=event_col:event_val`, got '{v}'."
                                ));
                            };
                            if ec.is_empty() || ev.is_empty() {
                                return Err(format!(
                                    "Line {line_no} (WEIBULL): both event column and event value must be non-empty in `/EVENT={v}`."
                                ));
                            }
                            event_col = Some(ec.to_string());
                            event_val = Some(ev.to_string());
                        } else {
                            return Err(format!(
                                "Line {line_no} (WEIBULL): unexpected token '{tok}'. Use `STATUS event_col event_val` or `/EVENT=event_col:event_val`."
                            ));
                        }
                    }
                }
                steps.push(RecipeStep::Analysis {
                    label: format!("Weibull Reliability — {time_col}"),
                    request: AnalysisRequest::Weibull {
                        time_col,
                        event_col,
                        event_val,
                        alpha: 0.05,
                    },
                    chart_styles: Vec::new(),
                });
            }
            _ => {
                return Err(format!(
                    "Line {line_no}: unknown syntax command '{cmd}'. Open Syntax Reference for supported commands."
                ));
            }
        }
    }

    if steps.is_empty() {
        return Err("Script contains no executable statements.".into());
    }
    Ok(steps)
}

/// Parse and execute a Mini-Syntax script against a dataset via `execute_recipe`.
pub fn execute_syntax_script(
    ds: &mut Dataset,
    split_col: &mut Option<String>,
    active_filter: &mut Option<ActiveFilter>,
    script: &str,
    stop_on_transform_error: bool,
) -> Result<RecipeRunResult, String> {
    let steps = parse_syntax_script(script)?;
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        name: "Syntax Script".to_string(),
        description: String::new(),
        created_at: String::new(),
        steps,
    };
    let map = std::collections::HashMap::new();
    execute_recipe(ds, split_col, active_filter, &recipe, &map, stop_on_transform_error)
}

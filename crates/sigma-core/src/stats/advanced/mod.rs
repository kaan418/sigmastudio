mod ancova;
mod anova;
mod cox;
mod doe;
mod manova;
mod mixed;
mod multivariate;
mod regression;
mod survival;
mod weibull;

use nalgebra::{DMatrix, DVector};

pub use ancova::ancova_one_way;
pub use anova::{
    repeated_measures_anova, repeated_measures_anova_with_opts, two_variances_test, two_way_anova,
};
pub use cox::cox_proportional_hazards;
pub use doe::doe_factorial;
pub use manova::manova_one_way;
pub use mixed::mixed_linear_model;
pub use multivariate::{factor_pca, kmeans_clustering, reliability_cronbach};
pub use regression::{logistic_regression, logistic_regression_with_opts};
pub use survival::kaplan_meier_survival;
pub use weibull::weibull_reliability;

pub(super) fn ols_rss(x_rows: &[Vec<f64>], y: &[f64]) -> Result<f64, String> {
    let n = y.len();
    let p = x_rows[0].len();
    let mut x_flat = Vec::with_capacity(n * p);
    for r in x_rows {
        x_flat.extend_from_slice(r);
    }
    let xm = DMatrix::from_row_slice(n, p, &x_flat);
    let yv = DVector::from_column_slice(y);
    let svd = xm.clone().svd(true, true);
    let beta = svd.solve(&yv, 1e-12).map_err(|e| format!("OLS solve failed: {e}"))?;
    let resid = &yv - &xm * &beta;
    Ok(resid.iter().map(|e| e * e).sum())
}

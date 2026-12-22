# Contributing to SigmaStudio

Thank you for your interest in contributing to **SigmaStudio**! Whether you are reporting a statistical discrepancy, improving numerical accuracy, adding tests, or refining the desktop UI, your help is welcome.

## Development Setup

1. Install [Rust](https://rustup.rs/) (stable), [Node.js](https://nodejs.org/) (v20+), and the [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.
2. Clone the repository and verify the core statistical test suite passes:
   ```bash
   cargo test -p sigma-core
   ```
3. Install frontend packages and launch the desktop app in development mode:
   ```bash
   npm ci
   npm run tauri dev
   ```

## Engineering & Statistical Standards

To keep SigmaStudio fast, safe, and trustworthy for academic and engineering users, all pull requests must follow these rules:

1. **Zero-Panic Rust Core:** Do not introduce `.unwrap()`, `.expect()`, or unchecked slice indexing in production code under `crates/sigma-core/src/` or `src-tauri/src/`. Return clear `Result<T, String>` errors instead.
2. **Numerical Stability First:** Prefer Welford/compensated summation over naive one-pass sums, and QR/SVD over normal equations $(X^T X)^{-1}$.
3. **Honor `missing_codes`:** Any new statistical test or transform must use `Dataset::valid_numeric_at()` / `Dataset::numeric_values()` so user-defined missing codes (e.g., `-99`, `999`) are respected consistently.
4. **Verify Every New Statistic:** Include a test in `crates/sigma-core/tests/` comparing your output against **NIST StRD**, **R**, or **SciPy/Statsmodels**, and document the exact formula/convention in [METHODOLOGY.md](METHODOLOGY.md).
5. **100% Pure-Rust & Offline:** Do not introduce external C/Python runtime requirements or network telemetry calls.
6. **Before Opening a PR:**
   ```bash
   cargo test -p sigma-core
   cargo clippy -p sigma-core -- -D warnings
   npm run build
   ```

## Reporting a Statistical Discrepancy

If you find a numerical difference between SigmaStudio and R, SciPy, NIST StRD, or other statistics software, please use the **Statistical Discrepancy** issue template and include a minimal reproducible dataset along with the reference software output.

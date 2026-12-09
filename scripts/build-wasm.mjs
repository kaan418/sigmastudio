import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");

function findMingwBin() {
  const localAppData = process.env.LOCALAPPDATA;
  if (!localAppData || process.platform !== "win32") return null;
  const pkgsDir = path.join(localAppData, "Microsoft", "WinGet", "Packages");
  if (!fs.existsSync(pkgsDir)) return null;
  const stack = [pkgsDir];
  while (stack.length > 0) {
    const dir = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const ent of entries) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        stack.push(full);
      } else if (ent.isFile() && ent.name.toLowerCase() === "gcc.exe") {
        return dir;
      }
    }
  }
  return null;
}

const env = { ...process.env };
const cargoBin = process.env.USERPROFILE
  ? path.join(process.env.USERPROFILE, ".cargo", "bin")
  : process.env.HOME
    ? path.join(process.env.HOME, ".cargo", "bin")
    : null;
const extraPaths = [cargoBin, findMingwBin()].filter(Boolean);
if (extraPaths.length > 0) {
  env.PATH = `${extraPaths.join(path.delimiter)}${path.delimiter}${env.PATH || ""}`;
}

console.log("[build-wasm] Building sigma-wasm for wasm32-unknown-unknown (profile wasm)...");
execFileSync(
  "cargo",
  ["build", "-p", "sigma-wasm", "--target", "wasm32-unknown-unknown", "--profile", "wasm", "--locked"],
  { cwd: repoRoot, env, stdio: "inherit" }
);

const targetDir = env.CARGO_TARGET_DIR || path.join(repoRoot, "target");
const wasmPath = path.join(targetDir, "wasm32-unknown-unknown", "wasm", "sigma_wasm.wasm");
if (!fs.existsSync(wasmPath)) {
  throw new Error(`Expected WASM artifact not found at: ${wasmPath}`);
}

const outDir = path.join(repoRoot, "web-assets", "wasm");
fs.mkdirSync(outDir, { recursive: true });

console.log("[build-wasm] Generating JS bindings via wasm-bindgen...");
execFileSync(
  "wasm-bindgen",
  ["--target", "web", "--no-typescript", "--out-dir", outDir, wasmPath],
  { cwd: repoRoot, env, stdio: "inherit" }
);

const bgWasm = path.join(outDir, "sigma_wasm_bg.wasm");
const preOptSize = fs.statSync(bgWasm).size;

const hasWasmOpt = spawnSync("wasm-opt", ["--version"], { env, stdio: "ignore" }).status === 0;
if (hasWasmOpt) {
  const optOut = `${bgWasm}.opt`;
  console.log("[build-wasm] Optimizing WASM binary with wasm-opt -Oz...");
  execFileSync(
    "wasm-opt",
    ["-Oz", "--enable-bulk-memory", "--enable-sign-ext", "--enable-mutable-globals", "-o", optOut, bgWasm],
    { cwd: repoRoot, env, stdio: "inherit" }
  );
  fs.renameSync(optOut, bgWasm);
  const postOptSize = fs.statSync(bgWasm).size;
  console.log(
    `[build-wasm] wasm-opt reduced size: ${(preOptSize / 1024).toFixed(1)} KB -> ${(postOptSize / 1024).toFixed(1)} KB`
  );
} else {
  console.log("[build-wasm] wasm-opt not found on PATH; skipping post-bindgen optimization.");
}

const rawBytes = fs.readFileSync(bgWasm);
const brotliBytes = zlib.brotliCompressSync(rawBytes, {
  params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
});
fs.writeFileSync(`${bgWasm}.br`, brotliBytes);

const kb = (rawBytes.length / 1024).toFixed(1);
const mb = (rawBytes.length / (1024 * 1024)).toFixed(2);
const brKb = (brotliBytes.length / 1024).toFixed(1);
console.log(`[build-wasm] Done: ${path.relative(repoRoot, bgWasm)} (${kb} KB / ${mb} MB raw, ${brKb} KB brotli)`);

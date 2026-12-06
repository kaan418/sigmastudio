import fs from "node:fs";
import path from "node:path";

const version = process.env.VERSION;
const tag = process.env.TAG_NAME;
const repo = process.env.REPO;
const assets = JSON.parse(fs.readFileSync("release-assets.json", "utf8"));
const sigRoot = "downloaded-sigs";

function findFiles(dir) {
  if (!fs.existsSync(dir)) return [];
  let out = [];
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) out = out.concat(findFiles(full));
    else out.push(full);
  }
  return out;
}

const targets = [
  { key: "darwin-aarch64", dir: "updater-sig-darwin-aarch64", prefer: [".app.tar.gz.sig"], archToken: "aarch64" },
  { key: "darwin-x86_64", dir: "updater-sig-darwin-x86_64", prefer: [".app.tar.gz.sig"], archToken: "x64" },
  { key: "linux-x86_64", dir: "updater-sig-linux-x86_64", prefer: [".AppImage.sig"], archToken: null },
  { key: "windows-x86_64", dir: "updater-sig-windows-x86_64", prefer: ["-setup.exe.sig", ".msi.sig"], archToken: null },
];

const allSigFiles = findFiles(sigRoot).filter((f) => f.endsWith(".sig"));
if (allSigFiles.length === 0) {
  console.log("No updater .sig files found (TAURI_SIGNING_PRIVATE_KEY not set); skipping latest.json.");
  process.exit(0);
}

const platforms = {};
const missing = [];

for (const t of targets) {
  const sigFiles = findFiles(path.join(sigRoot, t.dir)).filter((f) => f.endsWith(".sig"));
  let chosen = null;
  for (const ext of t.prefer) {
    chosen = sigFiles.find((f) => f.endsWith(ext));
    if (chosen) break;
  }
  if (!chosen) {
    missing.push(`${t.key} (missing .sig file)`);
    continue;
  }

  const sigText = fs.readFileSync(chosen, "utf8").trim();
  const baseBinary = path.basename(chosen).replace(/\.sig$/, "");

  let matchedAsset = null;
  if (t.archToken) {
    // Strictly require arch-qualified macOS tarball (never fall back to unsuffixed SigmaStudio.app.tar.gz)
    const exactArchName = `SigmaStudio_${version}_${t.archToken}.app.tar.gz`;
    matchedAsset =
      assets.find((a) => a.name === exactArchName) ??
      assets.find((a) => a.name.endsWith(".app.tar.gz") && a.name.includes(t.archToken));
  } else {
    matchedAsset = assets.find((a) => a.name === baseBinary);
  }

  if (!matchedAsset) {
    missing.push(`${t.key} (no arch-safe release asset matching '${baseBinary}')`);
    continue;
  }

  const url = `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(matchedAsset.name)}`;
  platforms[t.key] = { signature: sigText, url };
}

if (missing.length > 0) {
  console.error("Error: Incomplete updater manifest — failed to match:", missing.join(", "));
  process.exit(1);
}

const uniqueUrls = new Set(Object.values(platforms).map((p) => p.url));
if (uniqueUrls.size !== targets.length) {
  console.error("Error: Duplicate updater URL detected across platforms — refusing to publish colliding manifest.");
  process.exit(1);
}

const manifest = {
  version,
  notes: `SigmaStudio Desktop v${version}`,
  pub_date: new Date().toISOString(),
  platforms,
};
fs.writeFileSync("latest.json", JSON.stringify(manifest, null, 2) + "\n");
console.log("Generated consolidated latest.json with unique URLs for all platforms:", Object.keys(platforms).join(", "));

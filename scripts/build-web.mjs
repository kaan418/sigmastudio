import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");

const env = { ...process.env, VITE_DEMO_MODE: "true" };
if (process.platform === "win32") {
  execFileSync("cmd.exe", ["/d", "/s", "/c", "npm.cmd run build"], {
    cwd: repoRoot,
    env,
    stdio: "inherit",
  });
} else {
  execFileSync("npm", ["run", "build"], {
    cwd: repoRoot,
    env,
    stdio: "inherit",
  });
}

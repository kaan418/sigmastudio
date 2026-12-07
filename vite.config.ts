import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const isWebDemo = process.env.VITE_DEMO_MODE === "true";

export default defineConfig({
  plugins: [react()],
  base: process.env.VITE_BASE_PATH || "/",
  publicDir: isWebDemo ? "web-assets" : "public",
  build: {
    outDir: isWebDemo ? "dist-web" : "dist",
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
});

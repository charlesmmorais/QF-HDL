import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// `--mode web` builds the browser version with the replay engine (no Tauri).
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  define: { __QF_TARGET__: JSON.stringify(mode === "web" ? "web" : "desktop") },
  // `fs.allow`: the bundled examples live in the repository's examples/ folder.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] }, watch: { ignored: ["**/src-tauri/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2022", sourcemap: true, chunkSizeWarningLimit: 1500 },
  test: { environment: "jsdom", include: ["src/**/*.test.{ts,tsx}"] },
}));

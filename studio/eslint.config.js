import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["dist", "src-tauri", "node_modules"] },
  js.configs.recommended,
  ...tseslint.configs.strict,
  {
    plugins: { "react-hooks": reactHooks },
    rules: {
      ...reactHooks.configs.recommended.rules,
      // `noUncheckedIndexedAccess` types every index as possibly undefined;
      // `!` then marks invariants that hold by construction (e.g. points[i]
      // for a site index from the same fabric). Unsafe casts stay forbidden.
      "@typescript-eslint/no-non-null-assertion": "off",
      // Only the engine and platform adapters may talk to Tauri (web-ready core).
      "no-restricted-imports": [
        "error",
        { patterns: [{ group: ["@tauri-apps/*"], message: "Use EngineClient / FileSystemPort; only adapters import Tauri." }] },
      ],
    },
  },
  {
    files: ["src/engine/tauri.ts", "src/platform/tauri.ts"],
    rules: { "no-restricted-imports": "off" },
  },
);

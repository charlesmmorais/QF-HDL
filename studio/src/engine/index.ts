import type { EngineClient } from "./client";
import { ReplayEngine } from "./replay";

export type { EngineClient } from "./client";
export { EngineError } from "./client";

function hasTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The engine for this build: native in the desktop app, replay elsewhere. */
export async function createEngine(): Promise<EngineClient> {
  if (__QF_TARGET__ === "desktop" && hasTauri()) {
    const { TauriEngine } = await import("./tauri");
    return new TauriEngine();
  }
  return new ReplayEngine();
}

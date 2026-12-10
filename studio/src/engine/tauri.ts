// Native engine: the Rust toolchain in the app process, reached over Tauri IPC.
import { invoke } from "@tauri-apps/api/core";
import type { z } from "zod";

import { EngineError, type EngineClient, type EngineInfo } from "./client";
import * as S from "./schemas";

async function call<T extends z.ZodType>(schema: T, command: string, args: Record<string, unknown> = {}): Promise<z.infer<T>> {
  let raw: unknown;
  try {
    raw = await invoke(command, args);
  } catch (e) {
    const body = S.EngineErrorBody.safeParse(e);
    throw body.success ? new EngineError(body.data) : new Error(`engine command \`${command}\` failed: ${String(e)}`);
  }
  const parsed = schema.safeParse(raw);
  if (!parsed.success) {
    throw new Error(`engine contract violation in \`${command}\`: ${parsed.error.message}`);
  }
  return parsed.data;
}

export class TauriEngine implements EngineClient {
  info(): Promise<EngineInfo> {
    return invoke<EngineInfo>("engine_info");
  }
  analyze(source: string) {
    return call(S.Analysis, "analyze", { source });
  }
  hover(source: string, offset: number) {
    return call(S.Hover, "hover", { source, offset });
  }
  definition(source: string, offset: number) {
    return call(S.Range.nullable(), "definition", { source, offset });
  }
  elaborate(source: string, module: string, args: number[]) {
    return call(S.CircuitReport, "elaborate", { source, module, args });
  }
  run(source: string, module: string, args: number[], config: S.RunConfig) {
    return call(S.RunResult, "simulate", { source, module, args, config });
  }
  build(source: string, deploy: string | null) {
    return call(S.BuildReport, "build", { source, deploy });
  }
  fabric(source: string, name: string) {
    return call(S.FabricView, "fabric", { source, name });
  }
  explain(code: string) {
    return call(S.Explanation, "explain", { code });
  }
  importOpenQasm(text: string, module: string) {
    return call(S.ImportReport, "import_openqasm", { text, module });
  }
  exportOpenQasm(source: string, target: Parameters<EngineClient["exportOpenQasm"]>[1]) {
    return call(S.Translation, "export_openqasm", { source, target });
  }
  async qfcText(qfc: unknown) {
    return invoke<string>("qfc_text", { qfc });
  }
}

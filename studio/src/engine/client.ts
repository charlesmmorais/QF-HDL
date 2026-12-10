// The only interface the UI uses to reach the toolchain. Implementations:
// TauriEngine (native, IPC) today; a WasmEngine (Web Worker) later; and the
// ReplayEngine used by the web preview build and by tests.
import type {
  Analysis,
  BuildReport,
  CircuitReport,
  EngineErrorBody,
  Explanation,
  FabricView,
  Hover,
  ImportReport,
  Range,
  RunConfig,
  RunResult,
  Translation,
} from "./schemas";

export interface EngineInfo {
  kind: "native" | "replay" | "wasm";
  version: string;
}

export interface EngineClient {
  info(): Promise<EngineInfo>;
  analyze(source: string): Promise<Analysis>;
  hover(source: string, offset: number): Promise<Hover>;
  definition(source: string, offset: number): Promise<Range | null>;
  elaborate(source: string, module: string, args: number[]): Promise<CircuitReport>;
  run(source: string, module: string, args: number[], config: RunConfig): Promise<RunResult>;
  build(source: string, deploy: string | null): Promise<BuildReport>;
  fabric(source: string, name: string): Promise<FabricView>;
  explain(code: string): Promise<Explanation>;
  importOpenQasm(text: string, module: string): Promise<ImportReport>;
  exportOpenQasm(source: string, target: { kind: "logical"; module: string; generic_args: number[] } | { kind: "physical"; deploy: string | null }): Promise<Translation>;
  qfcText(qfc: unknown): Promise<string>;
}

/** A failure reported by the engine, with its structured body. */
export class EngineError extends Error {
  readonly body: EngineErrorBody;
  constructor(body: EngineErrorBody) {
    super(body.message);
    this.name = "EngineError";
    this.body = body;
  }
}

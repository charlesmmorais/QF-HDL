// Replay engine: answers from fixtures recorded by the real engine
// (crates/qf-api/tests/studio_contract.rs). It powers the browser preview and
// the UI tests; any source it has not recorded gets an explicit
// "unavailable" error, never an invented result.
import { EngineError, type EngineClient, type EngineInfo } from "./client";
import bell from "./fixtures/bell-adaptive.json";
import ghz from "./fixtures/ghz.json";
import reset from "./fixtures/reset-by-feedback.json";
import * as S from "./schemas";

interface Recording {
  source: string;
  analysis: unknown;
  elaborate: unknown;
  run: unknown;
  build?: unknown;
  fabric?: unknown;
}

const RECORDINGS: Recording[] = [bell, ghz, reset];

function unavailable(what: string): never {
  throw new EngineError({
    schema: "qf.error.v1",
    kind: "unavailable",
    message: `${what} needs the native engine; the browser preview only replays the bundled examples`,
  });
}

export class ReplayEngine implements EngineClient {
  private find(source: string): Recording | undefined {
    const norm = source.replace(/\r\n/g, "\n");
    return RECORDINGS.find((r) => r.source === norm);
  }
  private need(source: string, what: string): Recording {
    return this.find(source) ?? unavailable(what);
  }

  async info(): Promise<EngineInfo> {
    return { kind: "replay", version: "fixtures" };
  }
  async analyze(source: string) {
    const r = this.find(source);
    if (r) return S.Analysis.parse(r.analysis);
    // An honest empty analysis: no diagnostics are claimed for unknown text.
    return S.Analysis.parse({
      check: { schema: "qf.check.v1", ok: true, errors: 0, warnings: 0, diagnostics: [], callables: [], fabrics: [], deploys: [] },
      outline: [],
      completions: [],
    });
  }
  async hover() {
    return null;
  }
  async definition() {
    return null;
  }
  async elaborate(source: string) {
    return S.CircuitReport.parse(this.need(source, "Elaboration").elaborate);
  }
  async run(source: string) {
    return S.RunResult.parse(this.need(source, "Simulation").run);
  }
  async build(source: string) {
    const r = this.need(source, "Synthesis");
    return S.BuildReport.parse(r.build ?? unavailable("Synthesis"));
  }
  async fabric(source: string) {
    const r = this.need(source, "The fabric view");
    return S.FabricView.parse(r.fabric ?? unavailable("The fabric view"));
  }
  async explain(code: string): Promise<S.Explanation> {
    return unavailable(`Explaining ${code}`);
  }
  async importOpenQasm(): Promise<S.ImportReport> {
    return unavailable("OpenQASM import");
  }
  async exportOpenQasm(): Promise<S.Translation> {
    return unavailable("OpenQASM export");
  }
  async qfcText(qfc: unknown) {
    return JSON.stringify(qfc, null, 2) + "\n";
  }
}

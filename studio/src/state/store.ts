// Application state. Components read slices with selectors and call actions;
// all engine traffic goes through here, with stale responses discarded by a
// per-request sequence number so fast typing never shows old results.
import { create } from "zustand";

import { EngineError, type EngineClient } from "../engine";
import type { EngineInfo } from "../engine/client";
import type { Analysis, BuildReport, CircuitReport, Explanation, FabricView, RunResult, Translation } from "../engine/schemas";
import i18n from "../i18n";
import { applyEdits, placeEdit, reorderPrefers, type Block, type TextEdit } from "../lib/rewrite";
import { utf16Offset } from "../lib/positions";
import type { FileSystemPort } from "../platform/files";
import { EXAMPLES } from "./examples";
import NEW_FILE from "./new-file.qfhdl?raw";
import RUN_DEFAULTS from "./run-defaults.json";

export type PanelId = "fabric" | "strategies" | "timeline" | "circuit" | "inspector" | "measurement" | "evidence";
export type Theme = "dark" | "light";
export type Busy = "analyzing" | "running" | "building" | null;

export interface Notice {
  id: number;
  kind: "error" | "info" | "success";
  title: string;
  detail?: string;
}

/** A source range to reveal in the editor (UTF-8 bytes, as the engine reports). */
export interface Highlight {
  start: number;
  end: number;
}

const ANALYZE_DELAY_MS = 220;
const THEME_KEY = "qf.studio.theme";
const RUN_KEY = "qf.studio.run";

/** Sampling defaults, shared with the engine (`qf run`) and checked by a test. */
export const DEFAULT_SHOTS: number = RUN_DEFAULTS.shots;
export const DEFAULT_SEED: number = RUN_DEFAULTS.seed;
/** The Studio's own cap; the engine allows more, but the UI stays responsive. */
export const MAX_SHOTS: number = RUN_DEFAULTS.maxShots;
/** Seeds are exact up to 2^53 − 1 in JavaScript. */
export const MAX_SEED = Number.MAX_SAFE_INTEGER;

/** Name of a buffer that was never saved. */
export const UNTITLED = "untitled.qfhdl";
export const NEW_FILE_SOURCE: string = NEW_FILE.replace(/\r\n/g, "\n");

export const validShots = (n: number) => Number.isInteger(n) && n >= 1 && n <= MAX_SHOTS;
export const validSeed = (n: number) => Number.isInteger(n) && n >= 0 && n <= MAX_SEED;

interface State {
  engine: EngineClient | null;
  files: FileSystemPort | null;
  engineInfo: EngineInfo | null;

  source: string;
  fileName: string;
  filePath: string | undefined;
  dirty: boolean;
  /** Bumped when the source is replaced from outside the editor. */
  revision: number;

  analysis: Analysis | null;
  /** The text `analysis` was computed from. */
  analyzedSource: string | null;
  module: string | null;
  args: number[];
  deploy: string | null;
  shots: number;
  seed: number;

  run: RunResult | null;
  circuit: CircuitReport | null;
  build: BuildReport | null;
  fabricView: FabricView | null;
  /** Source text the current run/build results were produced from. */
  resultsSource: string | null;
  step: number;

  busy: Busy;
  panel: PanelId;
  theme: Theme;
  paletteOpen: boolean;
  learnOpen: boolean;
  explanation: Explanation | null;
  exported: Translation | null;
  highlight: Highlight | null;
  /** Physical-circuit op path selected in the timeline or circuit view. */
  selectedPath: number[] | null;
  notices: Notice[];
  /** An action that would discard unsaved changes, waiting for confirmation. */
  pendingDiscard: (() => void) | null;
}

interface Actions {
  boot(engine: EngineClient, files: FileSystemPort): Promise<void>;
  setSource(source: string, opts?: { external?: boolean; name?: string; path?: string; dirty?: boolean }): void;
  edit(edits: TextEdit[]): void;
  selectModule(module: string): void;
  setArgs(args: number[]): void;
  /** Ignored unless valid; persisted between sessions. */
  setShots(shots: number): void;
  setSeed(seed: number): void;
  selectDeploy(deploy: string): void;
  simulate(): Promise<void>;
  synthesize(): Promise<void>;
  place(port: string, site: number): void;
  reorderObjectives(order: string[]): void;
  explain(code: string): Promise<void>;
  closeExplanation(): void;
  newFile(): void;
  /** Run `action` now, or after confirmation if it would discard unsaved changes. */
  whenSafe(action: () => void): void;
  confirmDiscard(): void;
  cancelDiscard(): void;
  openFile(): Promise<void>;
  saveFile(as?: boolean): Promise<void>;
  loadExample(id: string): void;
  importOpenQasm(): Promise<void>;
  /** The import itself, once unsaved changes may be discarded. */
  _importOpenQasm(): Promise<void>;
  exportOpenQasm(physical: boolean): Promise<void>;
  closeExported(): void;
  saveQfc(): Promise<void>;
  setPanel(panel: PanelId): void;
  setStep(step: number): void;
  setTheme(theme: Theme): void;
  setPalette(open: boolean): void;
  setLearn(open: boolean): void;
  reveal(h: Highlight | null): void;
  selectPath(path: number[] | null): void;
  notify(n: Omit<Notice, "id">): void;
  dismiss(id: number): void;
}

export type Store = State & Actions;

let analyzeTimer: ReturnType<typeof setTimeout> | undefined;
let analyzeSeq = 0;
let noticeSeq = 0;

function initialTheme(): Theme {
  const saved = typeof localStorage !== "undefined" ? localStorage.getItem(THEME_KEY) : null;
  if (saved === "dark" || saved === "light") return saved;
  return typeof matchMedia !== "undefined" && matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

function initialRun(): { shots: number; seed: number } {
  try {
    const saved = typeof localStorage !== "undefined" ? localStorage.getItem(RUN_KEY) : null;
    const v = saved ? (JSON.parse(saved) as { shots?: unknown; seed?: unknown }) : {};
    return {
      shots: typeof v.shots === "number" && validShots(v.shots) ? v.shots : DEFAULT_SHOTS,
      seed: typeof v.seed === "number" && validSeed(v.seed) ? v.seed : DEFAULT_SEED,
    };
  } catch {
    return { shots: DEFAULT_SHOTS, seed: DEFAULT_SEED };
  }
}

function saveRun(shots: number, seed: number) {
  if (typeof localStorage !== "undefined") localStorage.setItem(RUN_KEY, JSON.stringify({ shots, seed }));
}

function describe(e: unknown): { title: string; detail?: string } {
  if (e instanceof EngineError) {
    const key = e.body.kind === "unavailable" ? "errors.unavailable" : "errors.engine";
    const first = e.body.diagnostics?.[0];
    return { title: i18n.t(key), detail: first ? `${first.code}: ${first.message}` : e.message };
  }
  return { title: i18n.t("errors.contract"), detail: e instanceof Error ? e.message : String(e) };
}

/** UTF-16 span of a deployment's block in `source`. */
function deployBlock(s: State): Block | null {
  const d = s.analysis?.check.deploys.find((x) => x.id === s.deploy);
  return d ? { from: utf16Offset(s.source, d.range.start_byte), to: utf16Offset(s.source, d.range.end_byte) } : null;
}

/** Keep module/args/deploy valid after a new analysis. */
function reconcile(s: State, a: Analysis): Partial<State> {
  const modules = a.check.callables.filter((c) => c.kind === "module");
  const current = modules.find((m) => m.name === s.module);
  const chosen = current ?? modules[0];
  let args = s.args;
  if (chosen && (!current || args.length !== chosen.generics.length)) {
    args = chosen.instances[0] ?? chosen.generics.map(() => 2);
  }
  const deploys = a.check.deploys;
  const deploy = deploys.some((d) => d.id === s.deploy) ? s.deploy : (deploys[0]?.id ?? null);
  return { module: chosen?.name ?? null, args: chosen ? args : [], deploy };
}

export const useStudio = create<Store>()((set, get) => {
  const analyzeNow = async () => {
    const { engine, source } = get();
    if (!engine) return;
    const seq = ++analyzeSeq;
    set({ busy: get().busy ?? "analyzing" });
    try {
      const analysis = await engine.analyze(source);
      if (seq !== analyzeSeq) return;
      set((s) => ({ analysis, analyzedSource: source, ...reconcile(s, analysis), busy: s.busy === "analyzing" ? null : s.busy }));
    } catch (e) {
      if (seq !== analyzeSeq) return;
      set((s) => ({ busy: s.busy === "analyzing" ? null : s.busy }));
      get().notify({ kind: "error", ...describe(e) });
    }
  };

  const guarded = async (busy: Exclude<Busy, null | "analyzing">, work: () => Promise<void>) => {
    if (get().busy === busy) return;
    set({ busy });
    try {
      await work();
    } catch (e) {
      get().notify({ kind: "error", ...describe(e) });
    } finally {
      set((s) => ({ busy: s.busy === busy ? null : s.busy }));
    }
  };

  return {
    engine: null,
    files: null,
    engineInfo: null,
    source: EXAMPLES[0]!.source,
    fileName: EXAMPLES[0]!.file,
    filePath: undefined,
    dirty: false,
    revision: 0,
    analysis: null,
    analyzedSource: null,
    module: null,
    args: [],
    deploy: null,
    ...initialRun(),
    run: null,
    circuit: null,
    build: null,
    fabricView: null,
    resultsSource: null,
    step: 0,
    busy: null,
    panel: "fabric",
    theme: initialTheme(),
    paletteOpen: false,
    learnOpen: false,
    explanation: null,
    exported: null,
    highlight: null,
    selectedPath: null,
    notices: [],
    pendingDiscard: null,

    async boot(engine, files) {
      set({ engine, files });
      set({ engineInfo: await engine.info() });
      await analyzeNow();
    },

    setSource(source, opts = {}) {
      set((s) => ({
        source,
        dirty: opts.dirty ?? true,
        fileName: opts.name ?? s.fileName,
        filePath: opts.name !== undefined ? opts.path : s.filePath,
        revision: opts.external ? s.revision + 1 : s.revision,
      }));
      clearTimeout(analyzeTimer);
      analyzeTimer = setTimeout(() => void analyzeNow(), opts.external ? 0 : ANALYZE_DELAY_MS);
    },

    edit(edits) {
      if (edits.length === 0) return;
      get().setSource(applyEdits(get().source, edits), { external: true });
    },

    selectModule(module) {
      const c = get().analysis?.check.callables.find((x) => x.name === module);
      set({ module, args: c ? (c.instances[0] ?? c.generics.map(() => 2)) : [] });
    },
    setArgs: (args) => set({ args }),
    setShots(shots) {
      if (!validShots(shots)) return;
      set({ shots });
      saveRun(shots, get().seed);
    },
    setSeed(seed) {
      if (!validSeed(seed)) return;
      set({ seed });
      saveRun(get().shots, seed);
    },
    selectDeploy: (deploy) => set({ deploy }),

    simulate: () =>
      guarded("running", async () => {
        const { engine, source, module, args, shots, seed } = get();
        if (!engine || !module) return;
        const [run, circuit] = await Promise.all([
          engine.run(source, module, args, { shots, seed, record_steps: true }),
          engine.elaborate(source, module, args),
        ]);
        set((s) => ({
          run,
          circuit,
          resultsSource: source,
          step: interestingStep(run),
          panel: s.panel === "inspector" || s.panel === "measurement" ? s.panel : "measurement",
        }));
      }),

    synthesize: () =>
      guarded("building", async () => {
        const { engine, source, deploy } = get();
        if (!engine) return;
        const build = await engine.build(source, deploy);
        const fabricView = await engine.fabric(source, build.synthesis.fabric);
        set((s) => ({
          build,
          fabricView,
          resultsSource: source,
          selectedPath: null,
          panel: ["fabric", "strategies", "timeline", "circuit", "evidence"].includes(s.panel) ? s.panel : "strategies",
        }));
      }),

    place(port, site) {
      const s = get();
      const block = deployBlock(s);
      const e = block && placeEdit(s.source, block, port, site);
      if (e) get().edit([e]);
    },

    reorderObjectives(order) {
      const s = get();
      const block = deployBlock(s);
      if (block) get().edit(reorderPrefers(s.source, block, order));
    },

    async explain(code) {
      const { engine } = get();
      if (!engine) return;
      try {
        set({ explanation: await engine.explain(code) });
      } catch (e) {
        get().notify({ kind: "error", ...describe(e) });
      }
    },
    closeExplanation: () => set({ explanation: null }),

    whenSafe(action) {
      if (get().dirty) set({ pendingDiscard: action });
      else action();
    },
    confirmDiscard() {
      const action = get().pendingDiscard;
      set({ pendingDiscard: null });
      action?.();
    },
    cancelDiscard: () => set({ pendingDiscard: null }),

    newFile() {
      get().whenSafe(() => {
        set({ run: null, circuit: null, build: null, fabricView: null, resultsSource: null, module: null, deploy: null });
        // An untitled buffer has no path, so the first Save asks where to save.
        get().setSource(NEW_FILE_SOURCE, { external: true, name: UNTITLED, path: undefined, dirty: false });
      });
    },

    async openFile() {
      get().whenSafe(() => {
        void (async () => {
          const { files } = get();
          const f = await files?.open([{ name: "QF-HDL", extensions: ["qfhdl", "qf"] }]);
          if (f) get().setSource(f.text.replace(/\r\n/g, "\n"), { external: true, name: f.name, path: f.path, dirty: false });
        })();
      });
    },

    async saveFile(as = false) {
      const { files, source, fileName, filePath } = get();
      if (!files) return;
      const where = await files.save(source, { path: as ? undefined : filePath, suggestedName: fileName });
      if (where) {
        const name = where.split(/[\\/]/).at(-1) ?? fileName;
        set({ dirty: false, fileName: name, filePath: __QF_TARGET__ === "desktop" ? where : filePath });
      }
    },

    loadExample(id) {
      const ex = EXAMPLES.find((e) => e.id === id);
      if (!ex) return;
      get().whenSafe(() => {
        set({ run: null, circuit: null, build: null, fabricView: null, resultsSource: null, module: null, deploy: null });
        get().setSource(ex.source, { external: true, name: ex.file, path: undefined, dirty: false });
      });
    },

    importOpenQasm: async () =>
      get().whenSafe(() => void get()._importOpenQasm()),

    _importOpenQasm: () =>
      guarded("building", async () => {
        const { engine, files } = get();
        const f = await files?.open([{ name: "OpenQASM", extensions: ["qasm"] }]);
        if (!engine || !f) return;
        const base = f.name.replace(/\.[^.]+$/, "");
        const module = /^[A-Za-z_]\w*$/.test(base) ? base : "Imported";
        const r = await engine.importOpenQasm(f.text, module);
        get().setSource(r.source, { external: true, name: `${base}.qfhdl`, path: undefined });
        const losses = r.report.entries.filter((e) => e.level === "loss").length;
        get().notify({ kind: losses ? "info" : "success", title: i18n.t("actions.importQasm"), detail: r.report.entries.map((e) => e.message).join("\n") || undefined });
      }),

    async exportOpenQasm(physical) {
      const { engine, source, module, args, deploy } = get();
      if (!engine) return;
      try {
        const target = physical ? ({ kind: "physical", deploy } as const) : ({ kind: "logical", module: module ?? "", generic_args: args } as const);
        set({ exported: await engine.exportOpenQasm(source, target) });
      } catch (e) {
        get().notify({ kind: "error", ...describe(e) });
      }
    },
    closeExported: () => set({ exported: null }),

    async saveQfc() {
      const { engine, files, build } = get();
      if (!engine || !files || !build?.qfc) return;
      const text = await engine.qfcText(build.qfc);
      const name = `${build.deploy.replace(/[^\w-]+/g, "_")}.qfc.json`;
      const where = await files.save(text, { suggestedName: name });
      if (where) get().notify({ kind: "success", title: i18n.t("actions.saveQfc"), detail: where });
    },

    setPanel: (panel) => set({ panel }),
    setStep: (step) => set({ step }),
    setTheme(theme) {
      localStorage.setItem(THEME_KEY, theme);
      set({ theme });
    },
    setPalette: (paletteOpen) => set({ paletteOpen }),
    setLearn: (learnOpen) => set({ learnOpen }),
    reveal: (highlight) => set({ highlight }),
    selectPath: (selectedPath) => set({ selectedPath }),

    notify(n) {
      const id = ++noticeSeq;
      set((s) => ({ notices: [...s.notices.slice(-3), { ...n, id }] }));
      if (n.kind !== "error") setTimeout(() => get().dismiss(id), 5000);
    },
    dismiss: (id) => set((s) => ({ notices: s.notices.filter((x) => x.id !== id) })),
  };
});

/**
 * The step the inspector opens on: the last one before any classical bit is
 * written — the full quantum state just before measurement disturbs it.
 */
export function interestingStep(run: RunResult): number {
  const first = run.steps.findIndex((s) => s.bits.some((b) => b >= 0));
  if (first > 0) return first - 1;
  return Math.max(0, run.steps.length - 1);
}

/** True when run/build results no longer match the text in the editor. */
export const selectStale = (s: Store) => s.resultsSource !== null && s.resultsSource !== s.source;

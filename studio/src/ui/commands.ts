// Every Studio action, in one registry: the command palette lists them and the
// keyboard shortcuts dispatch through them, so the two never disagree.
import i18n, { LANGUAGES } from "../i18n";
import { EXAMPLES } from "../state/examples";
import { useStudio, type PanelId } from "../state/store";

export interface Command {
  id: string;
  title: string;
  group: string;
  /** Display form, e.g. "Ctrl+Enter". */
  shortcut?: string;
  /** Matcher for keydown events. */
  keys?: (e: KeyboardEvent) => boolean;
  run(): void;
}

const mod = (e: KeyboardEvent) => e.ctrlKey || e.metaKey;
const PANELS: PanelId[] = ["fabric", "strategies", "timeline", "circuit", "inspector", "measurement", "evidence"];

export function commands(): Command[] {
  const s = useStudio.getState();
  const t = i18n.t.bind(i18n);
  return [
    { id: "run", group: "QF-HDL", title: t("actions.run"), shortcut: "Ctrl+Enter", keys: (e) => mod(e) && !e.shiftKey && e.key === "Enter", run: () => void s.simulate() },
    { id: "build", group: "QF-HDL", title: t("actions.build"), shortcut: "Ctrl+Shift+Enter", keys: (e) => mod(e) && e.shiftKey && e.key === "Enter", run: () => void s.synthesize() },
    { id: "new", group: t("actions.new"), title: t("actions.new"), shortcut: "Ctrl+N", keys: (e) => mod(e) && !e.shiftKey && e.key.toLowerCase() === "n", run: () => s.newFile() },
    { id: "open", group: t("actions.open"), title: t("actions.open"), shortcut: "Ctrl+O", keys: (e) => mod(e) && e.key.toLowerCase() === "o", run: () => void s.openFile() },
    { id: "save", group: t("actions.save"), title: t("actions.save"), shortcut: "Ctrl+S", keys: (e) => mod(e) && !e.shiftKey && e.key.toLowerCase() === "s", run: () => void s.saveFile() },
    { id: "saveAs", group: t("actions.save"), title: t("actions.saveAs"), shortcut: "Ctrl+Shift+S", keys: (e) => mod(e) && e.shiftKey && e.key.toLowerCase() === "s", run: () => void s.saveFile(true) },
    { id: "import", group: "OpenQASM", title: t("actions.importQasm"), run: () => void s.importOpenQasm() },
    { id: "export", group: "OpenQASM", title: t("actions.exportQasm"), run: () => void s.exportOpenQasm(false) },
    { id: "exportPhysical", group: "OpenQASM", title: t("actions.exportPhysical"), run: () => void s.exportOpenQasm(true) },
    { id: "qfc", group: "QFC", title: t("actions.saveQfc"), run: () => void s.saveQfc() },
    { id: "learn", group: t("actions.learn"), title: t("actions.learn"), shortcut: "F1", keys: (e) => e.key === "F1", run: () => s.setLearn(!useStudio.getState().learnOpen) },
    { id: "theme", group: t("actions.theme"), title: t("actions.theme"), run: () => s.setTheme(useStudio.getState().theme === "dark" ? "light" : "dark") },
    ...LANGUAGES.map((l) => ({ id: `lang-${l.code}`, group: t("actions.language"), title: `${t("actions.language")}: ${l.label}`, run: () => void i18n.changeLanguage(l.code) })),
    ...PANELS.map((p, i) => ({
      id: `panel-${p}`,
      group: t("palette.panels"),
      title: t(`panels.${p}`),
      shortcut: `Alt+${i + 1}`,
      keys: (e: KeyboardEvent) => e.altKey && !mod(e) && e.key === String(i + 1),
      run: () => s.setPanel(p),
    })),
    ...EXAMPLES.map((ex) => ({ id: `example-${ex.id}`, group: t("actions.examples"), title: `${t("actions.examples")}: ${ex.file}`, run: () => s.loadExample(ex.id) })),
  ];
}

/** Install global shortcuts; returns the uninstaller. */
export function installShortcuts(): () => void {
  const onKey = (e: KeyboardEvent) => {
    if (mod(e) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      const s = useStudio.getState();
      s.setPalette(!s.paletteOpen);
      return;
    }
    const cmd = commands().find((c) => c.keys?.(e));
    if (cmd) {
      e.preventDefault();
      cmd.run();
    }
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
}

/** Fuzzy subsequence score (higher is better), or -1 if no match. */
export function fuzzy(query: string, text: string): number {
  const q = query.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
  const s = text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
  if (!q) return 0;
  let score = 0;
  let last = -1;
  for (const ch of q) {
    const i = s.indexOf(ch, last + 1);
    if (i < 0) return -1;
    score += i === last + 1 ? 3 : i === 0 || s[i - 1] === " " ? 2 : 1;
    last = i;
  }
  return score - s.length * 0.01;
}

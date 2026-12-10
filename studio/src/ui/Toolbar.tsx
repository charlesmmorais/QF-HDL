import { BookOpen, Command, Cpu, FileDown, FilePlus, FolderOpen, Languages, Moon, Play, Save, Sun } from "lucide-react";
import { useTranslation } from "react-i18next";

import { LANGUAGES } from "../i18n";
import { EXAMPLES } from "../state/examples";
import { MAX_SHOTS, useStudio, validSeed, validShots } from "../state/store";

export function Toolbar() {
  const { t, i18n } = useTranslation();
  const s = useStudio();
  const modules = s.analysis?.check.callables.filter((c) => c.kind === "module") ?? [];
  const current = modules.find((m) => m.name === s.module);
  const deploys = s.analysis?.check.deploys ?? [];
  const blocked = (s.analysis?.check.errors ?? 0) > 0;
  // The replay engine returns recorded runs, so shots and seed would not apply.
  const native = s.engineInfo?.kind !== "replay";

  return (
    <header className="toolbar" role="toolbar" aria-label="QF Studio">
      <div className="brand">
        <img src="/logo.svg" alt="" width={22} height={22} />
        <span>QF Studio</span>
      </div>
      <div className="file">
        <span className="file-name" title={s.filePath ?? s.fileName}>
          {s.fileName}
        </span>
        {s.dirty && <span className="dirty" title={t("toolbar.unsaved")} aria-label={t("toolbar.unsaved")} />}
      </div>
      <div className="group">
        <button type="button" className="icon-btn" onClick={() => s.newFile()} title={`${t("actions.new")} (Ctrl+N)`} aria-label={t("actions.new")}>
          <FilePlus size={16} />
        </button>
        <button type="button" className="icon-btn" onClick={() => void s.openFile()} title={`${t("actions.open")} (Ctrl+O)`} aria-label={t("actions.open")}>
          <FolderOpen size={16} />
        </button>
        <button type="button" className="icon-btn" onClick={() => void s.saveFile()} title={`${t("actions.save")} (Ctrl+S)`} aria-label={t("actions.save")}>
          <Save size={16} />
        </button>
        <select className="select" aria-label={t("actions.examples")} value="" onChange={(e) => e.target.value && s.loadExample(e.target.value)}>
          <option value="">{t("actions.examples")}…</option>
          {EXAMPLES.map((ex) => (
            <option key={ex.id} value={ex.id}>
              {ex.file}
            </option>
          ))}
        </select>
      </div>

      <div className="group run-group">
        <label className="field">
          <span>{t("toolbar.module")}</span>
          <select className="select" value={s.module ?? ""} onChange={(e) => s.selectModule(e.target.value)} disabled={modules.length === 0}>
            {modules.length === 0 && <option value="">{t("toolbar.none")}</option>}
            {modules.map((m) => (
              <option key={m.name} value={m.name}>
                {m.name}
              </option>
            ))}
          </select>
        </label>
        {current && current.generics.length > 0 && (
          <label className="field">
            <span>{t("toolbar.args")}</span>
            <input
              className="input args"
              defaultValue={s.args.join(", ")}
              key={`${current.name}:${s.args.join()}`}
              aria-label={`${t("toolbar.args")} (${current.generics.join(", ")})`}
              placeholder={current.generics.join(", ")}
              onBlur={(e) => {
                const v = e.target.value.split(/[\s,]+/).filter(Boolean).map(Number);
                if (v.length === current.generics.length && v.every((n) => Number.isInteger(n) && n >= 0)) s.setArgs(v);
                else e.target.value = s.args.join(", ");
              }}
              onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
            />
          </label>
        )}
        <NumberField
          label={t("toolbar.shots")}
          title={native ? t("toolbar.shotsHelp", { max: MAX_SHOTS.toLocaleString(i18n.language) }) : t("toolbar.replayOnly")}
          value={s.shots}
          valid={validShots}
          onCommit={s.setShots}
          disabled={!native}
          className="shots"
        />
        <NumberField label={t("toolbar.seed")} title={native ? t("toolbar.seedHelp") : t("toolbar.replayOnly")} value={s.seed} valid={validSeed} onCommit={s.setSeed} disabled={!native} className="seed" />
        <button type="button" className="btn btn-primary" onClick={() => void s.simulate()} disabled={blocked || !s.module || s.busy === "running"} title={`${t("actions.run")} (Ctrl+Enter)`}>
          <Play size={15} /> {t("actions.run")}
        </button>
        <label className="field">
          <span>{t("toolbar.deploy")}</span>
          <select className="select" value={s.deploy ?? ""} onChange={(e) => s.selectDeploy(e.target.value)} disabled={deploys.length === 0}>
            {deploys.length === 0 && <option value="">{t("toolbar.none")}</option>}
            {deploys.map((d) => (
              <option key={d.id} value={d.id}>
                {d.id}
              </option>
            ))}
          </select>
        </label>
        <button type="button" className="btn btn-accent" onClick={() => void s.synthesize()} disabled={blocked || !s.deploy || s.busy === "building"} title={`${t("actions.build")} (Ctrl+Shift+Enter)`}>
          <Cpu size={15} /> {t("actions.build")}
        </button>
        <button type="button" className="icon-btn" onClick={() => void s.exportOpenQasm(false)} disabled={blocked || !s.module} title={t("actions.exportQasm")} aria-label={t("actions.exportQasm")}>
          <FileDown size={16} />
        </button>
      </div>

      <div className="group end">
        <button type="button" className={`btn btn-ghost ${s.learnOpen ? "on" : ""}`} onClick={() => s.setLearn(!s.learnOpen)} aria-pressed={s.learnOpen} title={`${t("actions.learn")} (F1)`}>
          <BookOpen size={15} /> {t("actions.learn")}
        </button>
        <button type="button" className="icon-btn" onClick={() => s.setPalette(true)} title={`${t("actions.palette")} (Ctrl+K)`} aria-label={t("actions.palette")}>
          <Command size={16} />
        </button>
        <button type="button" className="icon-btn" onClick={() => s.setTheme(s.theme === "dark" ? "light" : "dark")} title={t("actions.theme")} aria-label={t("actions.theme")}>
          {s.theme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
        </button>
        <label className="lang" title={t("actions.language")}>
          <Languages size={16} aria-hidden />
          <select className="select bare" value={i18n.language} onChange={(e) => void i18n.changeLanguage(e.target.value)} aria-label={t("actions.language")}>
            {LANGUAGES.map((l) => (
              <option key={l.code} value={l.code}>
                {l.code === "en" ? "EN" : "PT"}
              </option>
            ))}
          </select>
        </label>
      </div>
    </header>
  );
}

/** A numeric input committed on blur or Enter; an invalid entry reverts. */
function NumberField({
  label,
  title,
  value,
  valid,
  onCommit,
  disabled,
  className,
}: {
  label: string;
  title: string;
  value: number;
  valid: (n: number) => boolean;
  onCommit: (n: number) => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <label className="field" title={title}>
      <span>{label}</span>
      <input
        className={`input ${className ?? ""}`}
        inputMode="numeric"
        defaultValue={String(value)}
        key={value}
        disabled={disabled}
        aria-label={`${label}: ${title}`}
        onBlur={(e) => {
          const text = e.target.value.trim().replace(/[\s_]/g, "");
          const n = /^\d+$/.test(text) ? Number(text) : NaN;
          if (valid(n)) onCommit(n);
          e.target.value = String(valid(n) ? n : value);
        }}
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      />
    </label>
  );
}

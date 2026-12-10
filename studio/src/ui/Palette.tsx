import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { useStudio } from "../state/store";
import { commands, fuzzy } from "./commands";
import { Modal } from "./Dialogs";

export function Palette() {
  const open = useStudio((s) => s.paletteOpen);
  return open ? <PaletteBody /> : null;
}

function PaletteBody() {
  const { t, i18n } = useTranslation();
  const setPalette = useStudio((s) => s.setPalette);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const all = useMemo(() => commands(), [i18n.language]); // eslint-disable-line react-hooks/exhaustive-deps
  const matches = useMemo(
    () =>
      all
        .map((c) => ({ c, score: fuzzy(query, `${c.group} ${c.title}`) }))
        .filter((m) => m.score >= 0)
        .sort((a, b) => b.score - a.score)
        .map((m) => m.c),
    [all, query],
  );
  const close = () => setPalette(false);
  const runAt = (i: number) => {
    const c = matches[i];
    if (!c) return;
    close();
    c.run();
  };

  return (
    <Modal title={t("actions.palette")} onClose={close}>
      <div className="palette">
        <label className="palette-input">
          <Search size={16} aria-hidden />
          <input
            autoFocus
            value={query}
            placeholder={t("palette.placeholder")}
            aria-label={t("palette.placeholder")}
            role="combobox"
            aria-expanded
            aria-controls="palette-list"
            aria-activedescendant={matches[active] ? `cmd-${matches[active].id}` : undefined}
            onChange={(e) => {
              setQuery(e.target.value);
              setActive(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") setActive((a) => Math.min(matches.length - 1, a + 1));
              else if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
              else if (e.key === "Enter") runAt(active);
              else return;
              e.preventDefault();
            }}
          />
        </label>
        <ul id="palette-list" role="listbox" className="palette-list">
          {matches.length === 0 && <li className="muted">{t("palette.empty")}</li>}
          {matches.map((c, i) => (
            <li
              key={c.id}
              id={`cmd-${c.id}`}
              role="option"
              aria-selected={i === active}
              className={i === active ? "active" : ""}
              onPointerMove={() => setActive(i)}
              onClick={() => runAt(i)}
            >
              <span className="muted small">{c.group}</span>
              <span>{c.title}</span>
              {c.shortcut && <kbd>{c.shortcut}</kbd>}
            </li>
          ))}
        </ul>
      </div>
    </Modal>
  );
}

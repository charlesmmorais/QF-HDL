// What was proven, under which assumptions, and how to reproduce it outside
// the Studio. The CLI and MCP lines are the exact equivalents of this build.
import { CircleCheck, CircleHelp, CircleX, Download, FileCheck2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { Check, Quality } from "../engine/schemas";
import { useStudio } from "../state/store";
import { Badge, CopyButton, NeedsBuild, Rich, Section, type Tone } from "../ui/common";

export function EvidencePanel() {
  const { t } = useTranslation();
  const build = useStudio((s) => s.build);
  const fileName = useStudio((s) => s.fileName);
  const saveQfc = useStudio((s) => s.saveQfc);
  if (!build) return <NeedsBuild />;

  const v = build.verification;
  const q = build.synthesis.quality;
  const hash = ((build.qfc?.hash as { value?: string } | undefined)?.value ?? "") as string;
  const qfcName = `${build.deploy.replace(/[^\w-]+/g, "_")}.qfc.json`;
  const cli = [`qf build ${fileName} --deploy ${build.deploy} -o ${qfcName}`, `qf verify ${qfcName} --source ${fileName}`].join("\n");
  const mcp = JSON.stringify({ method: "tools/call", params: { name: "qfhdl_build", arguments: { source: "<file contents>", deploy: build.deploy, include_qfc: true } } }, null, 2);
  const verdictTone: Tone = v?.verdict === "verified" ? "ok" : v?.verdict === "failed" ? "err" : "warn";

  return (
    <div className="evidence">
      <div className="evidence-head">
        <div className={`verdict verdict-${verdictTone}`}>
          {v?.verdict === "verified" ? <CircleCheck size={28} /> : v?.verdict === "failed" ? <CircleX size={28} /> : <CircleHelp size={28} />}
          <div>
            <span className="muted small">{t("evidence.verdict")}</span>
            <strong>{t(`evidence.${v?.verdict ?? "inconclusive"}`)}</strong>
          </div>
        </div>
        <div className="quality">
          <span className="muted small">{t("evidence.quality")}</span>
          <QualityLabel q={q} />
        </div>
      </div>

      {v && (
        <Section title={`${t("evidence.verdict")} · ${v.checks.filter((c) => c.status === "pass").length}/${v.checks.length}`}>
          <ul className="checks">
            {v.checks.map((c) => (
              <CheckRow key={c.name} c={c} />
            ))}
          </ul>
          {v.requirements.length > 0 && (
            <ul className="checks">
              {v.requirements.map((r) => (
                <li key={r.text}>
                  {r.truth.value === "true" ? <CircleCheck className="ok" size={15} /> : r.truth.value === "false" ? <CircleX className="err" size={15} /> : <CircleHelp className="warn" size={15} />}
                  <code>require {r.text}</code>
                  {r.truth.reason && <span className="muted small">{r.truth.reason}</span>}
                </li>
              ))}
            </ul>
          )}
          <p className="muted small">
            {t("evidence.method")}: {v.method}
          </p>
        </Section>
      )}

      {(v?.assumptions.length ?? 0) > 0 && (
        <Section title={t("evidence.assumptions")}>
          <ul className="bullets">
            {v!.assumptions.map((a) => (
              <li key={a}>
                <Rich text={a} />
              </li>
            ))}
          </ul>
        </Section>
      )}

      {build.qfc && (
        <Section
          title={t("evidence.qfc")}
          aside={
            <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveQfc()}>
              <Download size={14} /> {t("actions.saveQfc")}
            </button>
          }
        >
          <p className="hash">
            <FileCheck2 size={15} aria-hidden /> <span className="muted small">{t("evidence.hash")}</span> <code title={hash}>{hash}</code>
            <CopyButton text={hash} />
          </p>
        </Section>
      )}

      <Section title={t("evidence.parity")}>
        <p className="muted small">{t("evidence.parityHelp")}</p>
        <div className="code-block">
          <header>
            <span>CLI</span>
            <CopyButton text={cli} />
          </header>
          <pre>{cli}</pre>
        </div>
        <div className="code-block">
          <header>
            <span>MCP</span>
            <CopyButton text={mcp} />
          </header>
          <pre>{mcp}</pre>
        </div>
      </Section>
    </div>
  );
}

function CheckRow({ c }: { c: Check }) {
  const icon = c.status === "pass" ? <CircleCheck className="ok" size={15} /> : c.status === "fail" ? <CircleX className="err" size={15} /> : <CircleHelp className="warn" size={15} />;
  return (
    <li>
      {icon}
      <strong>{c.name}</strong>
      <span className="muted small">
        <Rich text={c.detail} />
      </span>
    </li>
  );
}

function QualityLabel({ q }: { q: Quality }) {
  const { t } = useTranslation();
  switch (q.kind) {
    case "optimal":
      return (
        <>
          <Badge tone="ok">{t("evidence.optimal")}</Badge>
          <span className="small">
            <code>{q.metric}</code> = {q.value} — <span className="muted">{q.scope}</span>
          </span>
        </>
      );
    case "best_found":
      return (
        <>
          <Badge tone="info">{t("evidence.bestFound")}</Badge>
          <span className="muted small">{q.note}</span>
        </>
      );
    case "inconclusive":
      return (
        <>
          <Badge tone="warn">{t("evidence.inconclusive")}</Badge>
          <span className="muted small">{q.unknown.join("; ")}</span>
        </>
      );
    case "proven_infeasible":
      return (
        <>
          <Badge tone="err">{t("evidence.infeasible")}</Badge>
          <span className="muted small">{q.reasons.join("; ")}</span>
        </>
      );
    case "no_plan_found":
      return (
        <>
          <Badge tone="warn">{t("evidence.noPlan")}</Badge>
          <span className="muted small">{q.note}</span>
        </>
      );
  }
}

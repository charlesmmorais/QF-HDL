//! A parsed and checked source file, and every operation on it.

use qf_compile::{Options, Synthesis, compile_deploy};
use qf_fabric::{Fabric, Layout};
use qf_interop::{Entry, ExportOptions, Level, Translation, to_openqasm3};
use qf_ir::{Circuit, EffectSet};
use qf_semantics::{Analysis, CallableSummary, check, elaborate};
use qf_sim::{Engine, RunConfig, RunResult};
use qf_syntax::ast::{Decl, DeployDecl, File, GenericArg};
use qf_syntax::diag::sort;
use qf_syntax::parse;
use qf_syntax::span::{LineIndex, Position, Span};
use qf_verify::{CheckStatus, Limits, Verdict, verify};
use serde::{Deserialize, Serialize};

use crate::diagnostics::{ApiDiagnostic, Range};
use crate::qfc_doc::{self, Inputs};
use crate::{ApiError, UndecidedCheck, schema};

/// A source file, parsed and checked once; every query reuses the result.
#[derive(Debug, Clone)]
pub struct Document {
    name: String,
    source: String,
    file: File,
    index: LineIndex,
    analysis: Analysis,
    fabrics: Vec<Fabric>,
    diagnostics: Vec<ApiDiagnostic>,
}

/// Result of `check`.
#[derive(Debug, Clone, Serialize)]
pub struct CheckReport {
    pub schema: &'static str,
    pub ok: bool,
    pub errors: usize,
    pub warnings: usize,
    pub diagnostics: Vec<ApiDiagnostic>,
    pub callables: Vec<CallableSummary>,
    pub fabrics: Vec<FabricInfo>,
    pub deploys: Vec<DeployInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FabricInfo {
    pub name: String,
    pub sites: u32,
    pub edges: usize,
    pub couplers: usize,
    pub native: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeployInfo {
    /// `Module@Fabric`, the name used to select it.
    pub id: String,
    pub module: String,
    pub fabric: String,
    pub generic_args: Vec<u64>,
    pub range: Range,
}

/// An elaborated module instance.
#[derive(Debug, Clone, Serialize)]
pub struct CircuitReport {
    pub schema: &'static str,
    pub module: String,
    pub generic_args: Vec<u64>,
    pub effects: EffectSet,
    pub circuit: Circuit,
    /// Human-readable listing.
    pub listing: String,
}

/// A fabric with its drawing layout.
#[derive(Debug, Clone, Serialize)]
pub struct FabricView {
    pub schema: &'static str,
    pub fabric: Fabric,
    pub layout: Layout,
}

/// Options of `build`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildOptions {
    #[serde(default)]
    pub synthesis: Options,
    #[serde(default)]
    pub limits: Limits,
}

/// Result of `build`: synthesis, independent verification and, when the plan
/// was not refuted, its sealed QFC.
#[derive(Debug, Clone, Serialize)]
pub struct BuildReport {
    pub schema: &'static str,
    pub deploy: String,
    pub synthesis: Synthesis,
    /// Synthesis warnings (e.g. W4002 undecided requirements).
    pub warnings: Vec<ApiDiagnostic>,
    /// Independent re-check of the selected plan (absent when there is none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<qf_verify::Report>,
    /// Sealed QFC document: present when a plan exists and verification did
    /// not refute it; it records the verification verdict.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qfc: Option<serde_json::Value>,
}

/// Result of `reproduce`.
#[derive(Debug, Clone, Serialize)]
pub struct ReproduceReport {
    pub schema: &'static str,
    /// Byte-identical QFC regenerated from the source.
    pub reproduced: bool,
    pub source_matches: bool,
    pub tool_matches: bool,
    pub recorded_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regenerated_hash: Option<String>,
    /// Top-level sections that differ.
    pub differences: Vec<String>,
}

/// What to export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExportTarget {
    /// The logical circuit of a module instance.
    Logical {
        module: String,
        generic_args: Vec<u64>,
    },
    /// The physical plan of a deployment (operands are fabric sites).
    ///
    /// A refuted plan is never exported. An inconclusive one is exported and
    /// marked `NOT VERIFIED`, unless `require_verified` is set: then only a
    /// plan the verifier proved leaves the engine.
    Physical {
        deploy: Option<String>,
        #[serde(default)]
        require_verified: bool,
    },
}

impl Document {
    /// Parse and check `source`. `name` is used in rendered diagnostics and
    /// recorded in QFC files.
    pub fn new(name: impl Into<String>, source: impl Into<String>) -> Document {
        let (name, source) = (name.into(), source.into());
        let parsed = parse(&source);
        let mut raw = parsed.diagnostics;
        let analysis = check(&parsed.file);
        raw.extend(analysis.diagnostics.iter().cloned());
        let (fabrics, fabric_diags) = Fabric::all_from_file(&parsed.file);
        raw.extend(fabric_diags);
        raw.dedup();
        sort(&mut raw);
        let index = LineIndex::new(&source);
        let diagnostics = raw
            .into_iter()
            .map(|d| ApiDiagnostic::new(d, &index))
            .collect();
        Document {
            name,
            source,
            file: parsed.file,
            index,
            analysis,
            fabrics,
            diagnostics,
        }
    }

    pub(crate) fn file(&self) -> &File {
        &self.file
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn diagnostics(&self) -> &[ApiDiagnostic] {
        &self.diagnostics
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(ApiDiagnostic::is_error)
    }

    fn require_clean(&self) -> Result<(), ApiError> {
        if self.has_errors() {
            Err(ApiError::Diagnostics {
                diagnostics: self.diagnostics.clone(),
            })
        } else {
            Ok(())
        }
    }

    fn api_diags(&self, raw: Vec<qf_syntax::Diagnostic>) -> Vec<ApiDiagnostic> {
        raw.into_iter()
            .map(|d| ApiDiagnostic::new(d, &self.index))
            .collect()
    }

    pub fn range(&self, span: Span) -> Range {
        Range::of(span, &self.index)
    }

    /// Editor position of a byte offset.
    pub fn position(&self, offset: usize) -> Position {
        self.index.position(offset)
    }

    /// Names of the modules (not unitaries) declared in the file.
    pub fn modules(&self) -> Vec<&str> {
        self.file
            .decls
            .iter()
            .filter_map(|d| {
                if let Decl::Module(m) = d {
                    Some(m.name.name.as_str())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Byte offset of an editor position.
    pub fn offset(&self, pos: Position) -> usize {
        self.index.offset(pos)
    }

    // ── check ───────────────────────────────────────────────────────────────

    pub fn check(&self) -> CheckReport {
        let errors = self.diagnostics.iter().filter(|d| d.is_error()).count();
        CheckReport {
            schema: schema::CHECK,
            ok: errors == 0,
            errors,
            warnings: self.diagnostics.len() - errors,
            diagnostics: self.diagnostics.clone(),
            callables: self.analysis.callables.clone(),
            fabrics: self
                .fabrics
                .iter()
                .map(|f| FabricInfo {
                    name: f.name.clone(),
                    sites: f.sites,
                    edges: f.edges.len(),
                    couplers: f.couplers.len(),
                    native: f.native.iter().cloned().collect(),
                })
                .collect(),
            deploys: self.deploys().map(|d| self.deploy_info(d)).collect(),
        }
    }

    fn deploys(&self) -> impl Iterator<Item = &DeployDecl> {
        self.file.decls.iter().filter_map(|d| {
            if let Decl::Deploy(d) = d {
                Some(d)
            } else {
                None
            }
        })
    }

    fn deploy_info(&self, d: &DeployDecl) -> DeployInfo {
        DeployInfo {
            id: format!("{}@{}", d.module.name, d.fabric.name),
            module: d.module.name.clone(),
            fabric: d.fabric.name.clone(),
            generic_args: d
                .generic_args
                .iter()
                .filter_map(|a| {
                    if let GenericArg::Int(i) = a {
                        Some(i.value)
                    } else {
                        None
                    }
                })
                .collect(),
            range: self.range(d.span),
        }
    }

    /// Select a deployment by `Module@Fabric`, by module name, or the only one.
    fn select(&self, selector: Option<&str>) -> Result<&DeployDecl, ApiError> {
        let all: Vec<&DeployDecl> = self.deploys().collect();
        let ids = || {
            all.iter()
                .map(|d| format!("{}@{}", d.module.name, d.fabric.name))
                .collect::<Vec<_>>()
        };
        let found: Vec<&DeployDecl> = match selector {
            None => all.clone(),
            Some(s) => all
                .iter()
                .copied()
                .filter(|d| {
                    s == format!("{}@{}", d.module.name, d.fabric.name) || s == d.module.name
                })
                .collect(),
        };
        match found.as_slice() {
            [one] => Ok(one),
            [] if all.is_empty() => Err(ApiError::NotFound {
                what: "the file has no `deploy` declaration".into(),
                candidates: vec![],
            }),
            [] => Err(ApiError::NotFound {
                what: format!("no deployment matches `{}`", selector.unwrap_or_default()),
                candidates: ids(),
            }),
            _ => Err(ApiError::NotFound {
                what: "several deployments match; choose one".into(),
                candidates: ids(),
            }),
        }
    }

    // ── circuits and simulation ─────────────────────────────────────────────

    pub fn elaborate(&self, module: &str, generic_args: &[u64]) -> Result<CircuitReport, ApiError> {
        self.require_clean()?;
        let el =
            elaborate(&self.file, module, generic_args).map_err(|d| ApiError::Diagnostics {
                diagnostics: self.api_diags(d),
            })?;
        Ok(CircuitReport {
            schema: schema::CIRCUIT,
            module: module.into(),
            generic_args: generic_args.to_vec(),
            effects: el.effects,
            listing: el.circuit.pretty(),
            circuit: el.circuit,
        })
    }

    pub fn run(
        &self,
        module: &str,
        generic_args: &[u64],
        cfg: &RunConfig,
    ) -> Result<RunResult, ApiError> {
        let c = self.elaborate(module, generic_args)?;
        Engine::run(&c.circuit, cfg).map_err(|e| ApiError::Simulation {
            message: e.to_string(),
        })
    }

    pub fn fabric(&self, name: &str) -> Result<FabricView, ApiError> {
        let f = self
            .fabrics
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| ApiError::NotFound {
                what: format!("fabric `{name}` is not declared"),
                candidates: self.fabrics.iter().map(|f| f.name.clone()).collect(),
            })?;
        Ok(FabricView {
            schema: schema::FABRIC,
            layout: f.layout(),
            fabric: f.clone(),
        })
    }

    // ── synthesis ───────────────────────────────────────────────────────────

    pub fn build(
        &self,
        deploy: Option<&str>,
        opts: &BuildOptions,
    ) -> Result<BuildReport, ApiError> {
        self.require_clean()?;
        let dep = self.select(deploy)?;
        let id = format!("{}@{}", dep.module.name, dep.fabric.name);
        let syn = compile_deploy(
            &self.file,
            &self.source,
            dep,
            &self.fabrics,
            &opts.synthesis,
        )
        .map_err(|d| ApiError::Diagnostics {
            diagnostics: self.api_diags(d),
        })?;
        let fabric = self
            .fabrics
            .iter()
            .find(|f| f.name == dep.fabric.name)
            .expect("compile_deploy resolved the fabric");
        let verification = syn.plan.as_ref().map(|plan| {
            verify(&syn.logical, plan, fabric, &syn.contract, &opts.limits)
                .report()
                .clone()
        });
        let qfc = match (&syn.plan, &verification) {
            (Some(plan), Some(report)) if report.verdict != Verdict::Failed => {
                Some(qfc_doc::assemble(&Inputs {
                    source_name: &self.name,
                    source: &self.source,
                    deploy: &self.deploy_info(dep),
                    contract_text: &self.source[dep.span.range()],
                    fabric,
                    synthesis: &syn,
                    plan,
                    verification: report,
                    options: opts,
                })?)
            }
            _ => None,
        };
        Ok(BuildReport {
            schema: schema::BUILD,
            deploy: id,
            warnings: self.api_diags(syn.diagnostics.clone()),
            synthesis: syn,
            verification,
            qfc,
        })
    }

    /// Regenerate a QFC from this source and compare it with `qfc_text`.
    pub fn reproduce(&self, qfc_text: &str) -> Result<ReproduceReport, ApiError> {
        let recorded = qf_qfc::open(qfc_text).map_err(|e| ApiError::Qfc {
            message: e.to_string(),
        })?;
        let recorded_hash = recorded["hash"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let source_matches = recorded["source"]["sha256"].as_str()
            == Some(qf_qfc::sha256_hex(self.source.as_bytes()).as_str());
        let tool_matches = recorded["tool"]["version"].as_str() == Some(crate::VERSION);
        let deploy = recorded["deploy"]["id"].as_str().map(str::to_owned);
        let opts: BuildOptions =
            serde_json::from_value(recorded["options"].clone()).map_err(|e| ApiError::Qfc {
                message: format!("`options`: {e}"),
            })?;
        let fresh = self.build(deploy.as_deref(), &opts)?.qfc;
        let mut differences = Vec::new();
        if let Some(f) = &fresh {
            if let (Some(a), Some(b)) = (recorded.as_object(), f.as_object()) {
                // Compare canonical forms: `1.0` written by JCS reads back as `1`.
                let canon = |v: &serde_json::Value| qf_qfc::canonicalize(v).ok();
                for (k, v) in a {
                    if k != "hash" && b.get(k).map(canon) != Some(canon(v)) {
                        differences.push(k.clone());
                    }
                }
                differences.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
            }
        } else {
            differences.push("plan".into());
        }
        let regenerated_hash = fresh
            .as_ref()
            .and_then(|f| f["hash"]["value"].as_str().map(str::to_owned));
        Ok(ReproduceReport {
            schema: schema::REPRODUCE,
            reproduced: regenerated_hash.as_deref() == Some(recorded_hash.as_str()),
            source_matches,
            tool_matches,
            recorded_hash,
            regenerated_hash,
            differences,
        })
    }

    // ── interop ─────────────────────────────────────────────────────────────

    pub fn export_openqasm(
        &self,
        target: &ExportTarget,
        opts: &ExportOptions,
    ) -> Result<Translation, ApiError> {
        let (circuit, verification) = match target {
            ExportTarget::Logical {
                module,
                generic_args,
            } => (self.elaborate(module, generic_args)?.circuit, None),
            ExportTarget::Physical {
                deploy,
                require_verified,
            } => {
                let b = self.build(deploy.as_deref(), &BuildOptions::default())?;
                let (Some(plan), Some(report)) = (b.synthesis.plan, b.verification) else {
                    return Err(ApiError::NotFound {
                        what: format!("`{}` has no plan to export", b.deploy),
                        candidates: vec![],
                    });
                };
                exportable(&b.deploy, &report, *require_verified)?;
                (plan.circuit, Some(report))
            }
        };
        let mut t = to_openqasm3(&circuit, opts)?;
        if let Some(report) = verification {
            stamp_verdict(&mut t, &report);
        }
        Ok(t)
    }

    // ── editor queries ──────────────────────────────────────────────────────

    /// Hover text at a byte offset (innermost span wins).
    pub fn hover(&self, offset: usize) -> Option<(Range, String)> {
        innermost(
            self.analysis.facts.hovers.iter().map(|(k, v)| (*k, v)),
            offset,
        )
        .map(|(k, v)| (self.range(Span::new(k.0 as usize, k.1 as usize)), v.clone()))
    }

    /// Definition of the name at a byte offset.
    pub fn definition(&self, offset: usize) -> Option<Range> {
        innermost(
            self.analysis.facts.definitions.iter().map(|(k, v)| (*k, v)),
            offset,
        )
        .map(|(_, s)| self.range(*s))
    }
}

fn innermost<'a, T>(
    items: impl Iterator<Item = ((u32, u32), &'a T)>,
    offset: usize,
) -> Option<((u32, u32), &'a T)> {
    items
        .filter(|((s, e), _)| (*s as usize) <= offset && offset <= *e as usize)
        .min_by_key(|((s, e), _)| e - s)
}

/// A physical plan leaves the engine only with the verifier's verdict
/// attached, and never once the verifier has refuted it. With
/// `require_verified`, an inconclusive plan is refused too.
fn exportable(
    deploy: &str,
    report: &qf_verify::Report,
    require_verified: bool,
) -> Result<(), ApiError> {
    match report.verdict {
        Verdict::Failed => Err(ApiError::Refuted {
            deploy: deploy.to_owned(),
            failed: checks_with(report, CheckStatus::Fail),
        }),
        Verdict::Verified => Ok(()),
        _ if !require_verified => Ok(()),
        _ => Err(ApiError::NotVerified {
            deploy: deploy.to_owned(),
            undecided: report
                .checks
                .iter()
                .filter(|c| c.status == CheckStatus::Undecided)
                .map(|c| UndecidedCheck {
                    remedy: remedy(&c.name).to_owned(),
                    check: c.name.clone(),
                    detail: c.detail.clone(),
                })
                .collect(),
        }),
    }
}

/// What makes an undecided check decidable.
fn remedy(check: &str) -> &'static str {
    let metric = check.strip_prefix("require ").and_then(|r| {
        r.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()
    });
    match metric {
        Some("latency") => "declare a `duration` in the fabric for every operation the plan uses",
        Some("risk") => "declare an `error` rate in the fabric for every operation the plan uses",
        Some("swaps") => {
            "the verifier cannot attribute routing SWAPs from the physical plan; constrain `two_qubit_gates` instead"
        }
        Some(_) => "state the requirement on a metric the verifier recomputes",
        None if check == "instrument equivalence" => {
            "reduce the program below the verifier's resource limits (qubits including references, measurement branches)"
        }
        None => "see the verification report for this check",
    }
}

fn checks_with(report: &qf_verify::Report, status: CheckStatus) -> Vec<String> {
    report
        .checks
        .iter()
        .filter(|c| c.status == status)
        .map(|c| c.name.clone())
        .collect()
}

/// Record the verifier's verdict in a physical export: as a comment after the
/// translation banner, and in the report when the plan is not verified.
fn stamp_verdict(t: &mut Translation, report: &qf_verify::Report) {
    let note = match report.verdict {
        Verdict::Verified => "verified by the independent verifier (qf-verify)".to_owned(),
        _ => format!(
            "NOT VERIFIED: the independent verifier could not decide {}",
            checks_with(report, CheckStatus::Undecided).join(", ")
        ),
    };
    // After the `// Translation by …` banner, or at the top if there is none.
    let banner_end = t
        .text
        .find("// Translation by")
        .and_then(|i| t.text[i..].find('\n').map(|j| i + j + 1))
        .unwrap_or(0);
    t.text
        .insert_str(banner_end, &format!("// Physical plan {note}.\n"));
    if report.verdict != Verdict::Verified {
        t.report.entries.push(Entry {
            level: Level::Loss,
            line: None,
            message: format!("the physical plan is {note}; it carries no verification guarantee"),
        });
    }
}

#[cfg(test)]
mod tests {
    use qf_verify::{Check, RecomputedMetrics, Report};

    use super::*;

    fn report(verdict: Verdict, checks: &[(&str, CheckStatus)]) -> Report {
        Report {
            schema: qf_verify::SCHEMA.into(),
            verdict,
            checks: checks
                .iter()
                .map(|(name, status)| Check {
                    name: (*name).into(),
                    status: *status,
                    detail: String::new(),
                })
                .collect(),
            recomputed: RecomputedMetrics {
                qubits: 2,
                two_qubit_gates: 1,
                gates: 2,
                configures: 0,
                depth: 2,
                latency: None,
                risk: None,
                preserve_layout: true,
            },
            requirements: vec![],
            assumptions: vec![],
            method: String::new(),
        }
    }

    #[test]
    fn a_refuted_plan_is_not_exportable() {
        let r = report(
            Verdict::Failed,
            &[
                ("connectivity", CheckStatus::Pass),
                ("instrument equivalence", CheckStatus::Fail),
            ],
        );
        for strict in [false, true] {
            assert_eq!(
                exportable("Bell@Line", &r, strict),
                Err(ApiError::Refuted {
                    deploy: "Bell@Line".into(),
                    failed: vec!["instrument equivalence".into()],
                })
            );
        }
        for verdict in [Verdict::Verified, Verdict::Inconclusive] {
            assert_eq!(
                exportable("Bell@Line", &report(verdict, &[]), false),
                Ok(())
            );
        }
        assert_eq!(
            exportable("Bell@Line", &report(Verdict::Verified, &[]), true),
            Ok(())
        );
    }

    #[test]
    fn require_verified_refuses_an_inconclusive_plan_and_says_how_to_decide_it() {
        let r = report(
            Verdict::Inconclusive,
            &[
                ("connectivity", CheckStatus::Pass),
                ("require latency <= 2us", CheckStatus::Undecided),
                ("require risk < 0.1", CheckStatus::Undecided),
                ("require swaps == 0", CheckStatus::Undecided),
                ("instrument equivalence", CheckStatus::Undecided),
            ],
        );
        let Err(ApiError::NotVerified { deploy, undecided }) = exportable("Bell@Line", &r, true)
        else {
            panic!("an inconclusive plan must be refused when verification is required");
        };
        assert_eq!(deploy, "Bell@Line");
        let checks: Vec<&str> = undecided.iter().map(|u| u.check.as_str()).collect();
        assert_eq!(
            checks,
            [
                "require latency <= 2us",
                "require risk < 0.1",
                "require swaps == 0",
                "instrument equivalence"
            ]
        );
        assert!(undecided[0].remedy.contains("`duration`"));
        assert!(undecided[1].remedy.contains("`error`"));
        assert!(undecided[2].remedy.contains("two_qubit_gates"));
        assert!(undecided[3].remedy.contains("resource limits"));
        let message = ApiError::NotVerified { deploy, undecided }.to_string();
        assert!(
            message.contains("could not decide require latency <= 2us"),
            "{message}"
        );
    }

    #[test]
    fn the_verdict_follows_the_translation_banner() {
        let mut t = Translation {
            text: "OPENQASM 3.0;\n// Translation by qf-hdl from `Bell`.\nqubit[2] q;\n".into(),
            report: qf_interop::Report::default(),
        };
        stamp_verdict(
            &mut t,
            &report(
                Verdict::Inconclusive,
                &[("require latency <= 2us", CheckStatus::Undecided)],
            ),
        );
        assert_eq!(
            t.text,
            "OPENQASM 3.0;\n\
             // Translation by qf-hdl from `Bell`.\n\
             // Physical plan NOT VERIFIED: the independent verifier could not decide require latency <= 2us.\n\
             qubit[2] q;\n"
        );
        assert!(!t.report.is_lossless());
    }
}

//! `qf` — the QF-HDL command-line tool.
//!
//! A thin layer over `qf-api`: it reads files, chooses between text and the
//! versioned JSON results, and maps outcomes to exit codes:
//!
//! | code | meaning                                                        |
//! |------|----------------------------------------------------------------|
//! | 0    | success                                                        |
//! | 1    | the input is wrong: diagnostics, failed verification, mismatch |
//! | 2    | the request is wrong: usage, missing file, ambiguous selection |

mod cli;
mod text;

use std::fs;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use qf_api::{ApiError, BuildOptions, Document, ExportOptions, ExportTarget, RunConfig};
use serde_json::Value;

use cli::{Cli, ColorChoice, Command, Instance};
use text::Paint;

/// How a command ended.
enum Failure {
    /// The input was examined and found wrong (exit 1).
    Input,
    /// The request could not be carried out (exit 2).
    Usage(String),
}

type Outcome = Result<(), Failure>;

struct Ctx {
    json: bool,
    paint: Paint,
}

impl Ctx {
    fn emit_json(&self, v: &Value) {
        let mut out = std::io::stdout().lock();
        let _ = serde_json::to_writer_pretty(&mut out, v);
        let _ = writeln!(out);
    }

    /// Report an API error in the selected format and classify it.
    fn api_error(&self, e: ApiError, doc: Option<&Document>) -> Failure {
        if self.json {
            self.emit_json(&e.to_json());
        } else {
            match (&e, doc) {
                (ApiError::Diagnostics { diagnostics }, Some(d)) => {
                    for diag in diagnostics {
                        eprintln!("{}", diag.render(d.name(), d.source(), self.paint.on));
                    }
                    eprintln!("{}", self.paint.red(&e.to_string()));
                }
                (ApiError::NotFound { what, candidates }, _) => {
                    eprintln!("{} {what}", self.paint.red("error:"));
                    if !candidates.is_empty() {
                        eprintln!("  candidates: {}", candidates.join(", "));
                    }
                }
                (ApiError::Interop(ie), _) => {
                    eprintln!("{} {ie}", self.paint.red("error:"));
                }
                (ApiError::NotVerified { undecided, .. }, _) => {
                    eprintln!("{} {e}", self.paint.red("error:"));
                    for u in undecided {
                        eprintln!("  {}: {}", u.check, u.detail);
                        eprintln!("    help: {}", u.remedy);
                    }
                }
                _ => eprintln!("{} {e}", self.paint.red("error:")),
            }
        }
        match e {
            ApiError::NotFound { .. } | ApiError::Invalid { .. } => Failure::Usage(String::new()),
            _ => Failure::Input,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let color = match cli.global.color {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => {
            std::env::var_os("NO_COLOR").is_none() && std::io::stderr().is_terminal()
        }
    };
    let ctx = Ctx {
        json: cli.global.json,
        paint: Paint {
            on: color && !cli.global.json,
        },
    };
    match dispatch(&ctx, cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Input) => ExitCode::from(1),
        Err(Failure::Usage(msg)) => {
            if !msg.is_empty() {
                if ctx.json {
                    ctx.emit_json(&serde_json::json!({ "schema": qf_api::schema::ERROR, "kind": "usage", "message": msg }));
                } else {
                    eprintln!("{} {msg}", ctx.paint.red("error:"));
                }
            }
            ExitCode::from(2)
        }
    }
}

fn read(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path)
        .map_err(|e| Failure::Usage(format!("cannot read `{}`: {e}", path.display())))
}

fn write(path: &Path, text: &str) -> Result<(), Failure> {
    fs::write(path, text)
        .map_err(|e| Failure::Usage(format!("cannot write `{}`: {e}", path.display())))
}

fn load(path: &Path) -> Result<Document, Failure> {
    Ok(Document::new(path.display().to_string(), read(path)?))
}

fn module_of(doc: &Document, inst: &Instance) -> Result<String, ApiError> {
    if let Some(m) = &inst.module {
        return Ok(m.clone());
    }
    match doc.modules().as_slice() {
        [one] => Ok((*one).to_owned()),
        all => Err(ApiError::NotFound {
            what: if all.is_empty() {
                "the file declares no module".into()
            } else {
                "several modules; choose one with --module".into()
            },
            candidates: all.iter().map(|s| (*s).to_owned()).collect(),
        }),
    }
}

fn to_value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

fn dispatch(ctx: &Ctx, cmd: Command) -> Outcome {
    match cmd {
        Command::Mcp => {
            let stdin = std::io::stdin();
            qf_mcp::serve(stdin.lock(), std::io::stdout().lock())
                .map_err(|e| Failure::Usage(format!("MCP transport: {e}")))
        }
        Command::Lsp => {
            qf_lsp::run_stdio().map_err(|e| Failure::Usage(format!("LSP transport: {e}")))
        }
        Command::Check {
            file,
            syntax_only: true,
        } => {
            let src = read(&file)?;
            let r = qf_api::check_syntax(&src);
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                let name = file.display().to_string();
                for d in &r.diagnostics {
                    eprintln!("{}", d.render(&name, &src, ctx.paint.on));
                }
                println!(
                    "{}",
                    if r.ok {
                        ctx.paint.green("ok: syntax")
                    } else {
                        ctx.paint.red("failed: syntax")
                    }
                );
            }
            if r.ok { Ok(()) } else { Err(Failure::Input) }
        }
        Command::Check {
            file,
            syntax_only: false,
        } => {
            let doc = load(&file)?;
            let r = doc.check();
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                for d in &r.diagnostics {
                    eprintln!("{}", d.render(doc.name(), doc.source(), ctx.paint.on));
                }
                text::check_summary(&ctx.paint, &r);
            }
            if r.ok { Ok(()) } else { Err(Failure::Input) }
        }
        Command::Circuit { file, instance } => {
            let doc = load(&file)?;
            let r = module_of(&doc, &instance)
                .and_then(|m| doc.elaborate(&m, &instance.args))
                .map_err(|e| ctx.api_error(e, Some(&doc)))?;
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                print!("{}", r.listing);
                println!("{} {}", ctx.paint.dim("effects:"), r.effects.letters());
            }
            Ok(())
        }
        Command::Run {
            file,
            instance,
            shots,
            seed,
        } => {
            let doc = load(&file)?;
            let cfg = RunConfig {
                shots,
                seed,
                ..RunConfig::default()
            };
            let r = module_of(&doc, &instance)
                .and_then(|m| doc.run(&m, &instance.args, &cfg))
                .map_err(|e| ctx.api_error(e, Some(&doc)))?;
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                text::run(&ctx.paint, &r);
            }
            Ok(())
        }
        Command::Build {
            file,
            deploy,
            output,
            no_qfc,
        } => {
            let doc = load(&file)?;
            let r = doc
                .build(deploy.as_deref(), &BuildOptions::default())
                .map_err(|e| ctx.api_error(e, Some(&doc)))?;
            let mut written = None;
            if let (Some(qfc), false) = (&r.qfc, no_qfc) {
                let path = output.unwrap_or_else(|| file.with_extension("qfc"));
                write(
                    &path,
                    &qf_api::qfc_text(qfc).map_err(|e| ctx.api_error(e, None))?,
                )?;
                written = Some(path);
            }
            if ctx.json {
                let mut v = to_value(&r);
                if let (Some(p), Some(m)) = (&written, v.as_object_mut()) {
                    m.insert("written".into(), p.display().to_string().into());
                }
                ctx.emit_json(&v);
            } else {
                for w in &r.warnings {
                    eprintln!("{}", w.render(doc.name(), doc.source(), ctx.paint.on));
                }
                text::build(&ctx.paint, &doc, &to_value(&r), written.as_deref());
            }
            let verified = r
                .verification
                .as_ref()
                .is_some_and(|v| to_value(&v.verdict) == "verified");
            if verified {
                Ok(())
            } else {
                Err(Failure::Input)
            }
        }
        Command::Verify { qfc, source } => {
            let qfc_text = read(&qfc)?;
            match source {
                None => {
                    let v = qf_api::open_qfc(&qfc_text).map_err(|e| ctx.api_error(e, None))?;
                    if ctx.json {
                        ctx.emit_json(&serde_json::json!({
                            "schema": "qf.integrity.v1",
                            "intact": true,
                            "hash": v["hash"]["value"],
                            "deploy": v["deploy"]["id"],
                            "verdict": v["verification"]["verdict"],
                        }));
                    } else {
                        text::integrity(&ctx.paint, &qfc, &v);
                    }
                    Ok(())
                }
                Some(src) => {
                    let doc = load(&src)?;
                    let r = doc
                        .reproduce(&qfc_text)
                        .map_err(|e| ctx.api_error(e, Some(&doc)))?;
                    if ctx.json {
                        ctx.emit_json(&to_value(&r));
                    } else {
                        text::reproduce(&ctx.paint, &r);
                    }
                    if r.reproduced {
                        Ok(())
                    } else {
                        Err(Failure::Input)
                    }
                }
            }
        }
        Command::Explain { code } => {
            match code {
                Some(c) => {
                    let e = qf_api::explain(&c).map_err(|e| ctx.api_error(e, None))?;
                    if ctx.json {
                        ctx.emit_json(&to_value(&e));
                    } else {
                        println!("{} — {}", ctx.paint.bold(e.code), ctx.paint.bold(e.title));
                        println!("{}", ctx.paint.dim(e.origin));
                        println!();
                        println!("{}", e.explanation);
                    }
                }
                None => {
                    let all = qf_api::catalog();
                    if ctx.json {
                        ctx.emit_json(&to_value(&all));
                    } else {
                        for e in all {
                            println!("{}  {}", ctx.paint.bold(e.code), e.title);
                        }
                    }
                }
            }
            Ok(())
        }
        Command::Oracle {
            qubits,
            control,
            target,
            restore,
        } => {
            let r = qf_api::oracle_line_cx(qubits, control, target, restore)
                .map_err(|e| ctx.api_error(e, None))?;
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                text::oracle(&ctx.paint, &r);
            }
            Ok(())
        }
        Command::Import {
            file,
            module,
            output,
        } => {
            let src = read(&file)?;
            let name = module.unwrap_or_else(|| default_module(&file));
            let r = qf_api::import_openqasm(&src, &name).map_err(|e| ctx.api_error(e, None))?;
            if let Some(p) = &output {
                write(p, &r.source)?;
            }
            if ctx.json {
                ctx.emit_json(&to_value(&r));
            } else {
                if output.is_none() {
                    print!("{}", r.source);
                }
                text::interop_report(&ctx.paint, &r.report);
            }
            Ok(())
        }
        Command::Export {
            file,
            instance,
            deploy,
            physical,
            require_verified,
            reset,
            output,
        } => {
            let doc = load(&file)?;
            let target = if physical || deploy.is_some() {
                ExportTarget::Physical {
                    deploy,
                    require_verified,
                }
            } else if require_verified {
                return Err(Failure::Usage(
                    "--require-verified applies to a physical export (--physical or --deploy)"
                        .into(),
                ));
            } else {
                let module =
                    module_of(&doc, &instance).map_err(|e| ctx.api_error(e, Some(&doc)))?;
                ExportTarget::Logical {
                    module,
                    generic_args: instance.args,
                }
            };
            let opts = ExportOptions {
                reset_allocated: reset,
                declare_outputs: false,
            };
            let t = doc
                .export_openqasm(&target, &opts)
                .map_err(|e| ctx.api_error(e, Some(&doc)))?;
            if let Some(p) = &output {
                write(p, &t.text)?;
            }
            if ctx.json {
                ctx.emit_json(&to_value(&t));
            } else {
                if output.is_none() {
                    print!("{}", t.text);
                }
                text::interop_report(&ctx.paint, &t.report);
            }
            Ok(())
        }
    }
}

/// `bell_pair.qasm` → `BellPair`.
fn default_module(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported");
    let name: String = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut cs = p.chars();
            cs.next()
                .map(|c| c.to_ascii_uppercase())
                .into_iter()
                .chain(cs)
                .collect::<String>()
        })
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        format!("M{name}")
    } else {
        name
    }
}

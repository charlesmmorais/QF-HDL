//! Command-line grammar.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// QF-HDL: a contract-driven hardware description language for quantum fabrics.
#[derive(Debug, Parser)]
#[command(name = "qf", version, about, long_about = None, propagate_version = true)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
    #[command(flatten)]
    pub global: Global,
}

#[derive(Debug, Args)]
pub struct Global {
    /// Print the versioned JSON result instead of text (for scripts and agents).
    #[arg(long, global = true)]
    pub json: bool,
    /// When to use colors in text output.
    #[arg(long, global = true, value_enum, default_value_t = ColorChoice::Auto)]
    pub color: ColorChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Parse and check a source file; report every diagnostic.
    Check {
        file: PathBuf,
        /// Check the surface grammar only (no names, types, ownership or fabrics).
        #[arg(long)]
        syntax_only: bool,
    },
    /// Elaborate a module and print its logical circuit.
    Circuit {
        file: PathBuf,
        #[command(flatten)]
        instance: Instance,
    },
    /// Simulate a module (exact distribution when tractable, plus seeded shots).
    Run {
        file: PathBuf,
        #[command(flatten)]
        instance: Instance,
        /// Number of shots to sample.
        #[arg(long, default_value_t = 1024)]
        shots: u64,
        /// Seed of the sampler (runs are reproducible).
        #[arg(long, default_value_t = 0x51F_AB1C)]
        seed: u64,
    },
    /// Synthesize a deployment, verify the plan independently and write its QFC.
    Build {
        file: PathBuf,
        /// Deployment to build: `Module@Fabric` or a module name (default: the only one).
        #[arg(long)]
        deploy: Option<String>,
        /// Where to write the QFC (default: next to the source, `.qfc`).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Do not write a QFC file.
        #[arg(long, conflicts_with = "output")]
        no_qfc: bool,
    },
    /// Check a QFC file's integrity; with `--source`, rebuild it and compare.
    Verify {
        qfc: PathBuf,
        /// Source the QFC was built from: regenerate and require a byte-identical result.
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Explain a diagnostic code (`qf explain E1005`), or list them all.
    Explain { code: Option<String> },
    /// Exact minimum CX count for a long-range CX on a line of qubits.
    Oracle {
        /// Number of qubits on the line.
        #[arg(long)]
        qubits: usize,
        #[arg(long)]
        control: usize,
        #[arg(long)]
        target: usize,
        /// Require the original qubit order at the end.
        #[arg(long)]
        restore: bool,
    },
    /// Translate an OpenQASM 3 or 2 program into QF-HDL.
    Import {
        file: PathBuf,
        /// Name of the generated module (default: from the file name).
        #[arg(long)]
        module: Option<String>,
        /// Where to write the QF-HDL source (default: standard output).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Export a module (logical) or a deployment plan (physical) to OpenQASM 3.
    Export {
        file: PathBuf,
        #[command(flatten)]
        instance: Instance,
        /// Export the physical plan of this deployment instead of a module.
        #[arg(long, conflicts_with = "module")]
        deploy: Option<String>,
        /// Export the physical plan of the only deployment.
        #[arg(long, conflicts_with_all = ["module", "deploy"])]
        physical: bool,
        /// Physical export only: refuse a plan the independent verifier could
        /// not decide (inconclusive), not only a refuted one.
        #[arg(long)]
        require_verified: bool,
        /// Emit `reset` after the declaration (QF-HDL allocates qubits in |0⟩).
        #[arg(long)]
        reset: bool,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Serve the Model Context Protocol over stdio (for AI agents).
    Mcp,
    /// Serve the Language Server Protocol over stdio (for editors).
    Lsp,
}

/// A module instance.
#[derive(Debug, Args)]
pub struct Instance {
    /// Module to use (default: the only module of the file).
    #[arg(long, short)]
    pub module: Option<String>,
    /// Generic arguments, e.g. `--args 4` or `--args 3,2`.
    #[arg(long, value_delimiter = ',')]
    pub args: Vec<u64>,
}

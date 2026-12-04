use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use lustre_core::{Dialect, Severity};

#[derive(Parser)]
#[command(
    name = "lustre",
    version,
    about = "Check, run and prove Lustre programs"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse a file and report every problem found
    Check {
        /// The Lustre source file
        file: PathBuf,
    },
}

/// The file had errors.
const EXIT_PROBLEMS: u8 = 1;
/// The command could not run at all. Matches clap's own usage-error code.
const EXIT_FAILURE: u8 = 2;

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check { file } => check(&file),
    }
}

fn check(file: &PathBuf) -> ExitCode {
    let name = file.display().to_string();
    let source = match fs::read_to_string(file) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: cannot read {name}: {error}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };

    let diagnostics = lustre_core::check(&source, Dialect::default());
    for diagnostic in &diagnostics {
        eprintln!("{}", diagnostic.render_short(&name, &source));
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        ExitCode::from(EXIT_PROBLEMS)
    } else {
        ExitCode::SUCCESS
    }
}

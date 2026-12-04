use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anstream::{eprintln, println};
use clap::{Parser, Subcommand};
use lustre_core::{Dialect, Options, Severity, Style};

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

        /// The Lustre dialect the file is written in
        #[arg(long, default_value = Dialect::Kind2.name(), value_parser = parse_dialect)]
        dialect: Dialect,

        /// Switch a feature of the dialect on or off, as NAME=on or NAME=off
        #[arg(long = "feature", value_name = "NAME=on|off", value_parser = parse_feature)]
        features: Vec<(String, bool)>,

        /// Fail if there are warnings
        #[arg(long)]
        deny_warnings: bool,
    },
    /// Explain a diagnostic code such as E0002, or list all codes
    Explain {
        /// The code to explain
        code: Option<String>,
    },
}

/// The file had problems.
const EXIT_PROBLEMS: u8 = 1;
/// The command could not run at all. Matches clap's own usage-error code.
const EXIT_FAILURE: u8 = 2;

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check {
            file,
            dialect,
            features,
            deny_warnings,
        } => {
            let mut options = Options::for_dialect(dialect);
            for (name, enabled) in features {
                // Feature flags belong to the dialect, so the name can only be
                // checked once the dialect is known.
                if let Err(error) = options.set_feature(&name, enabled) {
                    eprintln!("error: {error}");
                    return ExitCode::from(EXIT_FAILURE);
                }
            }
            check(&file, &options, deny_warnings)
        }
        Command::Explain { code } => explain(code.as_deref()),
    }
}

fn parse_dialect(name: &str) -> Result<Dialect, String> {
    Dialect::from_name(name).ok_or_else(|| {
        let known: Vec<&str> = Dialect::ALL.iter().map(|d| d.name()).collect();
        format!("unknown dialect; the dialects are: {}", known.join(", "))
    })
}

fn parse_feature(setting: &str) -> Result<(String, bool), String> {
    let (name, value) = setting
        .split_once('=')
        .ok_or("expected NAME=on or NAME=off")?;
    let enabled = match value {
        "on" => true,
        "off" => false,
        _ => return Err(format!("expected `on` or `off`, found `{value}`")),
    };
    Ok((name.to_owned(), enabled))
}

fn check(file: &Path, options: &Options, deny_warnings: bool) -> ExitCode {
    let name = file.display().to_string();
    let source = match fs::read_to_string(file) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: cannot read {name}: {error}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };

    let diagnostics = lustre_core::check(&source, options);
    for diagnostic in &diagnostics {
        // anstream removes the colours again when stderr is not a terminal.
        eprintln!("{}\n", diagnostic.render(&name, &source, Style::Colored));
    }

    let count = |severity| {
        diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    };
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let summary: Vec<String> = [(errors, "error"), (warnings, "warning")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, noun)| plural(count, noun))
        .collect();
    if !summary.is_empty() {
        eprintln!("{name}: {}", summary.join(" and "));
    }

    if errors > 0 || (deny_warnings && warnings > 0) {
        ExitCode::from(EXIT_PROBLEMS)
    } else {
        ExitCode::SUCCESS
    }
}

fn plural(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
}

fn explain(code: Option<&str>) -> ExitCode {
    let Some(code) = code else {
        for explanation in lustre_core::explanations() {
            println!("{}  {}", explanation.code, explanation.summary);
        }
        return ExitCode::SUCCESS;
    };
    match lustre_core::explain(code) {
        Some(explanation) => {
            println!("{}: {}\n", explanation.code, explanation.summary);
            println!("{}", explanation.text.trim_end());
            ExitCode::SUCCESS
        }
        None => {
            eprintln!(
                "error: `{code}` is not a diagnostic code; run `lustre explain` for the list"
            );
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

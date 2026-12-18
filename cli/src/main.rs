mod solver;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anstream::{eprintln, println};
use clap::{Parser, Subcommand};
use lustre_core::prove::{Kind, ProveOptions, Replay, Verdict};
use lustre_core::report::DiagnosticReport;
use lustre_core::{Analysis, Dialect, Included, Includes, Options, Severity, Sources, Style};
use lustre_core::{text, trace};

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

        #[command(flatten)]
        reading: Reading,

        /// Fail if there are warnings
        #[arg(long)]
        deny_warnings: bool,

        /// `text` for people, `json` for other programs. JSON goes to standard
        /// output
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Run a node step by step and print its inputs and outputs as CSV
    Sim {
        /// The Lustre source file
        file: PathBuf,

        /// The node to run. Default: the node that no other node calls
        #[arg(long)]
        node: Option<String>,

        /// A CSV file with one column per input and one row per step
        #[arg(long, value_name = "FILE")]
        input: Option<PathBuf>,

        /// The number of steps. Default: the number of rows of the input file.
        /// Required for a node without inputs
        #[arg(long)]
        steps: Option<usize>,

        /// The value of a constant that the program declares without one
        #[arg(long = "const", value_name = "NAME=VALUE", value_parser = parse_constant)]
        constants: Vec<(String, String)>,

        #[command(flatten)]
        reading: Reading,
    },
    /// Prove or refute the properties of a node with an SMT solver
    Prove {
        /// The Lustre source file
        file: PathBuf,

        /// The node whose properties to prove. Default: the node marked as
        /// main, or else the node that no other node calls
        #[arg(long)]
        node: Option<String>,

        /// The SMT solver to run: z3 or cvc5
        #[arg(long, default_value = "z3")]
        solver: String,

        /// Give up on a property that is not proved or refuted at this depth
        #[arg(long, default_value_t = ProveOptions::default().max_depth)]
        max_depth: usize,

        /// How long the invariant engine (IC3) may look for each property, in
        /// milliseconds; 0 switches it off
        #[arg(long, default_value_t = ProveOptions::default().invariant_timeout_ms.unwrap_or(0))]
        invariant_timeout: u64,

        /// Do not look for invariants from templates, such as `x >= 0`, to
        /// help the induction and the invariant engine
        #[arg(long)]
        no_invariant_templates: bool,

        /// Run the engines one at a time, in a fixed order, so that the same
        /// program always gets the same answers; by default they run at once
        #[arg(long)]
        sequential: bool,

        /// Do not let the induction assume that the steps it looks at
        /// remember different things (Kind 2's path compression)
        #[arg(long)]
        no_path_compression: bool,

        #[command(flatten)]
        reading: Reading,
    },
    /// Print the states that runs of a node reach and the transitions between
    /// them, found with an SMT solver
    Graph {
        /// The Lustre source file
        file: PathBuf,

        /// The node to explore. Default: the node marked as main, or else the
        /// node that no other node calls
        #[arg(long)]
        node: Option<String>,

        /// Print a machine per part instead: the node and each call on its own
        #[arg(long)]
        nested: bool,

        /// The SMT solver to run: z3 or cvc5
        #[arg(long, default_value = "z3")]
        solver: String,

        #[command(flatten)]
        reading: Reading,
    },
    /// Explain a diagnostic code such as E0002, or list all codes
    Explain {
        /// The code to explain
        code: Option<String>,
    },
}

/// How to read the file: the options of every command that reads one.
#[derive(clap::Args)]
struct Reading {
    /// The Lustre dialect the file is written in
    #[arg(long, default_value = Dialect::Kind2.name(), value_parser = parse_dialect)]
    dialect: Dialect,

    /// Switch a feature of the dialect on or off, as NAME=on or NAME=off
    #[arg(long = "feature", value_name = "NAME=on|off", value_parser = parse_feature)]
    features: Vec<(String, bool)>,

    /// A directory in which to look for the files that `include` names, after
    /// the directory of the file that includes them. May be given more than
    /// once; the directories are searched in order
    #[arg(long = "include-dir", value_name = "DIR")]
    include_dirs: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Format {
    Text,
    Json,
}

/// The file had problems.
const EXIT_PROBLEMS: u8 = 1;
/// The command could not run at all. Matches clap's own usage-error code.
const EXIT_FAILURE: u8 = 2;
/// No property is refuted, and at least one is neither proved nor refuted.
const EXIT_UNKNOWN: u8 = 3;

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check {
            file,
            deny_warnings,
            format,
            reading,
        } => match reading.setup() {
            Ok(setup) => check(&file, &setup, deny_warnings, format),
            Err(code) => code,
        },
        Command::Sim {
            file,
            node,
            input,
            steps,
            constants,
            reading,
        } => match reading.setup() {
            Ok(setup) => sim(&file, &setup, node, input.as_deref(), steps, constants),
            Err(code) => code,
        },
        Command::Prove {
            file,
            node,
            solver,
            max_depth,
            invariant_timeout,
            no_invariant_templates,
            sequential,
            no_path_compression,
            reading,
        } => match reading.setup() {
            Ok(setup) => {
                let prove_options = ProveOptions {
                    max_depth,
                    invariant_timeout_ms: (invariant_timeout > 0).then_some(invariant_timeout),
                    invariant_templates: !no_invariant_templates,
                    parallel: !sequential,
                    path_compression: !no_path_compression,
                };
                prove(&file, &setup, node, &solver, &prove_options)
            }
            Err(code) => code,
        },
        Command::Graph {
            file,
            node,
            nested,
            solver,
            reading,
        } => match reading.setup() {
            Ok(setup) => graph(&file, &setup, node, nested, &solver),
            Err(code) => code,
        },
        Command::Explain { code } => explain(code.as_deref()),
    }
}

/// What the commands read a file with.
struct Setup {
    options: Options,
    includes: FileIncludes,
}

impl Reading {
    /// The dialect with the feature settings from the command line, and where
    /// included files are looked for.
    fn setup(self) -> Result<Setup, ExitCode> {
        let mut options = Options::for_dialect(self.dialect);
        for (name, enabled) in self.features {
            // Feature flags belong to the dialect, so the name can only be
            // checked once the dialect is known.
            if let Err(error) = options.set_feature(&name, enabled) {
                eprintln!("error: {error}");
                return Err(ExitCode::from(EXIT_FAILURE));
            }
        }
        Ok(Setup {
            options,
            includes: FileIncludes {
                dirs: self.include_dirs,
            },
        })
    }
}

/// Reads included files from the file system: first from the directory of the
/// file that includes them, as Kind 2 does, then from the `--include-dir`
/// directories.
struct FileIncludes {
    dirs: Vec<PathBuf>,
}

impl Includes for FileIncludes {
    fn read(&self, from: &str, path: &str) -> Result<Included, String> {
        let here = Path::new(from).parent().unwrap_or(Path::new(""));
        // Kind 2 joins an absolute path to the directory too, and so never
        // finds it (kind2-caveats.md); here it names the file.
        let mut candidates: Vec<PathBuf> = std::iter::once(here)
            .chain(self.dirs.iter().map(PathBuf::as_path))
            .map(|dir| dir.join(path))
            .collect();
        // An absolute path is the same from every directory.
        candidates.dedup();
        for candidate in &candidates {
            if !candidate.is_file() {
                continue;
            }
            let shown = candidate.display();
            let text =
                fs::read_to_string(candidate).map_err(|error| format!("{shown}: {error}"))?;
            let key = fs::canonicalize(candidate).map_err(|error| format!("{shown}: {error}"))?;
            return Ok(Included {
                key: key.display().to_string(),
                name: shown.to_string(),
                text,
            });
        }
        let looked: Vec<String> = candidates
            .iter()
            .map(|candidate| {
                let what = if candidate.is_dir() {
                    " (a directory)"
                } else {
                    ""
                };
                format!("`{}`{what}", candidate.display())
            })
            .collect();
        Err(format!(
            "there is no such file: looked for {}",
            looked.join(", ")
        ))
    }
}

fn parse_constant(setting: &str) -> Result<(String, String), String> {
    let (name, value) = setting.split_once('=').ok_or("expected NAME=VALUE")?;
    Ok((name.to_owned(), value.to_owned()))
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

/// Reads and analyses `file`, with the files it includes, and prints what is
/// wrong with them. Returns the analysis with the number of errors and
/// warnings, or the exit code if the file cannot be read.
fn analyze(file: &Path, setup: &Setup) -> Result<(Analysis, usize, usize), ExitCode> {
    analyze_as(file, setup, Format::Text)
}

/// Like [`analyze`]; with [`Format::Json`] nothing is printed.
fn analyze_as(
    file: &Path,
    setup: &Setup,
    format: Format,
) -> Result<(Analysis, usize, usize), ExitCode> {
    let name = file.display().to_string();
    let source = match fs::read_to_string(file) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: cannot read {name}: {error}");
            return Err(ExitCode::from(EXIT_FAILURE));
        }
    };

    let analysis =
        lustre_core::analyze_files(Sources::new(&name, source), &setup.includes, &setup.options);
    let printed = if format == Format::Text {
        analysis.diagnostics.as_slice()
    } else {
        &[]
    };
    for diagnostic in printed {
        // anstream removes the colours again when stderr is not a terminal.
        eprintln!(
            "{}\n",
            diagnostic.render_in(&analysis.sources, Style::Colored)
        );
    }

    let count = |severity| {
        analysis
            .diagnostics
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
    if !summary.is_empty() && format == Format::Text {
        eprintln!("{name}: {}", summary.join(" and "));
    }
    Ok((analysis, errors, warnings))
}

fn check(file: &Path, setup: &Setup, deny_warnings: bool, format: Format) -> ExitCode {
    let (analysis, errors, warnings) = match analyze_as(file, setup, format) {
        Ok(analyzed) => analyzed,
        Err(code) => return code,
    };
    if format == Format::Json {
        let name = file.display().to_string();
        let report = serde_json::json!({
            "file": name,
            "diagnostics": DiagnosticReport::all(&analysis.diagnostics, &analysis.sources),
        });
        println!("{report:#}");
    }
    if errors > 0 || (deny_warnings && warnings > 0) {
        ExitCode::from(EXIT_PROBLEMS)
    } else {
        ExitCode::SUCCESS
    }
}

fn sim(
    file: &Path,
    setup: &Setup,
    node: Option<String>,
    input: Option<&Path>,
    steps: Option<usize>,
    constants: Vec<(String, String)>,
) -> ExitCode {
    let (analysis, errors, _) = match analyze(file, setup) {
        Ok(analyzed) => analyzed,
        Err(code) => return code,
    };
    if errors > 0 {
        return ExitCode::from(EXIT_PROBLEMS);
    }
    let fail = |message: String| {
        eprintln!("error: {message}");
        ExitCode::from(EXIT_FAILURE)
    };

    let node = match node.map(Ok).unwrap_or_else(|| trace::main_node(&analysis)) {
        Ok(node) => node,
        Err(message) => return fail(message),
    };
    let Some(signature) = analysis.symbols.nodes.get(&node) else {
        return fail(format!("the program has no node `{node}`"));
    };
    let inputs = match input {
        None => Vec::new(),
        Some(path) => match fs::read_to_string(path) {
            Err(error) => return fail(format!("cannot read {}: {error}", path.display())),
            Ok(csv) => match text::read_inputs(signature, &csv) {
                Ok(inputs) => inputs,
                Err(message) => return fail(format!("{}: {message}", path.display())),
            },
        },
    };
    let constants: BTreeMap<String, String> = constants.into_iter().collect();
    let constants = match text::read_constants(&analysis, &constants) {
        Ok(constants) => constants,
        Err(message) => return fail(message),
    };

    let place = |span: lustre_core::Span| analysis.sources.locate(span).to_string();
    let run = match trace::simulate(&analysis, &node, &inputs, steps, &constants) {
        Ok(run) => run,
        Err(error) => {
            return match error.span {
                Some(span) => fail(format!("{}\n --> {}", error.message, place(span))),
                None => fail(error.message),
            };
        }
    };
    print!("{}", text::write_trace(&run.trace));

    let steps = run.trace.len();
    for assertion in &run.failed_assertions {
        let what = match (&assertion.name, assertion.contract) {
            (Some(name), _) => format!("the assumption \"{name}\""),
            (None, true) => "the assumption".to_owned(),
            (None, false) => "the assertion".to_owned(),
        };
        eprintln!(
            "note: {what} at {} is false in step {}; the inputs are outside what the node assumes",
            place(assertion.span),
            assertion.step
        );
    }
    let mut violated = false;
    for property in &run.properties {
        let mut what = what(&property.kind, property.name.as_deref(), None);
        if !what.starts_with('"') {
            what = format!("the {what}");
        }
        let what = format!("{what} at {}", place(property.span));
        // A run that does not reach what a reachability property looks for
        // breaks nothing.
        let reachability = property.kind.is_reachability();
        match (
            property.violated_at,
            property.reached_at,
            property.undefined_at,
        ) {
            (Some(step), _, _) => {
                violated = true;
                eprintln!("error: {what} is false in step {step}");
            }
            (None, Some(step), _) => eprintln!("{what} is reached in step {step}"),
            (None, None, Some(step)) => eprintln!("warning: {what} has no value in step {step}"),
            (None, None, None) if reachability => {
                eprintln!("{what} is not reached in these {}", plural(steps, "step"));
            }
            (None, None, None) => eprintln!("{what} holds in all {}", plural(steps, "step")),
        }
    }
    if violated {
        ExitCode::from(EXIT_PROBLEMS)
    } else {
        ExitCode::SUCCESS
    }
}

fn graph(file: &Path, setup: &Setup, node: Option<String>, nested: bool, solver: &str) -> ExitCode {
    let (analysis, errors, _) = match analyze(file, setup) {
        Ok(analyzed) => analyzed,
        Err(code) => return code,
    };
    if errors > 0 {
        return ExitCode::from(EXIT_PROBLEMS);
    }
    let fail = |message: String| {
        eprintln!("error: {message}");
        ExitCode::from(EXIT_FAILURE)
    };
    let Some(node) = node.or_else(|| trace::nodes_to_prove(&analysis).into_iter().next()) else {
        return fail("the program has no node to explore".to_owned());
    };
    let sessions = solver::ProcessSession::spawn(solver)
        .and_then(|explore| Ok((explore, solver::ProcessSession::spawn(solver)?)));
    let (explore, simplify) = match sessions {
        Ok(sessions) => sessions,
        Err(error) => return fail(error.to_string()),
    };
    let graph = match pollster::block_on(lustre_core::graph::state_graph(
        &analysis,
        &node,
        explore,
        simplify,
        &Default::default(),
    )) {
        Ok(graph) => graph,
        Err(error) => return fail(format!("node `{node}`: {error}")),
    };
    if nested {
        for part in &graph.parts {
            if part.name.is_empty() {
                println!("{}", part.node);
            } else {
                println!("{} : {}", part.name, part.node);
            }
            if part.depends_on_calls {
                println!("  (also depends on what its calls remember)");
            }
            print_machine(&part.states, &part.transitions, "  ");
        }
    } else {
        print_machine(&graph.states, &graph.transitions, "");
    }
    if let Some(reason) = &graph.incomplete {
        eprintln!("warning: incomplete: {reason}");
    }
    ExitCode::SUCCESS
}

/// States as `S1: a = 1, b = true`, then transitions as `S1 -> S2 [guard]`.
fn print_machine(
    states: &[lustre_core::graph::GraphState],
    transitions: &[lustre_core::graph::Transition],
    indent: &str,
) {
    if states.is_empty() {
        println!("{indent}remembers nothing");
        return;
    }
    for (index, state) in states.iter().enumerate() {
        let values: Vec<String> = state
            .remembered
            .iter()
            .map(|value| format!("{} = {}", value.name, value.value))
            .collect();
        println!("{indent}S{}: {}", index + 1, values.join(", "));
    }
    for transition in transitions {
        let from = transition
            .from
            .map_or("start".to_owned(), |from| format!("S{}", from + 1));
        let guard = if transition.guard.is_empty() {
            String::new()
        } else {
            format!(" [{}]", transition.guard)
        };
        println!("{indent}{from} -> S{}{guard}", transition.to + 1);
    }
}

fn prove(
    file: &Path,
    setup: &Setup,
    node: Option<String>,
    solver: &str,
    prove_options: &ProveOptions,
) -> ExitCode {
    let (analysis, errors, _) = match analyze(file, setup) {
        Ok(analyzed) => analyzed,
        Err(code) => return code,
    };
    if errors > 0 {
        return ExitCode::from(EXIT_PROBLEMS);
    }
    let fail = |message: String| {
        eprintln!("error: {message}");
        ExitCode::from(EXIT_FAILURE)
    };
    let nodes = match node {
        Some(node) => vec![node],
        None => trace::nodes_to_prove(&analysis),
    };
    if nodes.is_empty() {
        return fail("the program has no node to prove".to_owned());
    }

    let (mut falsified, mut unknown) = (false, false);
    for node in &nodes {
        // A solver that does not start is reported as such, before the proof.
        if let Err(error) = solver::ProcessSession::spawn(solver) {
            return fail(error.to_string());
        }
        // A solver process for each engine, and for each query that looks
        // for invariants.
        let open = |_| solver::ProcessSession::spawn(solver);
        let outcomes = match pollster::block_on(lustre_core::prove::prove(
            &analysis,
            node,
            &open,
            prove_options,
        )) {
            Ok(outcomes) => outcomes,
            Err(error) => return fail(format!("node `{node}`: {error}")),
        };

        if nodes.len() > 1 {
            println!("node `{node}`:");
        }
        if outcomes.is_empty() {
            println!("node `{node}` has no properties");
        }
        for outcome in &outcomes {
            let place = analysis.sources.locate(outcome.span);
            let described = what(
                &outcome.kind,
                outcome.name.as_deref(),
                outcome.contract.as_deref(),
            );
            let mut title = format!("{described} at {place}");
            if let Some(instance) = &outcome.instance {
                title.push_str(&format!(" in {instance}"));
            }
            if outcome.contract_alone {
                title.push_str(" (contract alone)");
            }
            match &outcome.verdict {
                Verdict::Valid { depth: Some(depth) } => {
                    println!("valid      {title} ({depth}-inductive)");
                }
                Verdict::Valid { depth: None } => {
                    println!("valid      {title} (by an inductive invariant)");
                }
                Verdict::Reachable { step, .. }
                    if matches!(outcome.kind, Kind::ModeReachable { .. }) =>
                {
                    println!("reachable  {title}: active in step {step} of a run");
                }
                Verdict::Reachable {
                    step,
                    trace,
                    replay,
                } => {
                    println!("reachable  {title}: true in step {step} of this run");
                    print_run(trace, replay, "that the run does not reach it");
                }
                // As in Kind 2, a failure.
                Verdict::Unreachable => {
                    falsified = true;
                    let nowhere = match outcome.kind {
                        Kind::ModeReachable { .. } => "active in no step of any run".to_owned(),
                        Kind::Reachable { first, last } => nowhere(first, last),
                        _ => "false in every step of every run".to_owned(),
                    };
                    println!("unreachable {title}: {nowhere}");
                }
                Verdict::Unknown(reason) => {
                    unknown = true;
                    println!("unknown    {title}: {reason}");
                }
                Verdict::Falsified {
                    step,
                    trace,
                    replay,
                } => {
                    falsified = true;
                    println!("falsified  {title}: false in step {step} of this run");
                    print_run(trace, replay, "the property true on this run");
                }
            }
        }
    }
    if falsified {
        ExitCode::from(EXIT_PROBLEMS)
    } else if unknown {
        ExitCode::from(EXIT_UNKNOWN)
    } else {
        ExitCode::SUCCESS
    }
}

/// A run under its verdict, and what the interpreter made of it; `contrary`
/// is what it finds if it disagrees.
fn print_run(trace: &lustre_core::trace::Trace, replay: &Replay, contrary: &str) {
    for row in text::write_trace(trace).lines() {
        println!("             {row}");
    }
    match replay {
        Replay::Confirmed => {}
        Replay::Undetermined(reason) => {
            println!("           note: the interpreter could not confirm this run: {reason}");
        }
        Replay::Contradicted => println!(
            "           internal error: the interpreter finds {contrary}; please report it"
        ),
    }
}

/// That a reachability property is false in the steps it looks in, counted
/// from 0: "false in steps 2 to 8 of every run".
fn nowhere(first: usize, last: Option<usize>) -> String {
    match (first, last) {
        (0, None) => "false in every step of every run".to_owned(),
        (first, None) => format!("false in every run from step {first} on"),
        (first, Some(last)) if first == last => format!("false in step {first} of every run"),
        (first, Some(last)) => format!("false in steps {first} to {last} of every run"),
    }
}

/// What a property is, as the start of its line: `"name"`,
/// `guarantee "T1" of contract `spec``, `mode `running``.
fn what(kind: &Kind, name: Option<&str>, contract: Option<&str>) -> String {
    let named = |word: &str| match name {
        Some(name) => format!("{word} \"{name}\""),
        None => word.to_owned(),
    };
    // The contract of the node itself goes without saying.
    let of_contract = contract
        .filter(|contract| contract.starts_with("contract "))
        .map(|contract| format!(" of {contract}"))
        .unwrap_or_default();
    match kind {
        Kind::Property | Kind::Reachable { .. } => match name {
            Some(name) => format!("\"{name}\""),
            None => "property".to_owned(),
        },
        Kind::Guard => match name {
            Some(name) => format!("guard of \"{name}\""),
            None => "guard".to_owned(),
        },
        Kind::Subrange => format!("\"{}\"", name.unwrap_or("subrange")),
        Kind::Refinement => format!("\"{}\"", name.unwrap_or("refinement")),
        Kind::Assumption => format!("{}{of_contract}", named("assumption")),
        Kind::Guarantee => format!("{}{of_contract}", named("guarantee")),
        Kind::Ensure { mode } => format!("{} of mode `{mode}`{of_contract}", named("ensure")),
        Kind::ModeReachable { mode } => format!("mode `{mode}`{of_contract}"),
        Kind::OneModeActive => format!("one mode active{of_contract}"),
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

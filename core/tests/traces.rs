//! Runs corpus nodes on recorded inputs and compares the outputs.
//!
//! `tests/corpus/PROGRAM.NODE.trace.csv` holds one row per step: the step
//! number, the inputs of `NODE` in `PROGRAM.lus`, and the outputs it must
//! produce. Comment lines can set what the table cannot:
//!
//! ```text
//! # steps 5              for a node without inputs
//! # const low=0.0        a value for a constant declared without one
//! ```
//!
//! The traces without such lines were compared with Kind 2 3.0.0's
//! interpreter when they were recorded (PLAN.md, sections 7.4 and 7.5).
//!
//! The examples of the Kind 2 web interface in `tests/corpus/kind2-web` are
//! covered too. For each of them that `check` accepts, `BLESS=1` records a
//! trace of 300 steps on generated inputs for every node that no other node
//! calls, unless the trace exists already.
//!
//! After an intended change, regenerate and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p lustre-core --test traces
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use lustre_core::trace::simulate;
use lustre_core::{Analysis, Options, Signature, Size, Type, Value, analyze, text};

/// The number of steps recorded for an example of the web interface.
const GENERATED_STEPS: usize = 300;

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn files(directory: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .expect("the directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.to_string_lossy().ends_with(suffix))
        .collect();
    files.sort();
    files
}

fn traces() -> Vec<PathBuf> {
    let mut traces = files(&corpus(), ".trace.csv");
    traces.extend(files(&corpus().join("kind2-web"), ".trace.csv"));
    traces
}

/// A small deterministic generator, so that a recorded trace can be recorded
/// again. The seed is the name of the trace.
struct Generator(u64);

impl Generator {
    fn seeded(seed: &str) -> Self {
        // FNV-1a.
        let hash = seed.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        Self(hash)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }

    fn value(&mut self, ty: &Type) -> Option<String> {
        // Reals between -1 and 0 are left out: Kind 2 3.0.0's interpreter
        // reads `-0.5` as `1/2`, so such a trace could not be compared.
        const REALS: &[&str] = &[
            "-12.5", "-3.0", "-1.25", "-1.0", "0.0", "0.25", "0.5", "1.0", "1.5", "2.75", "10.0",
            "36.6",
        ];
        Some(match ty {
            Type::Bool => (self.below(2) == 1).to_string(),
            Type::Int => (i64::try_from(self.below(21)).unwrap() - 10).to_string(),
            // Inside the range, which the node assumes of its inputs.
            Type::Subrange(range) => {
                let known = |bound: &Option<Size>| match bound {
                    Some(Size::Known(bound)) => Some(*bound),
                    _ => None,
                };
                let (low, high) = match (known(&range.low), known(&range.high)) {
                    (Some(low), Some(high)) => (low, high),
                    (Some(low), None) => (low, low + 20),
                    (None, Some(high)) => (high - 20, high),
                    (None, None) => (-10, 10),
                };
                let width = u64::try_from(high - low + 1).ok()?;
                (low + i64::try_from(self.below(width)).ok()?).to_string()
            }
            Type::Real => {
                REALS[usize::try_from(self.below(REALS.len() as u64)).unwrap()].to_owned()
            }
            _ => return None,
        })
    }
}

/// Generated inputs for a node, one entry per step, or `None` if an input has
/// a type that cannot be written in a trace.
fn generate_inputs(signature: &Signature, seed: &str) -> Option<Vec<Vec<Value>>> {
    let mut generator = Generator::seeded(seed);
    let mut fixed: Vec<Option<Value>> = vec![None; signature.inputs.len()];
    let mut steps = Vec::new();
    for _ in 0..GENERATED_STEPS {
        let mut values = Vec::new();
        for (index, (_, ty)) in signature.inputs.iter().enumerate() {
            let value = Value::parse(&generator.value(ty)?, ty).expect("a generated value");
            // An input declared `const` keeps its first value.
            values.push(if signature.constant_inputs[index] {
                fixed[index].get_or_insert(value).clone()
            } else {
                value
            });
        }
        steps.push(values);
    }
    Some(steps)
}

/// The nodes of a program that no other node calls.
fn roots(analysis: &Analysis) -> Vec<String> {
    let mut called = Vec::new();
    analysis.program.for_each_expr(&mut |expr| {
        if let lustre_core::ast::ExprKind::Call { callee, .. } = &expr.kind {
            called.push(callee.name.clone());
        }
    });
    analysis
        .program
        .nodes()
        .map(|node| node.name.name.clone())
        .filter(|name| !called.contains(name))
        .collect()
}

/// Records a trace for every root node of every accepted web example that has
/// none yet. Returns what could not be recorded, and why.
fn record_missing_web_traces() -> Vec<String> {
    let directory = corpus().join("kind2-web");
    let mut skipped = Vec::new();
    for program in files(&directory, ".lus") {
        let source = fs::read_to_string(&program).expect("a readable example");
        let analysis = analyze(&source, &Options::default());
        if analysis.has_errors() {
            continue;
        }
        let stem = program.file_stem().unwrap().to_string_lossy().into_owned();
        for node in roots(&analysis) {
            let path = directory.join(format!("{stem}.{node}.trace.csv"));
            if path.exists() {
                continue;
            }
            let signature = &analysis.symbols.nodes[&node];
            let Some(inputs) = generate_inputs(signature, &format!("{stem}.{node}")) else {
                skipped.push(format!("{stem}.{node}: an input has a type without values"));
                continue;
            };
            let (steps, header) = if signature.inputs.is_empty() {
                (
                    Some(GENERATED_STEPS),
                    format!("# steps {GENERATED_STEPS}\n"),
                )
            } else {
                (None, String::new())
            };
            match simulate(&analysis, &node, &inputs, steps, &BTreeMap::new()) {
                Ok(run) => fs::write(&path, header + &text::write_trace(&run.trace))
                    .expect("a writable trace"),
                Err(error) => skipped.push(format!("{stem}.{node}: {error}")),
            }
        }
    }
    skipped
}

/// The comment lines of a trace file, and the table without them.
fn split(text: &str) -> (Vec<&str>, String) {
    let (comments, rows): (Vec<&str>, Vec<&str>) =
        text.lines().partition(|line| line.starts_with('#'));
    (comments, rows.join("\n") + "\n")
}

fn run(path: &Path, text: &str) -> String {
    let name = path.file_name().unwrap().to_string_lossy();
    let mut parts = name.split('.');
    let (program, node) = (parts.next().unwrap(), parts.next().unwrap());

    let source = fs::read_to_string(path.with_file_name(format!("{program}.lus")))
        .expect("the program of the trace exists");
    let analysis = analyze(&source, &Options::default());
    assert!(!analysis.has_errors(), "{program}.lus has errors");

    let (comments, table) = split(text);
    let mut steps = None;
    let mut constants = BTreeMap::new();
    for comment in comments {
        let words: Vec<&str> = comment.trim_start_matches('#').split_whitespace().collect();
        match words.as_slice() {
            ["steps", count] => steps = Some(count.parse().expect("a number of steps")),
            ["const", settings @ ..] => {
                for setting in settings {
                    let (name, value) = setting.split_once('=').expect("NAME=VALUE");
                    constants.insert(name.to_owned(), value.to_owned());
                }
            }
            _ => {}
        }
    }

    let signature = &analysis.symbols.nodes[node];
    let inputs = text::read_inputs(signature, &table).expect("a well-formed trace");
    let constants = text::read_constants(&analysis, &constants).expect("valid constants");
    let run = simulate(&analysis, node, &inputs, steps, &constants)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    text::write_trace(&run.trace)
}

#[test]
fn nodes_produce_their_recorded_traces() {
    let bless = std::env::var_os("BLESS").is_some();
    if bless {
        for skipped in record_missing_web_traces() {
            println!("not recorded: {skipped}");
        }
    }
    let traces = traces();
    assert!(!traces.is_empty(), "no traces found");

    let mut failures = Vec::new();
    for path in traces {
        let text = fs::read_to_string(&path).expect("a readable trace");
        let (comments, expected) = split(&text);
        let actual = run(&path, &text);
        if bless {
            let mut blessed: String = comments.iter().map(|line| format!("{line}\n")).collect();
            blessed.push_str(&actual);
            fs::write(&path, blessed).expect("a writable trace");
        } else if actual != expected {
            failures.push(format!(
                "--- {} ---\nexpected:\n{expected}\nactual:\n{actual}",
                path.display()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} trace(s) differ. If the change is intended, run with BLESS=1.\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}

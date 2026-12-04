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
//! interpreter when they were recorded (PLAN.md, section 7.4).
//!
//! After an intended change, regenerate and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p lustre-core --test traces
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use lustre_core::trace::{Table, simulate};
use lustre_core::{Options, analyze};

fn traces() -> Vec<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut traces: Vec<PathBuf> = fs::read_dir(corpus)
        .expect("the corpus directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.to_string_lossy().ends_with(".trace.csv"))
        .collect();
    traces.sort();
    traces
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

    let recorded = Table::parse(&table).expect("a well-formed trace");
    let run = simulate(&analysis, node, &recorded, steps, &constants)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    run.table.to_csv()
}

#[test]
fn nodes_produce_their_recorded_traces() {
    let bless = std::env::var_os("BLESS").is_some();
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

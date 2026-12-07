//! Proves the examples of the Kind 2 web interface and compares the verdicts
//! with the recorded ones. Runs the `z3` binary, which must be on `PATH`.
//!
//! `core/tests/corpus/kind2-web/VERDICTS.txt` has, for each example that
//! `lustre check` accepts, the verdict lines that `lustre prove` prints. They
//! were compared with Kind 2 3.0.0 when they were recorded (PLAN.md, section
//! 7.6). After an intended change, regenerate the file and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p lustre-cli --test web_verdicts
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/corpus/kind2-web")
}

/// The verdict lines for one example: everything `prove` prints except the
/// rows of the counterexample runs, whose values the solver is free to choose.
/// In sequence, the engines give the same answers every time.
///
/// Depth 10 decides every property that k-induction decides on these
/// examples (the deepest proof is 9-inductive); the invariants decide the
/// others.
fn verdicts_of(example: &str, mode: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(["prove", &format!("{example}.lus"), "--max-depth", "10"])
        .args(mode)
        .current_dir(directory())
        .output()
        .expect("the lustre binary runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut lines: Vec<String> = stdout
        .lines()
        // Keep what the interpreter says about a counterexample: a run that it
        // does not confirm must show up here.
        .filter(|line| {
            !line.starts_with(' ') || line.contains("note:") || line.contains("internal error")
        })
        .map(str::to_owned)
        .collect();
    lines.extend(stderr.lines().map(|line| format!("stderr: {line}")));
    lines.iter().map(|line| format!("  {line}\n")).collect()
}

/// The examples that `lustre check` accepts.
fn accepted() -> Vec<String> {
    let status =
        fs::read_to_string(directory().join("STATUS.tsv")).expect("the status file exists");
    status
        .lines()
        .filter_map(|line| match line.split_once('\t') {
            Some((example, "ok")) => Some(example.to_owned()),
            _ => None,
        })
        .collect()
}

/// A verdict line up to the place of its property, without how the verdict
/// was reached: which engine proved it, and how deep.
fn essence(line: &str) -> Option<String> {
    let line = line.trim_start();
    let verdict = ["valid", "falsified", "unknown", "reachable", "unreachable"]
        .iter()
        .any(|verdict| line.starts_with(&format!("{verdict} ")));
    if !verdict {
        return None;
    }
    let at = line.find(".lus:")? + ".lus:".len();
    let place = line[at..]
        .find(|c: char| !c.is_ascii_digit() && c != ':')
        .map_or(line.len(), |end| at + end);
    Some(line[..place].trim_end_matches(':').to_owned())
}

#[test]
fn the_verdicts_on_the_web_examples_are_as_recorded() {
    let mut actual = String::new();
    for example in accepted() {
        let verdicts = verdicts_of(&example, &["--sequential"]);
        actual.push_str(&format!("{example}\n{verdicts}"));
    }

    let recorded = directory().join("VERDICTS.txt");
    if std::env::var_os("BLESS").is_some() {
        fs::write(&recorded, &actual).expect("a writable verdicts file");
        return;
    }
    let expected = fs::read_to_string(&recorded).unwrap_or_default();
    assert!(
        actual == expected,
        "the verdicts changed. If that is intended, run with BLESS=1.\n\n{actual}"
    );
}

#[test]
fn the_engines_in_parallel_reach_the_recorded_verdicts() {
    let recorded = fs::read_to_string(directory().join("VERDICTS.txt")).unwrap_or_default();
    let expected: Vec<String> = recorded.lines().filter_map(essence).collect();
    let mut actual = Vec::new();
    for example in accepted() {
        let verdicts = verdicts_of(&example, &[]);
        actual.extend(verdicts.lines().filter_map(essence));
    }
    assert_eq!(actual, expected);
}

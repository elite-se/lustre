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
///
/// Depth 10 decides every property that k-induction decides on these
/// examples (the deepest proof is 9-inductive). The others need invariants
/// (M7), and going deeper only costs minutes.
fn verdicts_of(example: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(["prove", &format!("{example}.lus"), "--max-depth", "10"])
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

#[test]
fn the_verdicts_on_the_web_examples_are_as_recorded() {
    let status =
        fs::read_to_string(directory().join("STATUS.tsv")).expect("the status file exists");
    let mut actual = String::new();
    for line in status.lines() {
        let Some((example, "ok")) = line.split_once('\t') else {
            continue;
        };
        actual.push_str(&format!("{example}\n{}", verdicts_of(example)));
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

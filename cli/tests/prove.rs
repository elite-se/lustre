//! These tests run the `z3` binary, which must be on `PATH`.

use std::path::Path;
use std::process::{Command, Output};

fn lustre(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data"))
        .output()
        .expect("the lustre binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn prove_reports_the_depth_at_which_a_property_is_inductive() {
    let output = lustre(&["prove", "modulo.lus"]);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(
        text(&output.stdout),
        "valid      \"bounded\" at modulo.lus:7:3 (3-inductive)\n\
         valid      \"never negative\" at modulo.lus:8:3 (1-inductive)\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn prove_gives_up_at_the_depth_limit() {
    let output = lustre(&["prove", "modulo.lus", "--max-depth", "1"]);
    let stdout = text(&output.stdout);
    assert!(
        stdout.starts_with(
            "unknown    \"bounded\" at modulo.lus:7:3: no counterexample of up to 2 steps exists"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("valid      \"never negative\""));
    // Nothing is refuted, but not everything is proved.
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn prove_shows_a_counterexample_that_the_interpreter_confirms() {
    // `count.lus` claims n < 2 for a counter that goes up with every tick.
    let output = lustre(&["prove", "count.lus"]);
    let stdout = text(&output.stdout);
    let mut lines = stdout.lines();
    assert_eq!(
        lines.next(),
        Some("falsified  property at count.lus:4:3: false in step 2 of this run")
    );
    assert_eq!(lines.next().map(str::trim), Some("step,tick,n"));
    let rows: Vec<&str> = lines.map(str::trim).collect();
    // The solver is free to choose the first tick; the others must be true.
    assert_eq!(rows.len(), 3, "{stdout}");
    assert!(rows[0].ends_with(",0"));
    assert_eq!(rows[1], "1,true,1");
    assert_eq!(rows[2], "2,true,2");
    // No note: the interpreter found the property false in the same step.
    assert!(!stdout.contains("note:") && !stdout.contains("internal error"));
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn prove_says_when_a_node_has_no_properties() {
    let output = lustre(&["prove", "ok.lus"]);
    assert_eq!(text(&output.stdout), "node `id` has no properties\n");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn prove_names_the_solvers_it_knows() {
    let output = lustre(&["prove", "count.lus", "--solver", "nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "error: unknown solver `nope`; the solvers are: z3, cvc5\n"
    );
}

/// As in Kind 2: an output of the node in a subrange is checked, and so is
/// the input of a called node; the inputs of the node are assumed.
#[test]
fn prove_checks_subranges_of_outputs_and_of_the_inputs_of_calls() {
    let output = lustre(&["prove", "gear.lus"]);
    let stdout = text(&output.stdout);
    assert!(
        stdout.contains("falsified  \"g in [1, 4]\" at gear.lus:7:62: false in step 4 of this run"),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "falsified  \"g in [1, 4]\" at gear.lus:2:15 in gear/next@268: false in step 0 of this run"
        ),
        "{stdout}"
    );
    // The counterexample keeps `shift` in its range.
    assert!(!stdout.contains(",9,"), "{stdout}");
}

/// As in Kind 2, a bound may read the inputs, also of the step before: the
/// range of an input is assumed with the bound's value in the same step.
#[test]
fn prove_reads_bounds_that_change_from_step_to_step() {
    let output = lustre(&["prove", "bounded.lus"]);
    let stdout = text(&output.stdout);
    for valid in [
        "valid      \"an assumed range is not empty\" at bounded.lus:8:3 (0-inductive)",
        "valid      \"y in [0, k]\" at bounded.lus:3:10 (0-inductive)",
        "valid      \"z in [0, (0 -> pre k)]\" at bounded.lus:3:37 (1-inductive)",
    ] {
        assert!(stdout.contains(valid), "{stdout}");
    }
    assert!(
        stdout.contains("falsified  \"w in [1, k]\" at bounded.lus:3:73: false in step 0"),
        "{stdout}"
    );
}

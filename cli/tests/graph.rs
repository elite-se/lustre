//! The state machines of nodes, found with a solver. These tests run the `z3`
//! binary, which must be on `PATH`.

use std::path::Path;
use std::process::{Command, Output};

fn lustre(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .expect("the lustre binary runs")
}

fn graph(args: &[&str]) -> String {
    let mut all = vec!["graph"];
    all.extend(args);
    let output = lustre(&all);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_crossing_has_four_states() {
    assert_eq!(
        graph(&["../core/tests/corpus/crossing.lus"]),
        "\
S1: requested = false, cars = green
S2: requested = true, cars = amber
S3: requested = true, cars = red
S4: requested = false, cars = red
start -> S1
S1 -> S1 [not button]
S1 -> S2 [button]
S2 -> S3
S3 -> S4 [button]
S3 -> S1 [not button]
S4 -> S1 [not button]
S4 -> S4 [button]
"
    );
}

/// ABRO calls EDGE once; nested, each is a machine over its own inputs.
#[test]
fn a_call_is_a_machine_of_its_own() {
    let nested = graph(&[
        "../core/tests/corpus/abro.lus",
        "--node",
        "ABRO",
        "--nested",
    ]);
    assert!(
        nested.contains("  S1 -> S1 [R or (not A and not B)]\n"),
        "{nested}"
    );
    assert!(
        nested.ends_with(
            "\
EDGE#1 : EDGE
  S1: X = false
  S2: X = true
  start -> S1 [not X]
  S1 -> S1 [not X]
  S1 -> S2 [X]
  S2 -> S1 [not X]
  S2 -> S2 [X]
"
        ),
        "{nested}"
    );
}

/// Integer inputs are not sampled: the solver gives the exact condition.
#[test]
fn integer_inputs_get_exact_guards() {
    let file = "../core/tests/corpus/kind2-web/RailroadController.lus";
    let flat = graph(&[file, "--node", "train_system"]);
    assert!(
        flat.contains("S1 -> S1 [choice_E <> 1 and choice_W <> 1]\n"),
        "{flat}"
    );
    assert!(
        flat.contains("S1 -> S3 [choice_E = 1 and choice_W = 1]\n"),
        "{flat}"
    );
    let nested = graph(&[file, "--node", "train_system", "--nested"]);
    assert!(nested.contains("train#2 : train\n"), "{nested}");
    assert!(nested.contains("  S1 -> S1 [choice <> 1]\n"), "{nested}");
    assert!(
        nested.contains("  S3 -> S1 [signal = green and choice = 2]\n"),
        "{nested}"
    );
}

#[test]
fn an_unbounded_counter_stops_at_the_limit() {
    let output = lustre(&["graph", "../core/tests/corpus/ticker.lus"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("S39 -> S40\n"), "{stdout}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "warning: incomplete: the node has more than 40 states\n"
    );
}

#[test]
fn a_run_never_breaks_an_assertion() {
    assert_eq!(
        graph(&["tests/data/assumed.lus"]),
        "\
S1: n = 0
S2: n = 1
S3: n = 2
start -> S1 [not stop]
S1 -> S2 [not stop]
S2 -> S3 [not stop]
S3 -> S1 [not stop]
"
    );
}

#[test]
fn a_part_that_depends_on_its_calls_says_so() {
    let nested = graph(&["tests/data/coupled.lus", "--nested"]);
    assert!(
        nested.starts_with(
            "outer\n  (also depends on what its calls remember)\n  S1: (count(go) = 2) = false\n"
        ),
        "{nested}"
    );
    assert!(
        nested.contains("count#1 : count\n  S1: n = 0\n"),
        "{nested}"
    );
}

/// A guard over a machine integer reads as the program writes it: signed,
/// with the comparison the right way round.
#[test]
fn machine_integer_guards_keep_their_sign() {
    let graph = graph(&["tests/data/nibble.lus"]);
    assert!(graph.contains("S1 -> S1 [step <= (int8 0)]\n"), "{graph}");
    assert!(graph.contains("S1 -> S2 [step > (int8 0)]\n"), "{graph}");
    assert!(graph.contains("S4: n = 3\n"), "{graph}");
}

/// An array of fixed size is one state value per element; `pre w[i - 1]`
/// keeps `w[0]`, and the element out of range keeps nothing.
#[test]
fn an_array_is_remembered_element_by_element() {
    assert_eq!(
        graph(&["tests/data/window.lus"]),
        "\
S1: w[0] = false
S2: w[0] = true
start -> S1 [not x]
start -> S2 [x]
S1 -> S1 [not x]
S1 -> S2 [x]
S2 -> S2 [x]
S2 -> S1 [not x]
"
    );
    let output = lustre(&["graph", "../core/tests/corpus/kind2-web/Array.lus"]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("depends on an input"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A record in the state is shown field by field, and a record input is
/// split into its fields in the guards.
#[test]
fn records_are_split_into_their_fields() {
    assert_eq!(
        graph(&["tests/data/lamp.lus"]),
        "\
S1: s.light = off, s.presses = false
S2: s.light = bright, s.presses = true
S3: s.light = dim, s.presses = true
S4: s.light = off, s.presses = true
start -> S1
S1 -> S1 [not c.press]
S1 -> S2 [c.press and c.level >= 6]
S1 -> S3 [c.press and c.level <= 5]
S2 -> S2 [not c.press]
S2 -> S4 [c.press]
S3 -> S3 [not c.press]
S3 -> S4 [c.press]
S4 -> S2 [c.press and c.level >= 6]
S4 -> S3 [c.press and c.level <= 5]
S4 -> S4 [not c.press]
"
    );
}

/// A small subrange input is listed value by value, like an enumeration, and
/// the node assumes it stays in its range.
#[test]
fn a_small_subrange_input_reads_as_its_values() {
    let flat = graph(&["../core/tests/corpus/gearbox.lus"]);
    assert!(flat.contains("S1 -> S2 [shift = 1 and clutch]\n"), "{flat}");
    assert!(
        flat.contains("S2 -> S2 [not clutch or shift = 0]\n"),
        "{flat}"
    );
    assert!(
        flat.contains("S5 -> S5 [shift <> -1 or not clutch]\n"),
        "{flat}"
    );
    assert_eq!(flat.matches(": g = ").count(), 5, "{flat}");
}

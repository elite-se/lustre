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
    let output = lustre(&["prove", "modulo.lus", "--sequential"]);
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
    let output = lustre(&[
        "prove",
        "modulo.lus",
        "--max-depth",
        "1",
        "--invariant-timeout",
        "0",
        "--no-invariant-templates",
    ]);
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
fn prove_finds_an_invariant_where_induction_stops() {
    let output = lustre(&[
        "prove",
        "modulo.lus",
        "--max-depth",
        "1",
        "--no-invariant-templates",
        "--sequential",
    ]);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(
        text(&output.stdout),
        "valid      \"bounded\" at modulo.lus:7:3 (by an inductive invariant)\n\
         valid      \"never negative\" at modulo.lus:8:3 (1-inductive)\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn invariants_from_templates_help_the_induction() {
    let output = lustre(&[
        "prove",
        "climb.lus",
        "--invariant-timeout",
        "0",
        "--sequential",
    ]);
    assert_eq!(
        text(&output.stdout),
        "valid      \"never -5\" at climb.lus:6:3 (4-inductive)\n"
    );
    let output = lustre(&[
        "prove",
        "climb.lus",
        "--invariant-timeout",
        "0",
        "--no-invariant-templates",
        "--max-depth",
        "10",
    ]);
    assert!(
        text(&output.stdout).starts_with("unknown    \"never -5\""),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn path_compression_cuts_the_loops_out_of_induction() {
    let only_induction = [
        "prove",
        "stuck.lus",
        "--sequential",
        "--invariant-timeout",
        "0",
        "--no-invariant-templates",
        "--max-depth",
        "10",
    ];
    let output = lustre(&only_induction);
    assert_eq!(
        text(&output.stdout),
        "valid      \"never 3\" at stuck.lus:7:3 (3-inductive)\n"
    );
    let output = lustre(&[&only_induction[..], &["--no-path-compression"]].concat());
    assert!(
        text(&output.stdout).starts_with("unknown    \"never 3\""),
        "{}",
        text(&output.stdout)
    );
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

/// As in Kind 2: a called node's assumptions are checked at the call and its
/// guarantees are checked too; an imported node's guarantees are assumed
/// while its assumptions hold. A node analysed with its contract assumes
/// the assumptions, and its contract alone must have one mode active.
#[test]
fn prove_checks_contracts_by_the_role_of_their_node() {
    let top = text(&lustre(&["prove", "contracts.lus"]).stdout);
    for line in [
        "falsified  \"at most 50\" at contracts.lus:23:3: false in step 0 of this run",
        "falsified  assumption at contracts.lus:11:3 in top/halve@465: false in step 0",
        "falsified  assumption at contracts.lus:5:3 in top/sensor@471: false in step 0",
        "valid      ensure of mode `zero` at contracts.lus:13:29 in top/halve@465 (0-inductive)",
        "reachable  mode `never` at contracts.lus:14:3 in top/halve@465: active in step 0 of a run",
    ] {
        assert!(top.contains(line), "{line}\n\n{top}");
    }
    let halve = text(&lustre(&["prove", "contracts.lus", "--node", "halve"]).stdout);
    for line in [
        "valid      guarantee at contracts.lus:12:3 (0-inductive)",
        "unreachable mode `never` at contracts.lus:14:3: active in no step of any run",
        "unreachable mode `never` at contracts.lus:14:3 (contract alone): active in no step",
        "falsified  one mode active at contracts.lus:10:1 (contract alone): false in step 0",
    ] {
        assert!(halve.contains(line), "{line}\n\n{halve}");
    }
}

/// As in Kind 2, a call that nothing checked reads is left out, with its
/// properties and assertions (feature `slicing`, on by default). Off, the
/// call's assertion holds and its property is checked.
#[test]
fn prove_slices_like_kind2_unless_told_not_to() {
    let sliced = text(&lustre(&["prove", "sliced.lus"]).stdout);
    assert!(
        sliced.starts_with("falsified  \"positive\" at sliced.lus:16:3"),
        "{sliced}"
    );
    assert!(!sliced.contains("f's own"), "{sliced}");

    let whole = text(&lustre(&["prove", "sliced.lus", "--feature", "slicing=off"]).stdout);
    assert!(
        whole.contains("valid      \"positive\" at sliced.lus:16:3"),
        "{whole}"
    );
    assert!(
        whole.contains("falsified  \"f's own\" at sliced.lus:7:3 in n/f@287"),
        "{whole}"
    );
}

/// As in Kind 2, the subrange of an output of the node analysed is left
/// unchecked where Kind 2's interval analysis narrows it: `y = 5` and `p.a`
/// (feature `subrange-candidates`, on by default). A local variable and an
/// unnarrowed field are checked.
#[test]
fn prove_leaves_narrowed_output_subranges_unchecked_like_kind2() {
    let kind2 = text(&lustre(&["prove", "candidates.lus"]).stdout);
    assert!(!kind2.contains("\"y in [0, 3]\""), "{kind2}");
    assert!(
        kind2.contains("falsified  \"p in the subranges of `pair`\" at candidates.lus:5:52"),
        "{kind2}"
    );
    assert!(
        kind2.contains("falsified  \"_z in [0, 3]\" at candidates.lus:7:3"),
        "{kind2}"
    );

    let all = text(
        &lustre(&[
            "prove",
            "candidates.lus",
            "--feature",
            "subrange-candidates=off",
        ])
        .stdout,
    );
    assert!(
        all.contains("falsified  \"y in [0, 3]\" at candidates.lus:5:25"),
        "{all}"
    );
}

/// Kind 2's small forms (`&&`, `||`, `==>`, `when c then a else b`, `param`,
/// `check invariant`) get Kind 2's verdicts, and the counterexample replays.
#[test]
fn the_small_forms_of_kind2_get_its_verdicts() {
    let output = lustre(&["prove", "small-forms.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let verdicts: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(|line| line.split(" at ").next().unwrap_or(line))
        .collect();
    assert_eq!(
        verdicts,
        [
            "valid      \"masks\"",
            "valid      \"constants\"",
            "valid      \"signed\"",
            "valid      \"tighter than *\"",
            "valid      \"lazy\"",
            "falsified  \"not every bit\"",
        ]
    );
    assert!(!stdout.contains("could not confirm"), "{stdout}");
    assert_eq!(output.status.code(), Some(1));
}

/// As in Kind 2: what a refinement type requires is assumed of the inputs of
/// the node analysed and of the outputs of an imported node, and checked of
/// the inputs of a call, ghosts and constants. Checked against Kind 2 3.0.0.
#[test]
fn refinement_types_are_assumed_and_checked_as_in_kind2() {
    let output = lustre(&["prove", "refinements.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let verdicts: Vec<String> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(|line| {
            // The call's place is an offset; the verdict and the line count.
            let line = line.split(" in main/").next().unwrap_or(line);
            line.split(": false in step")
                .next()
                .unwrap_or(line)
                .to_owned()
        })
        .collect();
    assert_eq!(
        verdicts,
        [
            "valid      \"positive reading\" at refinements.lus:22:3 (0-inductive)",
            "valid      \"x assumed\" at refinements.lus:23:3 (0-inductive)",
            "falsified  \"z\" at refinements.lus:24:3",
            "valid      guarantee at refinements.lus:18:3 (0-inductive)",
            "valid      \"n: Pos\" at refinements.lus:10:11",
            "falsified  \"n: Pos\" at refinements.lus:10:11",
            "falsified  \"doubled: Pos\" at refinements.lus:17:7",
            "falsified  \"constant offset\" at refinements.lus:6:7",
        ]
    );
    // The interpreter cannot run the imported node, so it confirms none of
    // these runs; the verdicts were compared with Kind 2's.
}

#[test]
fn any_choose_ascriptions_and_imported_functions_read_as_in_kind2() {
    let output = lustre(&["prove", "generated.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let verdicts: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(|line| line.split(": false in step").next().unwrap_or(line))
        .collect();
    // An imported function gives the same output for the same input, so
    // `choose` does; `any` does not. The ascription is checked where `c`
    // is read, and its result is not assumed.
    assert_eq!(
        verdicts,
        [
            "valid      \"above\" at generated.lus:12:3 (0-inductive)",
            "falsified  \"any changes\" at generated.lus:13:3",
            "valid      \"choose stays\" at generated.lus:14:3 (1-inductive)",
            "valid      \"same function\" at generated.lus:15:3 (0-inductive)",
            "valid      \"c\" at generated.lus:16:3 (0-inductive)",
            "falsified  \"(x : Pos)\" at generated.lus:11:7",
        ]
    );
}

#[test]
fn reachability_properties_read_as_in_kind2() {
    let output = lustre(&["prove", "reachable.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    // As in Kind 2, an unreachable property is a failure.
    assert_eq!(output.status.code(), Some(1));
    let stdout = text(&output.stdout);
    let verdicts: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .collect();
    // The bounds count the steps of the instance: `tick` steps where `go`
    // holds. Every verdict was compared with Kind 2's.
    assert_eq!(
        verdicts,
        [
            "reachable  \"two\" at reachable.lus:14:3: true in step 2 of this run",
            "unreachable property at reachable.lus:15:3: false in steps 0 to 3 of every run",
            "unreachable property at reachable.lus:16:3: false in every run from step 7 on",
            "reachable  property at reachable.lus:17:3: true in step 5 of this run",
            "valid      \"small\" at reachable.lus:18:3 (by an inductive invariant)",
            "reachable  guard of \"small\" at reachable.lus:18:33: true in step 0 of this run",
            "valid      \"never\" at reachable.lus:19:3 (1-inductive)",
            "unreachable guard of \"never\" at reachable.lus:19:33: false in every step of every run",
            "reachable  \"second\" at reachable.lus:6:3 in main/tick@373: true in step 2 of this run",
            "unreachable \"late\" at reachable.lus:7:3 in main/tick@373: false in step 3 of every run",
        ]
    );
    // The interpreter runs the witness of a property of the node analysed.
    let two = stdout
        .split("reachable  \"two\"")
        .nth(1)
        .and_then(|rest| rest.split("unreachable").next())
        .unwrap_or_default();
    assert!(!two.contains("note:"), "{stdout}");
}

#[test]
fn opaque_nodes_are_known_by_their_contracts_as_in_kind2() {
    let output = lustre(&["prove", "opaque.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let verdicts: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(|line| line.split(": false in step").next().unwrap_or(line))
        .collect();
    // A call of `next` knows its guarantee, not its body, and checks its
    // assumption; nothing of `clamp` but its guarantee and the subrange of
    // its output is known, and it is a function of its input. Every verdict
    // was compared with Kind 2's.
    assert_eq!(
        verdicts,
        [
            "valid      \"above\" at opaque.lus:21:3 (1-inductive)",
            "falsified  \"exact\" at opaque.lus:22:3",
            "valid      \"double\" at opaque.lus:23:3 (0-inductive)",
            "valid      \"in range\" at opaque.lus:24:3 (0-inductive)",
            "valid      \"same\" at opaque.lus:25:3 (0-inductive)",
            "valid      assumption \"positive\" at opaque.lus:4:13 in main/next@634 (0-inductive)",
            "valid      guarantee at opaque.lus:8:13 in main/twice@649 (0-inductive)",
        ]
    );
    // The interpreter runs the body that the proof leaves out.
    assert!(
        stdout.contains("the run calls `next`, which the proof knows by its contract alone"),
        "{stdout}"
    );
}

#[test]
fn tuples_and_updates_read_as_in_kind2() {
    let output = lustre(&["prove", "tuples.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let verdicts: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(|line| line.split(": false in step").next().unwrap_or(line))
        .collect();
    // The refinement type of a tuple's element is checked at the variable,
    // as in Kind 2. Kind 2 crashes on "anywhere"; the others agree.
    assert_eq!(
        verdicts,
        [
            "valid      \"moved\" at tuples.lus:13:3 (0-inductive)",
            "valid      \"set\" at tuples.lus:14:3 (0-inductive)",
            "valid      \"swapped\" at tuples.lus:15:3 (0-inductive)",
            "valid      \"anywhere\" at tuples.lus:17:3 (0-inductive)",
            "falsified  \"s: [Pos, bool]\" at tuples.lus:8:56",
        ]
    );
    // A tuple is written as a trace reads it, in the counterexample.
    assert!(stdout.contains(", true)"), "{stdout}");
}

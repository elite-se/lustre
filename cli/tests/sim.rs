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
fn sim_prints_one_row_per_step_and_reports_a_violated_property() {
    let output = lustre(&["sim", "count.lus", "--input", "count.csv"]);
    assert_eq!(
        text(&output.stdout),
        "step,tick,n\n0,true,0\n1,false,0\n2,true,1\n3,true,2\n"
    );
    assert_eq!(
        text(&output.stderr),
        "error: the property at count.lus:4:3 is false in step 3\n"
    );
    // A violated property is a definite bug, so the run fails.
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn sim_can_stop_before_the_end_of_the_input() {
    let output = lustre(&["sim", "count.lus", "--input", "count.csv", "--steps", "2"]);
    assert_eq!(text(&output.stdout), "step,tick,n\n0,true,0\n1,false,0\n");
    assert_eq!(
        text(&output.stderr),
        "the property at count.lus:4:3 holds in all 2 steps\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

/// Kind 2's simulator runs zero steps for a node without inputs and shows
/// empty outputs. Ours asks for the number of steps instead.
#[test]
fn sim_asks_for_the_number_of_steps_of_a_node_without_inputs() {
    let output = lustre(&["sim", "no-inputs.lus"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "error: node `tick` has no inputs, so the number of steps must be given\n"
    );

    let output = lustre(&["sim", "no-inputs.lus", "--steps", "3"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "step,n\n0,0\n1,1\n2,2\n");
}

#[test]
fn sim_does_not_run_a_program_with_errors() {
    let output = lustre(&["sim", "broken.lus", "--steps", "1"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).starts_with("error[E0002]"));
}

#[test]
fn sim_names_the_input_that_the_table_lacks() {
    let output = lustre(&["sim", "count.lus", "--input", "ok.lus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("no column for input `tick`"));
}

/// An input outside its subrange breaks what the node assumes, like a false
/// `assert`; the run goes on.
#[test]
fn sim_reports_an_input_outside_its_subrange() {
    let output = lustre(&["sim", "gear.lus", "--input", "gear.csv"]);
    assert_eq!(
        text(&output.stdout),
        "step,shift,up,g\n0,1,false,1\n1,9,false,4\n"
    );
    // After the warnings about `pre g` (W0205), which Kind 2 gives too.
    let stderr = text(&output.stderr);
    assert!(
        stderr.ends_with(
            "note: the assumption \"shift in [-1, 1]\" at gear.lus:7:11 is false in step 1; \
             the inputs are outside what the node assumes\n\
             \"g in [1, 4]\" at gear.lus:7:62 holds in all 2 steps\n"
        ),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(0));
}

/// A bound that reads an input is read in each step.
#[test]
fn sim_reads_bounds_in_each_step() {
    let output = lustre(&["sim", "bounded.lus", "--input", "bounded.csv"]);
    assert_eq!(
        text(&output.stdout),
        "step,k,x,y,z,w\n0,3,2,2,0,2\n1,1,2,2,2,2\n"
    );
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(
            "note: the assumption \"x in [0, k]\" at bounded.lus:2:22 is false in step 1"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("\"z in [0, (0 -> pre k)]\" at bounded.lus:3:37 holds in all 2 steps"),
        "{stderr}"
    );
    assert!(
        stderr.contains("error: \"w in [1, k]\" at bounded.lus:3:73 is false in step 1"),
        "{stderr}"
    );
}

/// The contract of the node run: its assumptions are about the inputs, its
/// guarantees and `ensure`s are properties of the run (here `-3 div 2` is
/// `-2`, once the assumption is broken). An imported node has no body to run.
#[test]
fn sim_checks_the_contract_of_the_node_it_runs() {
    let output = lustre(&[
        "sim",
        "contracts.lus",
        "--node",
        "halve",
        "--input",
        "halve.csv",
    ]);
    assert_eq!(
        text(&output.stderr),
        "note: the assumption at contracts.lus:11:3 is false in step 1; \
         the inputs are outside what the node assumes\n\
         error: the guarantee at contracts.lus:12:3 is false in step 1\n\
         the ensure of mode `zero` at contracts.lus:13:29 holds in all 2 steps\n"
    );
    let output = lustre(&[
        "sim",
        "contracts.lus",
        "--node",
        "top",
        "--input",
        "top.csv",
    ]);
    assert!(
        text(&output.stderr).contains("node `sensor` is imported: it has no body to run"),
        "{}",
        text(&output.stderr)
    );
}

/// The simulator checks the subranges that the prover checks: not `y`, nor
/// `p.a`, which Kind 2's interval analysis narrows; `p.b` from step 1.
#[test]
fn sim_leaves_narrowed_output_subranges_unchecked_like_kind2() {
    let output = lustre(&["sim", "candidates.lus", "--input", "candidates.csv"]);
    let stderr = text(&output.stderr);
    assert!(!stderr.contains("\"y in"), "{stderr}");
    assert!(
        stderr.contains(
            "error: \"p in the subranges of `pair`\" at candidates.lus:5:52 is false in step 1"
        ),
        "{stderr}"
    );
}

#[test]
fn sim_reports_what_a_run_reaches_and_fails_on_none() {
    let output = lustre(&["sim", "reachable.lus", "--input", "reachable.csv"]);
    assert_eq!(
        text(&output.stdout),
        "step,go,x,y,z\n0,true,1,0,0\n1,true,1,1,1\n2,false,-1,2,1\n3,true,1,3,2\n"
    );
    // A run that does not reach something breaks nothing.
    assert_eq!(
        text(&output.stderr),
        "\"two\" at reachable.lus:14:3 is reached in step 2
the property at reachable.lus:15:3 is not reached in these 4 steps
the property at reachable.lus:16:3 is not reached in these 4 steps
the property at reachable.lus:17:3 is not reached in these 4 steps
\"small\" at reachable.lus:18:3 holds in all 4 steps
the guard of \"small\" at reachable.lus:18:33 is reached in step 0
\"never\" at reachable.lus:19:3 holds in all 4 steps
the guard of \"never\" at reachable.lus:19:33 is not reached in these 4 steps
"
    );
    assert_eq!(output.status.code(), Some(0));
}

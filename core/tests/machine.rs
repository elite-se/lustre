//! The state machine that the prover checks, as the web app shows it.

use lustre_core::machine::{VariableKind, state_machine};
use lustre_core::{Dialect, Options, analyze};

fn machine_of(source: &str, node: &str) -> lustre_core::machine::StateMachine {
    let analysis = analyze(source, &Options::for_dialect(Dialect::Kind2));
    assert!(!analysis.has_errors(), "{:?}", analysis.diagnostics);
    state_machine(&analysis, node, source).expect("a state machine")
}

#[test]
fn a_called_node_is_inlined_with_its_own_variables() {
    let source = include_str!("corpus/counter.lus");
    let machine = machine_of(source, "counter_observer");
    assert_eq!(machine.instances.len(), 1);
    assert_eq!(machine.instances[0].name, "counter#1");
    assert_eq!(machine.instances[0].call, "20:15");
    let names: Vec<&str> = machine.variables.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "reset",
            "ok",
            "n",
            "full",
            "counter#1.reset",
            "counter#1.n",
            "counter#1.full",
            "counter#1.prev"
        ]
    );
    // The first state starts from 0; the transition counts on. The constant
    // `limit` is inlined, as the prover does.
    assert!(machine.initial.contains(&"counter#1.prev = 0".to_owned()));
    assert!(
        machine
            .initial
            .contains(&"counter#1.reset = reset".to_owned())
    );
    assert!(
        machine
            .transition
            .contains(&"counter#1.prev' = counter#1.n".to_owned())
    );
    assert!(machine.transition.contains(
        &"counter#1.n' = if counter#1.reset' then 0 else if counter#1.prev' >= 10 then 10 else counter#1.prev' + 1".to_owned()
    ));
    assert_eq!(machine.properties[1].initial, "reset => n = 0");
    assert_eq!(machine.properties[1].after, "reset' => n' = 0");
}

#[test]
fn an_open_first_value_of_pre_is_an_unknown() {
    let source = "node n(a: int) returns (x: int); let x = pre a * -2; tel";
    let machine = machine_of(source, "n");
    let unknown = machine
        .variables
        .iter()
        .find(|variable| variable.kind == VariableKind::Unknown)
        .expect("an unknown");
    assert_eq!(unknown.name, "_pre1");
    assert_eq!(
        unknown.note.as_deref(),
        Some("the value of `pre a` (at 1:42) in the first step, which is open")
    );
    assert_eq!(machine.initial, ["x = _pre1 * (-2)"]);
    assert_eq!(machine.transition, ["x' = a * (-2)"]);
}

#[test]
fn unary_minus_is_written_as_kind2_reads_it() {
    let source = "node n(a, b: int) returns (x, y, z: int); let x = -(a mod b); y = (-a) mod b; z = -(a + b); tel";
    let machine = machine_of(source, "n");
    assert_eq!(
        machine.initial,
        ["x = -a mod b", "y = (-a) mod b", "z = -(a + b)"]
    );
}

/// Conversions to machine integers read as the program writes them, not as
/// the bit vector operators that the solver gets.
#[test]
fn conversions_read_as_written() {
    let source = include_str!("corpus/checksum.lus");
    let machine = machine_of(source, "checksum");
    assert!(
        machine
            .transition
            .contains(&"byte' = (uint8 b')".to_owned()),
        "{:?}",
        machine.transition
    );
    assert!(
        machine
            .transition
            .contains(&"wide' = wide + (uint16 byte')".to_owned()),
        "{:?}",
        machine.transition
    );
    assert!(
        machine
            .transition
            .contains(&"high' = sum' rsh (uint8 7) = (uint8 1)".to_owned()),
        "{:?}",
        machine.transition
    );
}

/// An indexed definition reads element by element, with what the numbers
/// decide worked out.
#[test]
fn an_indexed_definition_reads_element_by_element() {
    let source = include_str!("corpus/window.lus");
    let machine = machine_of(source, "window");
    assert_eq!(
        machine.transition[..4],
        ["w'[0] = x'", "w'[1] = w[0]", "w'[2] = w[1]", "w'[3] = w[2]"]
    );
    assert_eq!(machine.initial[1], "w[1] = 0");
}

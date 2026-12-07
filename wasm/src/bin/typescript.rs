//! Writes the TypeScript declarations of everything that crosses into
//! JavaScript, generated from the Rust types:
//!
//! ```sh
//! cargo run -p lustre-wasm --features typescript --bin typescript -- ts/generated.ts
//! ```
//!
//! moon runs this as `wasm:types`; the file is not checked in.

use lustre_core::graph::{GraphState, PartGraph, Remembered, StateGraph, Transition};
use lustre_core::machine::{
    MachineInstance, MachineProperty, MachineVariable, StateMachine, VariableKind,
};
use lustre_core::report::*;
use lustre_wasm::{CheckResult, DialectInfo, FeatureInfo, NodeInfo, Param, Settings};
use ts_rs::{Config, TS};

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: typescript OUTPUT.ts");
        std::process::exit(2);
    };
    let config = Config::new();
    // Each type comes after the ones it uses.
    let declarations = [
        Place::decl(&config),
        SeverityReport::decl(&config),
        LabelReport::decl(&config),
        EditReport::decl(&config),
        FixReport::decl(&config),
        DiagnosticReport::decl(&config),
        ValueReport::decl(&config),
        RoleReport::decl(&config),
        ShapeReport::decl(&config),
        FieldShape::decl(&config),
        ColumnReport::decl(&config),
        TraceReport::decl(&config),
        PropertyRunReport::decl(&config),
        AssertionReport::decl(&config),
        RunReport::decl(&config),
        ReplayReport::decl(&config),
        VerdictReport::decl(&config),
        KindReport::decl(&config),
        OutcomeReport::decl(&config),
        MachineInstance::decl(&config),
        VariableKind::decl(&config),
        MachineVariable::decl(&config),
        MachineProperty::decl(&config),
        StateMachine::decl(&config),
        Remembered::decl(&config),
        GraphState::decl(&config),
        Transition::decl(&config),
        PartGraph::decl(&config),
        StateGraph::decl(&config),
        Settings::decl(&config),
        Param::decl(&config),
        NodeInfo::decl(&config),
        CheckResult::decl(&config),
        FeatureInfo::decl(&config),
        DialectInfo::decl(&config),
    ];
    let mut text = String::from(
        "// Generated from the Rust types by wasm/src/bin/typescript.rs. Do not edit.\n",
    );
    for declaration in declarations {
        text.push_str("\nexport ");
        text.push_str(declaration.trim());
        text.push('\n');
    }
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("error: cannot write {path}: {error}");
        std::process::exit(1);
    }
}

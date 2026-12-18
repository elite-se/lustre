//! Diagnostics, runs and proofs as plain data, for other programs: the CLI's
//! JSON output and the web app. Enabled by the `report` feature.
//!
//! The library returns Rust types; this is a presentation of them. Every place
//! in the source is given in its file, three ways, because each reader counts
//! differently: UTF-8 byte offsets (Rust), UTF-16 offsets (JavaScript strings,
//! and so the editor), and a line and column for people.
//!
//! With the `typescript` feature, every type here also has a TypeScript
//! declaration; the wasm package's tests write them to its TypeScript.

use serde::Serialize;
#[cfg(feature = "typescript")]
use ts_rs::TS;

use crate::prove::{Kind, Outcome, Replay, Verdict};
use crate::trace::{Role, Run, Trace};
use crate::types::Type;
use crate::value::Value;
use crate::{Diagnostic, Severity, Sources, Span};

/// A place in one file of the program, counted three ways from the start of
/// the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// The file given, or a file that it includes.
    pub file: String,
    /// UTF-8 byte offset of the start.
    pub start: usize,
    /// UTF-8 byte offset of the end.
    pub end: usize,
    /// UTF-16 offset of the start: what JavaScript strings count.
    pub start_utf16: usize,
    /// UTF-16 offset of the end.
    pub end_utf16: usize,
    /// One-based.
    pub line: usize,
    /// One-based, in characters.
    pub column: usize,
}

impl Place {
    pub fn of(span: Span, sources: &Sources) -> Place {
        let file = sources.file_at(span.start);
        let text = sources.file_text(file);
        let (start, end) = (span.start - file.start, span.end - file.start);
        let utf16 = |offset: usize| text[..offset].encode_utf16().count();
        let location = sources.locate(span);
        Place {
            file: file.name.clone(),
            start,
            end,
            start_utf16: utf16(start),
            end_utf16: utf16(end),
            line: location.line,
            column: location.column,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SeverityReport {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct LabelReport {
    pub place: Place,
    /// May be empty.
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct EditReport {
    /// The text to replace. An empty place inserts.
    pub place: Place,
    pub replacement: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct FixReport {
    pub message: String,
    pub edits: Vec<EditReport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct DiagnosticReport {
    pub severity: SeverityReport,
    /// A stable code such as `E0201`.
    pub code: String,
    pub message: String,
    /// Where the problem is.
    pub primary: LabelReport,
    /// Other places that help to understand it.
    pub secondary: Vec<LabelReport>,
    pub notes: Vec<String>,
    pub help: Vec<String>,
    pub fixes: Vec<FixReport>,
    /// The diagnostic as `lustre check` prints it, without colours.
    pub rendered: String,
}

impl DiagnosticReport {
    pub fn of(diagnostic: &Diagnostic, sources: &Sources) -> Self {
        let label = |label: &crate::Label| LabelReport {
            place: Place::of(label.span, sources),
            message: label.message.clone(),
        };
        DiagnosticReport {
            severity: match diagnostic.severity {
                Severity::Error => SeverityReport::Error,
                Severity::Warning => SeverityReport::Warning,
            },
            code: diagnostic.code.0.to_owned(),
            message: diagnostic.message.clone(),
            primary: label(&diagnostic.primary),
            secondary: diagnostic.secondary.iter().map(label).collect(),
            notes: diagnostic.notes.clone(),
            help: diagnostic.help.clone(),
            fixes: diagnostic
                .suggestions
                .iter()
                .map(|suggestion| FixReport {
                    message: suggestion.message.clone(),
                    edits: suggestion
                        .edits
                        .iter()
                        .map(|edit| EditReport {
                            place: Place::of(edit.span, sources),
                            replacement: edit.replacement.clone(),
                        })
                        .collect(),
                })
                .collect(),
            rendered: diagnostic.render_in(sources, crate::Style::Plain),
        }
    }

    pub fn all(diagnostics: &[Diagnostic], sources: &Sources) -> Vec<Self> {
        diagnostics
            .iter()
            .map(|diagnostic| Self::of(diagnostic, sources))
            .collect()
    }
}

/// A value in a trace. Numbers are text, because `int` is unbounded and `real`
/// exact: `"-3"`, `"0.25"`, `"1/3"`. `null` is no value, such as `pre` in the
/// first step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(untagged)]
pub enum ValueReport {
    Bool(bool),
    Number(String),
    Nil,
}

impl From<&Value> for ValueReport {
    fn from(value: &Value) -> Self {
        match value {
            Value::Bool(value) => ValueReport::Bool(*value),
            Value::Nil => ValueReport::Nil,
            other => ValueReport::Number(other.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum RoleReport {
    Input,
    Output,
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct ColumnReport {
    pub name: String,
    /// The Lustre type, such as `int`.
    #[serde(rename = "type")]
    #[cfg_attr(feature = "typescript", ts(rename = "type"))]
    pub ty: String,
    /// What the values look like.
    pub shape: ShapeReport,
    pub role: RoleReport,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct TraceReport {
    pub columns: Vec<ColumnReport>,
    /// One entry per step, counted from 0; within it, one value per column.
    pub steps: Vec<Vec<ValueReport>>,
}

impl From<&Trace> for TraceReport {
    fn from(trace: &Trace) -> Self {
        TraceReport {
            columns: trace
                .columns
                .iter()
                .map(|column| ColumnReport {
                    name: column.name.clone(),
                    ty: column.ty.to_string(),
                    shape: ShapeReport::of(&column.ty),
                    role: match column.role {
                        Role::Input => RoleReport::Input,
                        Role::Output => RoleReport::Output,
                        Role::Local => RoleReport::Local,
                    },
                })
                .collect(),
            steps: trace
                .steps
                .iter()
                .map(|values| values.iter().map(ValueReport::from).collect())
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct PropertyRunReport {
    pub place: Place,
    /// The name the property is given in the source, if any.
    pub name: Option<String>,
    pub kind: KindReport,
    /// The first step in which the property was false.
    pub violated_at: Option<usize>,
    /// For a reachability property: the first step in which what it looks
    /// for was true, among the steps it looks in.
    pub reached_at: Option<usize>,
    /// The first step in which the property had no value.
    pub undefined_at: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct AssertionReport {
    pub place: Place,
    /// For the subrange of an input: `x in [0, 10]`. For an assumption of
    /// the node's contract: its name, if it has one.
    pub name: Option<String>,
    /// Whether it is an assumption of the node's contract.
    pub contract: bool,
    /// The first step in which the assertion was false.
    pub step: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    /// The inputs, the outputs and the local variables of the node.
    pub trace: TraceReport,
    pub properties: Vec<PropertyRunReport>,
    pub failed_assertions: Vec<AssertionReport>,
}

impl RunReport {
    pub fn of(run: &Run, sources: &Sources) -> Self {
        RunReport {
            trace: (&run.trace).into(),
            properties: run
                .properties
                .iter()
                .map(|property| PropertyRunReport {
                    place: Place::of(property.span, sources),
                    name: property.name.clone(),
                    kind: (&property.kind).into(),
                    violated_at: property.violated_at,
                    reached_at: property.reached_at,
                    undefined_at: property.undefined_at,
                })
                .collect(),
            failed_assertions: run
                .failed_assertions
                .iter()
                .map(|assertion| AssertionReport {
                    place: Place::of(assertion.span, sources),
                    name: assertion.name.clone(),
                    contract: assertion.contract,
                    step: assertion.step,
                })
                .collect(),
        }
    }
}

/// Whether the interpreter agrees with a counterexample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum ReplayReport {
    /// It finds the property false in the same step.
    Confirmed,
    /// It cannot decide; the verdict's note says why.
    Undetermined,
    /// It finds the property true: the encoding or the interpreter is wrong.
    Contradicted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum VerdictReport {
    /// The property holds in every step of every run: `depth`-inductive, or,
    /// without a depth, implied by an inductive invariant.
    Valid { depth: Option<usize> },
    /// The property is false in step `step` of the run in `trace`.
    Falsified {
        step: usize,
        /// The inputs, the outputs and the local variables of the node.
        trace: TraceReport,
        replay: ReplayReport,
        /// Why the interpreter could not confirm the run, if it could not.
        note: Option<String>,
    },
    /// A mode is active, or what a reachability property looks for is true,
    /// in step `step` of the run in `trace`.
    Reachable {
        step: usize,
        trace: TraceReport,
        replay: ReplayReport,
        /// Why the interpreter could not confirm the run, if it could not.
        note: Option<String>,
    },
    /// A mode is active, or what a reachability property looks for is true,
    /// in no step of any run.
    Unreachable,
    /// Neither proved nor refuted.
    Unknown { reason: String },
}

/// What a property is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum KindReport {
    /// `check e;` or `--%PROPERTY e;`.
    Property,
    /// A variable of a subrange type stays in its range.
    Subrange,
    /// A variable of a refinement type satisfies its predicate.
    Refinement,
    /// An assumption of a called node's contract, checked at the call.
    Assumption,
    Guarantee,
    /// An `ensure` of a mode.
    Ensure {
        mode: String,
    },
    /// Whether a mode is active in some step.
    ModeReachable {
        mode: String,
    },
    /// One of the modes is active in every step.
    OneModeActive,
    /// `check reachable e;`: whether `e` is true in some step, one of the
    /// steps `first` to `last`, or from `first` on.
    Reachable {
        first: usize,
        last: Option<usize>,
    },
    /// The guard `q` of `check p provided q;`: whether `q` is true in some
    /// step.
    Guard,
}

impl From<&Kind> for KindReport {
    fn from(kind: &Kind) -> Self {
        match kind {
            Kind::Property => KindReport::Property,
            Kind::Subrange => KindReport::Subrange,
            Kind::Refinement => KindReport::Refinement,
            Kind::Assumption => KindReport::Assumption,
            Kind::Guarantee => KindReport::Guarantee,
            Kind::Ensure { mode } => KindReport::Ensure { mode: mode.clone() },
            Kind::ModeReachable { mode } => KindReport::ModeReachable { mode: mode.clone() },
            Kind::OneModeActive => KindReport::OneModeActive,
            Kind::Reachable { first, last } => KindReport::Reachable {
                first: *first,
                last: *last,
            },
            Kind::Guard => KindReport::Guard,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct OutcomeReport {
    pub node: String,
    pub place: Place,
    pub name: Option<String>,
    pub kind: KindReport,
    /// For an item of a contract: the contract, such as "contract `spec`".
    pub contract: Option<String>,
    /// Whether the node's contract was analysed alone, without its body.
    pub contract_alone: bool,
    /// For a property of a called node: the chain of calls to its instance.
    pub instance: Option<String>,
    pub verdict: VerdictReport,
}

impl OutcomeReport {
    pub fn of(node: &str, outcome: &Outcome, sources: &Sources) -> Self {
        let verdict = match &outcome.verdict {
            Verdict::Valid { depth } => VerdictReport::Valid { depth: *depth },
            Verdict::Reachable {
                step,
                trace,
                replay,
            } => {
                let (replay, note) = replay_report(replay);
                VerdictReport::Reachable {
                    step: *step,
                    trace: trace.into(),
                    replay,
                    note,
                }
            }
            Verdict::Unreachable => VerdictReport::Unreachable,
            Verdict::Unknown(reason) => VerdictReport::Unknown {
                reason: reason.clone(),
            },
            Verdict::Falsified {
                step,
                trace,
                replay,
            } => {
                let (replay, note) = replay_report(replay);
                VerdictReport::Falsified {
                    step: *step,
                    trace: trace.into(),
                    replay,
                    note,
                }
            }
        };
        OutcomeReport {
            node: node.to_owned(),
            place: Place::of(outcome.span, sources),
            name: outcome.name.clone(),
            kind: (&outcome.kind).into(),
            contract: outcome.contract.clone(),
            contract_alone: outcome.contract_alone,
            instance: outcome.instance.clone(),
            verdict,
        }
    }
}

fn replay_report(replay: &Replay) -> (ReplayReport, Option<String>) {
    match replay {
        Replay::Confirmed => (ReplayReport::Confirmed, None),
        Replay::Undetermined(reason) => (ReplayReport::Undetermined, Some(reason.clone())),
        Replay::Contradicted => (ReplayReport::Contradicted, None),
    }
}

/// What the values of a type look like, for a host that generates or edits
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ShapeReport {
    Bool,
    Int,
    /// An `int` meant to stay between two bounds; `None` for an open side.
    /// A bound is a number, or the name of the constant input that gives it,
    /// or the bound as written.
    Subrange {
        low: Option<String>,
        high: Option<String>,
    },
    Real,
    Machine {
        signed: bool,
        bits: u32,
    },
    /// The values in declaration order.
    Enum {
        variants: Vec<String>,
    },
    /// `size` is a number, or the name of the constant input that gives it,
    /// or the size as written, such as `(n + 1)`.
    Array {
        element: Box<ShapeReport>,
        size: String,
    },
    /// The fields in declaration order.
    Record {
        fields: Vec<FieldShape>,
    },
    /// `[int, bool]`: the elements in order.
    Tuple {
        elements: Vec<ShapeReport>,
    },
    /// An abstract type, or the several values of a call: no value can be
    /// written for it.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct FieldShape {
    pub name: String,
    pub shape: ShapeReport,
}

impl ShapeReport {
    pub fn of(ty: &Type) -> ShapeReport {
        match ty {
            Type::Bool => ShapeReport::Bool,
            Type::Int => ShapeReport::Int,
            Type::Subrange(range) => ShapeReport::Subrange {
                low: range.low.as_ref().map(ToString::to_string),
                high: range.high.as_ref().map(ToString::to_string),
            },
            Type::Real => ShapeReport::Real,
            Type::Machine(machine) => ShapeReport::Machine {
                signed: machine.signed,
                bits: machine.bits,
            },
            Type::Enum(enumeration) => ShapeReport::Enum {
                variants: enumeration.variants.clone(),
            },
            Type::Array(element, size) => ShapeReport::Array {
                element: Box::new(ShapeReport::of(element)),
                size: size.to_string(),
            },
            Type::Record(tuple) if tuple.tuple => ShapeReport::Tuple {
                elements: tuple
                    .fields
                    .iter()
                    .map(|(_, ty)| ShapeReport::of(ty))
                    .collect(),
            },
            Type::Record(record) => ShapeReport::Record {
                fields: record
                    .fields
                    .iter()
                    .map(|(name, ty)| FieldShape {
                        name: name.clone(),
                        shape: ShapeReport::of(ty),
                    })
                    .collect(),
            },
            Type::Abstract(_) | Type::Tuple(_) | Type::Error => ShapeReport::Other,
        }
    }
}

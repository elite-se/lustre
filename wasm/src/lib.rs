//! The JavaScript-facing API of the toolchain.
//!
//! Every function takes and returns JSON text, which the TypeScript wrapper in
//! `ts/` parses. The shapes are those of `lustre_core::report` and of the
//! types below; `src/bin/typescript.rs` writes their TypeScript declarations.
//!
//! `prove` needs a solver. The host passes a function that opens a session:
//! an object with `exchange(command: string): Promise<string>`, which sends
//! one SMT-LIB command and resolves to the reply, and `close(): void`. The web
//! app opens sessions on Z3 compiled to WebAssembly.

use std::collections::BTreeMap;

use js_sys::{Function, Promise, Reflect};
use lustre_core::prove::{ProveOptions, SessionRole, prove as prove_node};
use lustre_core::report::{DiagnosticReport, OutcomeReport, RunReport, ShapeReport};
use lustre_core::smt::{SolverError, SolverSession};
use lustre_core::trace::{nodes_to_prove, root_nodes, simulate as simulate_node};
use lustre_core::{Analysis, Dialect, Included, Includes, Options, Sources, analyze_files, text};
use serde::{Deserialize, Serialize};
#[cfg(feature = "typescript")]
use ts_rs::TS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// The name of the program when the settings give none.
const FILE: &str = "input.lus";

/// How to read the program: the dialect, its feature flags, and the other
/// programs that it may include.
#[derive(Default, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(default)]
pub struct Settings {
    /// Default: `kind2`.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub dialect: Option<String>,
    /// Feature name to on (`true`) or off (`false`).
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub features: Option<BTreeMap<String, bool>>,
    /// The program's name: places in it are reported with it, and its
    /// includes are found from it. Default: `input.lus`.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub name: Option<String>,
    /// The programs that `include` may name, by name. `include "lib.lus"`
    /// reads the program named `lib.lus`, or else the one named `lib`.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub files: Option<BTreeMap<String, String>>,
}

/// An input or an output of a node.
#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct Param {
    pub name: String,
    /// The Lustre type, such as `int`.
    #[serde(rename = "type")]
    #[cfg_attr(feature = "typescript", ts(rename = "type"))]
    pub ty: String,
    /// What the values look like.
    pub shape: ShapeReport,
    /// An input declared `const`: its value is the same in every step.
    pub constant: bool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct NodeInfo {
    pub name: String,
    pub inputs: Vec<Param>,
    pub outputs: Vec<Param>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub diagnostics: Vec<DiagnosticReport>,
    /// Empty if the program has errors.
    pub nodes: Vec<NodeInfo>,
    /// The nodes that no other node calls.
    pub root_nodes: Vec<String>,
    /// The nodes whose properties `prove` checks when no node is named.
    pub provable: Vec<String>,
}

/// Reads and checks `source` with its settings.
fn read(source: &str, settings: &str) -> Result<Analysis, JsError> {
    let settings: Settings = if settings.trim().is_empty() {
        Settings::default()
    } else {
        serde_json::from_str(settings)
            .map_err(|error| JsError::new(&format!("settings: {error}")))?
    };
    let name = settings.name.clone().unwrap_or_else(|| FILE.to_owned());
    let mut files = settings.files.clone().unwrap_or_default();
    // As with Kind 2, a program can include itself.
    files
        .entry(name.clone())
        .or_insert_with(|| source.to_owned());
    let options = options(settings)?;
    Ok(analyze_files(
        Sources::new(name, source),
        &Programs { files },
        &options,
    ))
}

fn options(settings: Settings) -> Result<Options, JsError> {
    let dialect = match settings.dialect.as_deref() {
        None => Dialect::default(),
        Some(name) => Dialect::from_name(name)
            .ok_or_else(|| JsError::new(&format!("unknown dialect `{name}`")))?,
    };
    let mut options = Options::for_dialect(dialect);
    for (name, enabled) in settings.features.unwrap_or_default() {
        options
            .set_feature(&name, enabled)
            .map_err(|error| JsError::new(&error.to_string()))?;
    }
    Ok(options)
}

/// Checks a program. Returns a `CheckResult`: the problems found, and the
/// nodes with their inputs and outputs, which the host needs to offer
/// simulation and proof.
#[wasm_bindgen]
pub fn check(source: &str, settings: &str) -> Result<String, JsError> {
    let analysis = read(source, settings)?;
    let usable = !analysis.has_errors();
    let params = |params: &[(String, lustre_core::Type)], constant: &[bool]| -> Vec<Param> {
        params
            .iter()
            .enumerate()
            .map(|(index, (name, ty))| Param {
                name: name.clone(),
                ty: ty.to_string(),
                shape: ShapeReport::of(ty),
                constant: constant.get(index).copied().unwrap_or(false),
            })
            .collect()
    };
    let result = CheckResult {
        diagnostics: DiagnosticReport::all(&analysis.diagnostics, &analysis.sources),
        nodes: if usable {
            analysis
                .symbols
                .nodes
                .iter()
                .filter(|(name, _)| !lustre_core::is_generated(name))
                .map(|(name, signature)| NodeInfo {
                    name: name.clone(),
                    inputs: params(&signature.inputs, &signature.constant_inputs),
                    outputs: params(&signature.outputs, &[]),
                })
                .collect()
        } else {
            Vec::new()
        },
        root_nodes: if usable {
            root_nodes(&analysis)
        } else {
            Vec::new()
        },
        provable: if usable {
            nodes_to_prove(&analysis)
        } else {
            Vec::new()
        },
    };
    Ok(serde_json::to_string(&result).expect("a report serializes"))
}

/// Runs `node` on a CSV table of inputs, for `steps` steps if given. Returns
/// a run report.
#[wasm_bindgen]
pub fn simulate(
    source: &str,
    settings: &str,
    node: &str,
    inputs: &str,
    steps: Option<usize>,
) -> Result<String, JsError> {
    let analysis = usable(source, settings)?;
    let signature = analysis
        .symbols
        .nodes
        .get(node)
        .ok_or_else(|| JsError::new(&format!("the program has no node `{node}`")))?;
    let inputs = if signature.inputs.is_empty() {
        Vec::new()
    } else {
        text::read_inputs(signature, inputs)
            .map_err(|error| JsError::new(&format!("inputs: {error}")))?
    };
    let run = simulate_node(&analysis, node, &inputs, steps, &BTreeMap::new())
        .map_err(|error| JsError::new(&error.message))?;
    Ok(
        serde_json::to_string(&RunReport::of(&run, &analysis.sources))
            .expect("a report serializes"),
    )
}

/// Proves the properties of `node`, or of the nodes that Kind 2 would analyse
/// if `node` is not given. `open_session(node, role)` is called for each
/// engine, with the role `"base"` or `"step"`, and for each query that looks
/// for invariants, with the role `"invariant"`. With `parallel`, the engines
/// run at once, and so may the calls of their sessions; otherwise no two
/// sessions are busy at once. Resolves to a list of outcome reports.
#[wasm_bindgen]
pub async fn prove(
    source: String,
    settings: String,
    node: Option<String>,
    max_depth: usize,
    parallel: bool,
    open_session: Function,
) -> Result<String, JsError> {
    let analysis = usable(&source, &settings)?;
    let nodes = match node {
        Some(node) => vec![node],
        None => nodes_to_prove(&analysis),
    };
    let options = ProveOptions {
        max_depth,
        parallel,
        ..ProveOptions::default()
    };
    let mut reports = Vec::new();
    for node in nodes {
        let open = |role: SessionRole| {
            JsSession::open(&open_session, &node, role.name())
                .map_err(|_| SolverError("cannot open a solver session".to_owned()))
        };
        let outcomes = prove_node(&analysis, &node, &open, &options)
            .await
            .map_err(|error| JsError::new(&format!("node `{node}`: {error}")))?;
        reports.extend(
            outcomes
                .iter()
                .map(|outcome| OutcomeReport::of(&node, outcome, &analysis.sources)),
        );
    }
    Ok(serde_json::to_string(&reports).expect("a report serializes"))
}

/// The state machine of `node` with every call inlined, as the prover sees
/// it. Returns a `StateMachine`.
#[wasm_bindgen]
pub fn state_machine(source: &str, settings: &str, node: &str) -> Result<String, JsError> {
    let analysis = usable(source, settings)?;
    let machine = lustre_core::machine::state_machine(&analysis, node)
        .map_err(|error| JsError::new(&format!("node `{node}`: {error}")))?;
    Ok(serde_json::to_string(&machine).expect("a state machine serializes"))
}

/// The states of `node` that runs reach, with the inputs that lead from one
/// to the next, found with a solver. `open_session(node, role)` is called
/// twice, with the roles `"graph"` and `"guards"`. Resolves to a
/// `StateGraph`.
#[wasm_bindgen]
pub async fn state_graph(
    source: String,
    settings: String,
    node: String,
    open_session: Function,
) -> Result<String, JsError> {
    let analysis = usable(&source, &settings)?;
    let explore = JsSession::open(&open_session, &node, "graph")?;
    let simplify = JsSession::open(&open_session, &node, "guards")?;
    let graph =
        lustre_core::graph::state_graph(&analysis, &node, explore, simplify, &Default::default())
            .await
            .map_err(|error| JsError::new(&format!("node `{node}`: {error}")))?;
    Ok(serde_json::to_string(&graph).expect("a state graph serializes"))
}

/// The long-form explanation of a diagnostic code, or `undefined`.
#[wasm_bindgen]
pub fn explain(code: &str) -> Option<String> {
    lustre_core::explain(code).map(|explanation| explanation.text.to_owned())
}

/// A dialect with its feature flags, for a settings menu.
#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct DialectInfo {
    pub name: String,
    pub description: String,
    pub features: Vec<FeatureInfo>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct FeatureInfo {
    pub name: String,
    pub description: String,
    /// Whether it is on unless switched.
    pub default: bool,
}

/// Every dialect, with its feature flags. Returns a list of `DialectInfo`.
#[wasm_bindgen]
pub fn dialects() -> String {
    let dialects: Vec<DialectInfo> = Dialect::ALL
        .iter()
        .map(|dialect| DialectInfo {
            name: dialect.name().to_owned(),
            description: dialect.description().to_owned(),
            features: Options::features_of(*dialect)
                .into_iter()
                .map(|feature| FeatureInfo {
                    name: feature.name.to_owned(),
                    description: feature.description.to_owned(),
                    default: feature.default,
                })
                .collect(),
        })
        .collect();
    serde_json::to_string(&dialects).expect("a report serializes")
}

fn usable(source: &str, settings: &str) -> Result<Analysis, JsError> {
    let analysis = read(source, settings)?;
    if analysis.has_errors() {
        return Err(JsError::new("the program has errors"));
    }
    Ok(analysis)
}

/// The programs open in the host, which `include` reads.
struct Programs {
    files: BTreeMap<String, String>,
}

impl Includes for Programs {
    fn read(&self, from: &str, path: &str) -> Result<Included, String> {
        // Names may contain `/`: a path is read from the "directory" of the
        // name of the program that includes it.
        let mut parts: Vec<&str> = if path.starts_with('/') {
            Vec::new()
        } else {
            from.split('/').collect()
        };
        parts.pop();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                part => parts.push(part),
            }
        }
        let resolved = parts.join("/");
        let candidates = [Some(resolved.as_str()), resolved.strip_suffix(".lus")];
        for name in candidates.into_iter().flatten() {
            if let Some(text) = self.files.get(name) {
                return Ok(Included {
                    key: name.to_owned(),
                    name: name.to_owned(),
                    text: text.clone(),
                });
            }
        }
        let names: Vec<String> = candidates
            .into_iter()
            .flatten()
            .map(|name| format!("`{name}`"))
            .collect();
        Err(format!("no program named {} is open", names.join(" or ")))
    }
}

/// A solver session that the host implements in JavaScript.
struct JsSession {
    session: JsValue,
    exchange: Function,
    /// The session's optional `note(text)`, which hears what each check asks.
    note: Option<Function>,
}

impl JsSession {
    /// Calls `open_session(node, role)`, where `role` says what the session
    /// is for: `"base"`, `"step"`, `"invariant"`, `"graph"` or `"guards"`.
    fn open(open_session: &Function, node: &str, role: &str) -> Result<Self, JsError> {
        let session = open_session
            .call2(
                &JsValue::NULL,
                &JsValue::from_str(node),
                &JsValue::from_str(role),
            )
            .map_err(|error| {
                JsError::new(&format!(
                    "cannot open a solver session: {}",
                    describe(&error)
                ))
            })?;
        let exchange = Reflect::get(&session, &JsValue::from_str("exchange"))
            .ok()
            .and_then(|exchange| exchange.dyn_into::<Function>().ok())
            .ok_or_else(|| JsError::new("a solver session has no `exchange` function"))?;
        let note = Reflect::get(&session, &JsValue::from_str("note"))
            .ok()
            .and_then(|note| note.dyn_into::<Function>().ok());
        Ok(Self {
            session,
            exchange,
            note,
        })
    }
}

impl SolverSession for JsSession {
    async fn exchange(&mut self, command: &str) -> Result<String, SolverError> {
        let reply = self
            .exchange
            .call1(&self.session, &JsValue::from_str(command))
            .map_err(|error| SolverError(describe(&error)))?;
        let reply = JsFuture::from(Promise::resolve(&reply))
            .await
            .map_err(|error| SolverError(describe(&error)))?;
        reply
            .as_string()
            .ok_or_else(|| SolverError("the solver's reply is not a string".to_owned()))
    }

    fn note(&mut self, text: &str) {
        if let Some(note) = &self.note {
            let _ = note.call1(&self.session, &JsValue::from_str(text));
        }
    }
}

impl Drop for JsSession {
    fn drop(&mut self) {
        let close = Reflect::get(&self.session, &JsValue::from_str("close"))
            .ok()
            .and_then(|close| close.dyn_into::<Function>().ok());
        if let Some(close) = close {
            let _ = close.call0(&self.session);
        }
    }
}

fn describe(error: &JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            Reflect::get(error, &JsValue::from_str("message"))
                .ok()
                .and_then(|message| message.as_string())
        })
        .unwrap_or_else(|| format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn check_reports_problems_and_nodes() {
        let report: serde_json::Value = serde_json::from_str(
            &check("node n(x: int) returns (y: int); let y = x; tel", "").unwrap(),
        )
        .unwrap();
        assert_eq!(report["diagnostics"].as_array().unwrap().len(), 0);
        assert_eq!(report["rootNodes"][0], "n");
        assert_eq!(report["nodes"][0]["inputs"][0]["type"], "int");

        let report: serde_json::Value = serde_json::from_str(
            &check("node n(x: int) returns (y: int); let y = x tel", "").unwrap(),
        )
        .unwrap();
        assert_eq!(report["diagnostics"][0]["code"], "E0002");
        assert_eq!(report["diagnostics"][0]["severity"], "error");
        assert!(report["nodes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn settings_switch_features_of_the_dialect() {
        let source = "node n(x: int) returns (y: int); let y = 0 fby x; tel";
        let with = |settings: &str| -> serde_json::Value {
            serde_json::from_str(&check(source, settings).unwrap()).unwrap()
        };
        assert_eq!(with("")["diagnostics"][0]["code"], "E0102");
        assert!(
            with(r#"{"features": {"fby": true}}"#)["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

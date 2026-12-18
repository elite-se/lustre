//! Contracts of nodes, as in Kind 2: what a node assumes of its inputs, and
//! what it guarantees while the assumptions hold.
//!
//! Every contract is kept as a node without a body that has the contract:
//! one declared on its own, `contract c(x: int) returns (y: int)`, with the
//! contract's inputs and outputs; the contract of a node, with the node's.
//! A node then has its contract as an instance of its own, like a call that
//! is given the node's inputs and outputs; importing a contract works the
//! same way. So the contract's ghosts never meet the node's local variables.
//!
//! What a contract item does depends on the node it belongs to, as in Kind 2
//! 3.0.0 with its default options:
//!
//! | | assumption | guarantee, `ensure` | mode reachable | one mode active |
//! |---|---|---|---|---|
//! | the node analysed | assumed | checked | checked | |
//! | the same, contract alone | assumed | assumed | checked | checked |
//! | a called node | checked at the call | checked | checked | |
//! | a called `imported` node | checked at the call | assumed while the assumptions have held | | |
//!
//! "The contract alone" is a second analysis of a node whose contract has
//! modes: its outputs are free, and only the contract constrains them.

use std::collections::BTreeMap;

use lustre_parser::Span;
use lustre_parser::ast;

/// Every contract of a program, as nodes without a body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contracts {
    /// By the node's name: [`key`] for a contract declared on its own,
    /// [`key_of`] for the contract of a node.
    pub nodes: BTreeMap<String, ast::Node>,
    /// For each node with a contract, by the node's name: the node's inputs
    /// and outputs as expressions, which its contract's parameters stand for.
    pub arguments: BTreeMap<String, Vec<ast::Expr>>,
}

impl Contracts {
    pub fn of(program: &ast::Program) -> Self {
        let mut contracts = Contracts::default();
        for contract in program.contracts() {
            let node = without_body(
                ast::NodeKind::Node,
                key(&contract.name.name),
                contract.name.span,
                &contract.inputs,
                &contract.outputs,
                &contract.contract,
            );
            contracts.nodes.insert(node.name.name.clone(), node);
        }
        for node in program.nodes() {
            let Some(contract) = &node.contract else {
                continue;
            };
            let mut own = without_body(
                node.kind,
                key_of(&node.name.name),
                contract.span,
                &node.inputs,
                &node.outputs,
                contract,
            );
            // What the types of the ghosts require goes with the ghosts.
            own.constraints = node
                .constraints
                .iter()
                .filter(|constraint| constraint.role == ast::Role::Ghost)
                .cloned()
                .collect();
            contracts.nodes.insert(own.name.name.clone(), own);
            let arguments = node
                .inputs
                .iter()
                .chain(&node.outputs)
                .map(|decl| ast::Expr {
                    kind: ast::ExprKind::Name(decl.name.name.clone()),
                    span: decl.name.span,
                })
                .collect();
            contracts
                .arguments
                .insert(node.name.name.clone(), arguments);
        }
        contracts
    }

    /// The contract declared on its own as `name`.
    pub fn declared(&self, name: &str) -> Option<&ast::Node> {
        self.nodes.get(&key(name))
    }

    /// The contract of node `name`, with what its parameters stand for.
    pub fn of_node(&self, name: &str) -> Option<(&ast::Node, &[ast::Expr])> {
        Some((
            self.nodes.get(&key_of(name))?,
            self.arguments.get(name)?.as_slice(),
        ))
    }

    /// The names of the contracts declared on their own.
    pub fn declared_names(&self) -> Vec<&str> {
        self.nodes
            .keys()
            .filter_map(|key| {
                key.strip_prefix("contract ")
                    .filter(|rest| !rest.starts_with("of "))
            })
            .collect()
    }
}

/// The name of the node that stands for contract `name`. No identifier
/// contains a space, so it clashes with no node.
pub fn key(name: &str) -> String {
    format!("contract {name}")
}

/// The name of the node that stands for the contract of node `node`.
pub fn key_of(node: &str) -> String {
    format!("contract of {node}")
}

/// Whether `name` is the name of a node that stands for a contract.
pub fn is_contract(name: &str) -> bool {
    name.contains(' ')
}

/// How to name the contract that `name` stands for, to a user.
pub fn describe(name: &str) -> String {
    match name.strip_prefix("contract of ") {
        Some(node) => format!("the contract of `{node}`"),
        None => format!(
            "contract `{}`",
            name.strip_prefix("contract ").unwrap_or(name)
        ),
    }
}

fn without_body(
    kind: ast::NodeKind,
    name: String,
    span: Span,
    inputs: &[ast::VarDecl],
    outputs: &[ast::VarDecl],
    contract: &ast::Contract,
) -> ast::Node {
    ast::Node {
        kind,
        name: ast::Ident { name, span },
        inputs: inputs.to_vec(),
        outputs: outputs.to_vec(),
        locals: Vec::new(),
        constants: Vec::new(),
        body: Vec::new(),
        is_main: false,
        imported: true,
        opaque: false,
        contract: Some(contract.clone()),
        constraints: Vec::new(),
        span: contract.span,
    }
}

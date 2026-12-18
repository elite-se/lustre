//! The nodes Kind 2 generates for three expressions (`lustreGenNodes.ml`),
//! each replaced with a call of its node:
//!
//! - `any { v: T | p }`: an imported node whose contract guarantees `p` of
//!   its output `v`, so that it may give another value in every step;
//! - `choose { v: T | p }`: the same, an imported function, which gives the
//!   same value for the same inputs, in every step: an imported function is
//!   an uninterpreted function;
//! - `(e : T)`: a function from `e`, an input of type `T`, to the same value
//!   of the type without its refinements. So `T` is required of `e` as of
//!   the input of every call, where a property reads it.
//!
//! The inputs of a generated node are also the variables of the node that
//! the predicates read.

use std::collections::BTreeMap;

use crate::{Analysis, Diagnostic, Span, ast, codes};

pub(crate) fn generate(program: &mut ast::Program, diagnostics: &mut Vec<Diagnostic>) {
    let aliases: BTreeMap<String, ast::Type> = program
        .declarations
        .iter()
        .filter_map(|declaration| match declaration {
            ast::Declaration::Type(ty) => Some((ty.name.name.clone(), ty.definition.clone()?)),
            _ => None,
        })
        .collect();
    let mut generated = Vec::new();
    let mut count = 0;
    for declaration in &mut program.declarations {
        let ast::Declaration::Node(node) = declaration else {
            continue;
        };
        let mut variables: BTreeMap<String, ast::VarDecl> = node
            .inputs
            .iter()
            .chain(&node.outputs)
            .chain(&node.locals)
            .map(|decl| (decl.name.name.clone(), decl.clone()))
            .collect();
        for ghost in node.contract.iter().flat_map(|contract| contract.ghosts()) {
            if let Some(ty) = &ghost.ty {
                variables.insert(ghost.name.name.clone(), variable(&ghost.name, ty, false));
            }
        }
        // A constant of the node is a constant input of the generated one.
        for constant in &node.constants {
            if let Some(ty) = &constant.ty {
                variables.insert(
                    constant.name.name.clone(),
                    variable(&constant.name, ty, true),
                );
            }
        }
        let mut generator = Generator {
            node: node.name.name.clone(),
            function: node.kind == ast::NodeKind::Function,
            variables,
            aliases: &aliases,
            generated: &mut generated,
            count: &mut count,
            diagnostics: &mut *diagnostics,
        };
        for item in &mut node.body {
            match item {
                ast::Item::Equation(equation) => generator.expr(&mut equation.rhs),
                ast::Item::Assert(assert) => generator.expr(&mut assert.expr),
                ast::Item::Property(property) => generator.expr(&mut property.expr),
            }
        }
        for constant in &mut node.constants {
            if let Some(value) = &mut constant.value {
                generator.expr(value);
            }
        }
        if let Some(contract) = &mut node.contract {
            for item in &mut contract.items {
                match item {
                    ast::ContractItem::Ghost(ghost) => generator.expr(&mut ghost.value),
                    ast::ContractItem::Assume(condition)
                    | ast::ContractItem::Guarantee(condition) => {
                        generator.expr(&mut condition.expr);
                    }
                    ast::ContractItem::Mode(mode) => {
                        for condition in mode.requires.iter_mut().chain(&mut mode.ensures) {
                            generator.expr(&mut condition.expr);
                        }
                    }
                    ast::ContractItem::Import(import) => {
                        for argument in &mut import.arguments {
                            generator.expr(argument);
                        }
                    }
                    ast::ContractItem::AssumptionVars(_) => {}
                }
            }
        }
    }
    program
        .declarations
        .extend(generated.into_iter().map(ast::Declaration::Node));
}

struct Generator<'a> {
    node: String,
    function: bool,
    /// The variables and constants of the node, as declared.
    variables: BTreeMap<String, ast::VarDecl>,
    /// The definitions of the named types.
    aliases: &'a BTreeMap<String, ast::Type>,
    generated: &'a mut Vec<ast::Node>,
    count: &'a mut usize,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Generator<'_> {
    fn expr(&mut self, expr: &mut ast::Expr) {
        for child in expr.children_mut() {
            self.expr(child);
        }
        let span = expr.span;
        match std::mem::replace(&mut expr.kind, ast::ExprKind::Error) {
            ast::ExprKind::Any {
                choose,
                variable,
                ty,
                predicate,
            } => expr.kind = self.any(span, choose, variable, *ty, predicate.map(|p| *p)),
            ast::ExprKind::Ascription { expr: value, ty } => {
                expr.kind = self.ascription(span, *value, *ty);
            }
            kind => expr.kind = kind,
        }
    }

    fn any(
        &mut self,
        span: Span,
        choose: bool,
        output: ast::Ident,
        ty: ast::Type,
        predicate: Option<ast::Expr>,
    ) -> ast::ExprKind {
        if !choose && self.function {
            self.diagnostics.push(
                Diagnostic::error(codes::STATE_IN_FUNCTION, "a function has no `any`", span)
                    .label("may give another value in every step")
                    .note("as in Kind 2, a function gives the same outputs for the same inputs")
                    .suggest(
                        "use `choose`, which does",
                        Span::new(span.start, span.start + 3),
                        "choose",
                    ),
            );
        }
        let mut inputs = Vec::new();
        if let Some(predicate) = &predicate {
            self.read(predicate, &output.name, &mut inputs);
        }
        let kind = if choose { "choose" } else { "any" };
        let name = self.name(kind, span);
        let contract = predicate.map(|predicate| ast::Contract {
            span: predicate.span,
            items: vec![ast::ContractItem::Guarantee(ast::Condition {
                name: None,
                weakly: false,
                span: predicate.span,
                expr: predicate,
            })],
        });
        self.generated.push(ast::Node {
            // In a function, a function also after the error: no cascade.
            kind: if choose || self.function {
                ast::NodeKind::Function
            } else {
                ast::NodeKind::Node
            },
            name: name.clone(),
            inputs: self.parameters(&inputs),
            outputs: vec![variable(&output, &ty, false)],
            locals: Vec::new(),
            constants: Vec::new(),
            body: Vec::new(),
            is_main: false,
            imported: true,
            opaque: false,
            contract,
            constraints: Vec::new(),
            span,
        });
        call(name, Vec::new(), &inputs)
    }

    fn ascription(&mut self, span: Span, value: ast::Expr, ty: ast::Type) -> ast::ExprKind {
        let mut inputs = Vec::new();
        self.read_type(&ty, &mut inputs);
        let name = self.name("ascription", span);
        // The input stands at the `(`: a place of its own, where its check
        // is reported, as Kind 2 reports it.
        let at = Span::new(span.start, span.start + 1);
        let input = ast::Ident {
            name: "ascribed".to_owned(),
            span: at,
        };
        let output = ast::Ident {
            name: "value".to_owned(),
            span: at,
        };
        let mut parameters = vec![variable(&input, &ty, false)];
        parameters.extend(self.parameters(&inputs));
        self.generated.push(ast::Node {
            kind: ast::NodeKind::Function,
            name: name.clone(),
            inputs: parameters,
            outputs: vec![variable(&output, &self.plain(&ty, 0), false)],
            locals: Vec::new(),
            constants: Vec::new(),
            body: vec![ast::Item::Equation(ast::Equation {
                lhs: vec![output],
                indices: Vec::new(),
                rhs: ast::Expr {
                    kind: ast::ExprKind::Name(input.name),
                    span: at,
                },
                span,
            })],
            is_main: false,
            imported: false,
            opaque: false,
            contract: None,
            constraints: Vec::new(),
            span,
        });
        call(name, vec![value], &inputs)
    }

    /// A name that clashes with none: `~` stands in no identifier.
    fn name(&mut self, kind: &str, span: Span) -> ast::Ident {
        *self.count += 1;
        ast::Ident {
            name: format!("{kind}~{}~{}", self.node, self.count),
            span,
        }
    }

    /// The variables of the node that `expr` reads, but `bound`, into
    /// `inputs`, each where it first stands.
    fn read(&self, expr: &ast::Expr, bound: &str, inputs: &mut Vec<(String, Span)>) {
        expr.walk(&mut |part| {
            if let ast::ExprKind::Name(name) = &part.kind
                && name != bound
                && self.variables.contains_key(name)
                && !inputs.iter().any(|(known, _)| known == name)
            {
                inputs.push((name.clone(), part.span));
            }
        });
        inputs.sort_by(|(a, _), (b, _)| a.cmp(b));
    }

    /// The variables of the node that the predicates and sizes of `ty` read.
    fn read_type(&self, ty: &ast::Type, inputs: &mut Vec<(String, Span)>) {
        match &ty.kind {
            ast::TypeKind::Refinement {
                variable,
                base,
                predicate,
            } => {
                self.read_type(base, inputs);
                self.read(predicate, &variable.name, inputs);
            }
            ast::TypeKind::Array(element, size) => {
                self.read_type(element, inputs);
                self.read(size, "", inputs);
            }
            ast::TypeKind::Record(fields) => {
                for (_, field) in fields {
                    self.read_type(field, inputs);
                }
            }
            ast::TypeKind::Tuple(elements) => {
                for element in elements {
                    self.read_type(element, inputs);
                }
            }
            _ => {}
        }
    }

    /// The type without refinements and subranges, through the named types,
    /// as Kind 2 gives it to what an ascription passes on: so that nothing
    /// checks it again. A named record or enumeration stays named.
    fn plain(&self, ty: &ast::Type, depth: usize) -> ast::Type {
        let kind = match &ty.kind {
            // An alias may name itself, which the typechecker reports.
            _ if depth > 64 => return ty.clone(),
            ast::TypeKind::Refinement { base, .. } => return self.plain(base, depth + 1),
            ast::TypeKind::Subrange(..) => ast::TypeKind::Int,
            ast::TypeKind::Named(name) => match self.aliases.get(name) {
                Some(definition)
                    if !matches!(
                        definition.kind,
                        ast::TypeKind::Record(_) | ast::TypeKind::Enum(_)
                    ) =>
                {
                    return self.plain(definition, depth + 1);
                }
                _ => return ty.clone(),
            },
            ast::TypeKind::Array(element, size) => {
                ast::TypeKind::Array(Box::new(self.plain(element, depth + 1)), size.clone())
            }
            ast::TypeKind::Tuple(elements) => ast::TypeKind::Tuple(
                elements
                    .iter()
                    .map(|element| self.plain(element, depth + 1))
                    .collect(),
            ),
            _ => return ty.clone(),
        };
        ast::Type {
            kind,
            span: ty.span,
        }
    }

    fn parameters(&self, inputs: &[(String, Span)]) -> Vec<ast::VarDecl> {
        inputs
            .iter()
            .map(|(input, at)| {
                let declared = &self.variables[input];
                let name = ast::Ident {
                    name: input.clone(),
                    span: *at,
                };
                variable(&name, &declared.ty, declared.constant)
            })
            .collect()
    }
}

fn variable(name: &ast::Ident, ty: &ast::Type, constant: bool) -> ast::VarDecl {
    ast::VarDecl {
        name: name.clone(),
        ty: ty.clone(),
        constant,
    }
}

/// A call of `callee` with `first`, and then the variables `inputs`, as
/// arguments.
fn call(callee: ast::Ident, first: Vec<ast::Expr>, inputs: &[(String, Span)]) -> ast::ExprKind {
    let mut args = first;
    args.extend(inputs.iter().map(|(input, at)| ast::Expr {
        kind: ast::ExprKind::Name(input.clone()),
        span: *at,
    }));
    ast::ExprKind::Call {
        callee,
        args,
        clock: None,
    }
}

/// `any`, `choose` or `(e : T)`, for a node this pass generated: how people
/// wrote it.
pub(crate) fn written(node: &str) -> Option<&'static str> {
    if node.starts_with("any~") {
        Some("`any`")
    } else if node.starts_with("choose~") {
        Some("`choose`")
    } else if node.starts_with("ascription~") {
        Some("a type ascription")
    } else {
        None
    }
}

/// `(x - 1 : Pos)`, as written, for the function generated for an
/// ascription: the name of the check of its input.
pub(crate) fn ascription_text(analysis: &Analysis, node: &ast::Node) -> Option<String> {
    if !node.name.name.starts_with("ascription~") {
        return None;
    }
    let text: Vec<&str> = node
        .span
        .text(analysis.sources.text())
        .split_whitespace()
        .collect();
    Some(text.join(" "))
}

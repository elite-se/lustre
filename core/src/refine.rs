//! What refinement types require, as Kind 2 reads them: for each variable
//! whose type is `subtype { v: T | p }`, or is made of one, the predicate `p`
//! with the variable in place of `v` (`lustreAstNormalizer.ml`). Through an
//! alias, a record field or an array element, the variable is `r.a` or
//! `a[0]`, `a[1]`, ...; a refinement of a refinement requires both.
//!
//! The predicates become expressions of the node, [`ast::Node::constraints`],
//! which the prover and the interpreter read as Kind 2 does: those of the
//! inputs of the node analysed are assumed, every other one is checked, as
//! for subranges.
//!
//! A predicate written once may be required of several variables. Each copy
//! after the first gets a place of its own, in a copy of its text added to
//! [`Sources`]: later passes key what they know of an expression by its
//! place, such as the memory of a `pre`.

use std::collections::{BTreeMap, HashSet};

use crate::{Analysis, Diagnostic, Sources, Span, ast, codes};

pub(crate) fn generate(
    program: &mut ast::Program,
    sources: &mut Sources,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut generator = Generator {
        aliases: BTreeMap::new(),
        sizes: BTreeMap::new(),
        sources,
        diagnostics,
        used: HashSet::new(),
    };
    for declaration in &program.declarations {
        match declaration {
            ast::Declaration::Type(ty) => {
                if let Some(definition) = &ty.definition {
                    generator
                        .aliases
                        .insert(ty.name.name.clone(), definition.clone());
                }
            }
            ast::Declaration::Const(constant) => {
                if let Some(ast::Expr {
                    kind: ast::ExprKind::Int(value),
                    ..
                }) = &constant.value
                    && let Ok(value) = value.parse()
                {
                    generator.sizes.insert(constant.name.name.clone(), value);
                }
            }
            _ => {}
        }
    }
    for alias in generator.aliases.clone().values() {
        generator.check_alias(alias);
    }

    let mut constants = Vec::new();
    for constant in program.constants() {
        if let Some(ty) = &constant.ty {
            constants.extend(generator.constraints(&constant.name, ty, ast::Role::Constant));
        }
    }
    program.constraints = constants;
    for declaration in &mut program.declarations {
        let ast::Declaration::Node(node) = declaration else {
            continue;
        };
        let mut constraints = Vec::new();
        let groups = [
            (&node.inputs, ast::Role::Input),
            (&node.outputs, ast::Role::Output),
            (&node.locals, ast::Role::Local),
        ];
        for (decls, role) in groups {
            for decl in decls {
                constraints.extend(generator.constraints(&decl.name, &decl.ty, role));
            }
        }
        for ghost in node.contract.iter().flat_map(|contract| contract.ghosts()) {
            if let Some(ty) = &ghost.ty {
                constraints.extend(generator.constraints(&ghost.name, ty, ast::Role::Ghost));
            }
        }
        node.constraints = constraints;
    }
}

struct Generator<'a> {
    /// The definitions of the named types.
    aliases: BTreeMap<String, ast::Type>,
    /// The global constants whose value is an integer: array sizes.
    sizes: BTreeMap<String, i64>,
    sources: &'a mut Sources,
    diagnostics: &'a mut Vec<Diagnostic>,
    /// The predicates required of some variable already, by place.
    used: HashSet<Span>,
}

impl Generator<'_> {
    fn constraints(
        &mut self,
        variable: &ast::Ident,
        ty: &ast::Type,
        role: ast::Role,
    ) -> Vec<ast::Constraint> {
        let value = ast::Expr {
            kind: ast::ExprKind::Name(variable.name.clone()),
            span: variable.span,
        };
        let mut exprs = Vec::new();
        self.collect(ty, &value, &mut exprs, 0);
        exprs
            .into_iter()
            .map(|expr| ast::Constraint {
                variable: variable.clone(),
                role,
                expr,
            })
            .collect()
    }

    /// What `ty` requires of `value`, into `out`.
    fn collect(
        &mut self,
        ty: &ast::Type,
        value: &ast::Expr,
        out: &mut Vec<ast::Expr>,
        depth: usize,
    ) {
        // An alias may name itself, which the typechecker reports.
        if depth > 64 {
            return;
        }
        match &ty.kind {
            ast::TypeKind::Refinement {
                variable,
                base,
                predicate,
            } => {
                self.collect(base, value, out, depth + 1);
                let mut predicate = self.copy(predicate, &variable.name);
                substitute(&mut predicate, &variable.name, value);
                out.push(predicate);
            }
            ast::TypeKind::Named(name) => {
                if let Some(definition) = self.aliases.get(name).cloned() {
                    self.collect(&definition, value, out, depth + 1);
                }
            }
            // `r.a` stands at the field's declaration, `a[0]` at the element
            // type: places apart from that of `r` and `a`.
            ast::TypeKind::Record(fields) => {
                for (field, field_type) in fields {
                    let read = ast::Expr {
                        kind: ast::ExprKind::Field {
                            record: Box::new(value.clone()),
                            field: field.clone(),
                        },
                        span: field.span,
                    };
                    self.collect(field_type, &read, out, depth + 1);
                }
            }
            // `t[0]` stands at the element's type.
            ast::TypeKind::Tuple(elements) => {
                for (at, element) in elements.iter().enumerate() {
                    let read = ast::Expr {
                        kind: ast::ExprKind::Index {
                            array: Box::new(value.clone()),
                            index: Box::new(ast::Expr {
                                kind: ast::ExprKind::Int(at.to_string()),
                                span: element.span,
                            }),
                        },
                        span: element.span,
                    };
                    self.collect(element, &read, out, depth + 1);
                }
            }
            ast::TypeKind::Array(element, size) => {
                if !self.requires(element, depth + 1) {
                    return;
                }
                let Some(count) = self.size(size) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            lustre_parser::codes::UNSUPPORTED,
                            "the elements of this array have a refinement type, and its size \
                             is not known",
                            ty.span,
                        )
                        .label("not supported yet")
                        .note("Kind 2 requires the predicate of every element, a quantified constraint")
                        .help("give the array a size that is a number, or a constant with one"),
                    );
                    return;
                };
                for at in 0..count.max(0) {
                    let element_value = ast::Expr {
                        kind: ast::ExprKind::Index {
                            array: Box::new(value.clone()),
                            index: Box::new(ast::Expr {
                                kind: ast::ExprKind::Int(at.to_string()),
                                span: size.span,
                            }),
                        },
                        span: element.span,
                    };
                    self.collect(element, &element_value, out, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// Whether `ty` requires anything of a value.
    fn requires(&self, ty: &ast::Type, depth: usize) -> bool {
        if depth > 64 {
            return false;
        }
        match &ty.kind {
            ast::TypeKind::Refinement { .. } => true,
            ast::TypeKind::Named(name) => self
                .aliases
                .get(name)
                .is_some_and(|definition| self.requires(definition, depth + 1)),
            ast::TypeKind::Record(fields) => fields
                .iter()
                .any(|(_, field)| self.requires(field, depth + 1)),
            ast::TypeKind::Tuple(elements) => elements
                .iter()
                .any(|element| self.requires(element, depth + 1)),
            ast::TypeKind::Array(element, _) => self.requires(element, depth + 1),
            _ => false,
        }
    }

    /// The predicate, at its own place if a variable required it already.
    fn copy(&mut self, predicate: &ast::Expr, variable: &str) -> ast::Expr {
        let mut predicate = predicate.clone();
        if self.used.insert(predicate.span) {
            return predicate;
        }
        let text = predicate.span.text(self.sources.text()).to_owned();
        let name = format!(
            "{} (the predicate of `{variable}`, again)",
            self.sources.file_at(predicate.span.start).name
        );
        let file = self.sources.add(name, &text);
        let start = self.sources.files()[file].start;
        predicate.shift_spans(start - predicate.span.start);
        predicate
    }

    fn size(&self, size: &ast::Expr) -> Option<i64> {
        match &size.kind {
            ast::ExprKind::Int(value) => value.parse().ok(),
            ast::ExprKind::Name(name) => self.sizes.get(name).copied(),
            _ => None,
        }
    }

    /// A named refinement type is global: its predicate reads its own
    /// variable, constants and nothing of a node.
    fn check_alias(&mut self, ty: &ast::Type) {
        match &ty.kind {
            ast::TypeKind::Refinement {
                variable,
                base,
                predicate,
            } => {
                self.check_alias(base);
                let mut outside = Vec::new();
                predicate.walk(&mut |expr| {
                    if let ast::ExprKind::Name(name) = &expr.kind
                        && *name != variable.name
                    {
                        outside.push((name.clone(), expr.span));
                    }
                });
                for (name, span) in outside {
                    // Constants and the values of enumerations are fine; the
                    // typechecker resolves them in the node.
                    if self.sizes.contains_key(&name) || self.is_global(&name) {
                        continue;
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::UNKNOWN_NAME,
                            format!("`{name}` is not a constant"),
                            span,
                        )
                        .label("read by a named type")
                        .note(format!(
                            "the predicate of a named type reads its variable `{}` and constants",
                            variable.name
                        ))
                        .help("refine the type of the variable itself, `x: T | p`, to read other variables"),
                    );
                }
            }
            ast::TypeKind::Array(element, _) => self.check_alias(element),
            ast::TypeKind::Record(fields) => {
                for (_, field) in fields {
                    self.check_alias(field);
                }
            }
            ast::TypeKind::Tuple(elements) => {
                for element in elements {
                    self.check_alias(element);
                }
            }
            _ => {}
        }
    }

    fn is_global(&self, name: &str) -> bool {
        self.aliases.values().any(|ty| match &ty.kind {
            ast::TypeKind::Enum(variants) => variants.iter().any(|variant| variant.name == name),
            _ => false,
        })
    }
}

/// Writes `value` for `variable` in `expr`. The copy takes the place of the
/// name it replaces; what is inside it keeps its own.
fn substitute(expr: &mut ast::Expr, variable: &str, value: &ast::Expr) {
    if let ast::ExprKind::Name(name) = &expr.kind
        && name == variable
    {
        let span = expr.span;
        *expr = value.clone();
        expr.span = span;
        return;
    }
    for child in expr.children_mut() {
        substitute(child, variable, value);
    }
}

/// `x: Pos`, or `x: int | x > 0`: a variable of `node` and its type as
/// written, the name of what its type requires.
pub(crate) fn name(analysis: &Analysis, node: &ast::Node, variable: &ast::Ident) -> String {
    if let Some(text) = crate::generated::ascription_text(analysis, node) {
        return text;
    }
    let declared = node
        .inputs
        .iter()
        .chain(&node.outputs)
        .chain(&node.locals)
        .find(|decl| decl.name.span == variable.span)
        .map(|decl| decl.ty.span)
        .or_else(|| {
            node.contract
                .iter()
                .flat_map(|contract| contract.ghosts())
                .find(|ghost| ghost.name.span == variable.span)
                .and_then(|ghost| ghost.ty.as_ref().map(|ty| ty.span))
        });
    match declared {
        Some(span) => {
            let text: Vec<&str> = span
                .text(analysis.sources.text())
                .split_whitespace()
                .collect();
            format!("{}: {}", variable.name, text.join(" "))
        }
        None => variable.name.clone(),
    }
}

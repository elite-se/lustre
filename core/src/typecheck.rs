//! Name resolution and typechecking.
//!
//! The rules follow Kind 2: `int` and `real` never mix, every output and local
//! variable has exactly one equation, declarations may come in any order, and
//! a function keeps no state.
//!
//! An expression with an error gets the type [`Type::Error`], which is
//! compatible with everything. One mistake is therefore reported once.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};

use crate::Options;
use crate::contract::{self, Contracts};
use crate::kind2::{Feature, feature_is_off};
use crate::types::{Enum, Range, Record, Size, Type};
use crate::{Diagnostic, Span, codes};

/// What later stages need to know about a node, beyond its syntax.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub kind: ast::NodeKind,
    pub inputs: Vec<(String, Type)>,
    /// For each input, whether it is declared `const`.
    pub constant_inputs: Vec<bool>,
    pub outputs: Vec<(String, Type)>,
    /// Where the name is declared.
    pub span: Span,
}

impl Signature {
    /// The type of a call: the output's type, or a tuple of several.
    fn result(&self) -> Type {
        match self.outputs.as_slice() {
            [(_, only)] => only.clone(),
            outputs => Type::Tuple(outputs.iter().map(|(_, ty)| ty.clone()).collect()),
        }
    }
}

/// The resolved names of a program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbols {
    pub nodes: BTreeMap<String, Signature>,
    /// Global constants and their types.
    pub constants: BTreeMap<String, Type>,
    /// The type of every variable and local constant, per node.
    pub variables: BTreeMap<String, BTreeMap<String, Type>>,
    /// Each value of an enumeration and the enumeration it belongs to.
    pub variants: BTreeMap<String, Enum>,
    /// The type of every expression in a node, by its place.
    pub expressions: HashMap<Span, Type>,
    /// The indices that name a field, by place, with the field: `f` in
    /// `r[f := x]`, `0` in `t[0]` and `t[0 := x]` for a tuple `t`. See
    /// [`resolve_fields`].
    pub fields: HashMap<Span, String>,
}

pub(crate) fn check(
    program: &ast::Program,
    contracts: &Contracts,
    options: &Options,
    source: &str,
    out: &mut Vec<Diagnostic>,
) -> Symbols {
    let mut checker = Checker {
        out,
        source,
        options,
        duplicates: BTreeMap::new(),
        in_merge: 0,
        contracts,
        modes: None,
        constant_values: BTreeMap::new(),
        expressions: HashMap::new(),
        fields: HashMap::new(),
        resolving: Vec::new(),
        cyclic: BTreeSet::new(),
        types: BTreeMap::new(),
        constants: BTreeMap::new(),
        variants: BTreeMap::new(),
        nodes: BTreeMap::new(),
    };
    checker.declare_globals(program);
    // What the refinement types of the global constants require.
    for constraint in &program.constraints {
        let found = checker.infer(&constraint.expr, None, Context::Constant);
        if !Type::Bool.accepts(&found) {
            checker.mismatch(
                &Type::Bool,
                &found,
                &constraint.expr,
                Some((
                    constraint.variable.span,
                    "the predicate of this constant's type",
                )),
            );
        }
    }
    let variables = checker.check_bodies(program);
    Symbols {
        nodes: checker.nodes,
        constants: checker
            .constants
            .into_iter()
            .map(|(name, constant)| (name, constant.ty))
            .collect(),
        variables,
        variants: checker
            .variants
            .into_iter()
            .map(|(name, variant)| (name, variant.ty))
            .collect(),
        expressions: checker.expressions,
        fields: checker.fields,
    }
}

/// Makes the indices that name a field fields: `t[0]` for a tuple `t` reads
/// its field `0`, and `f` in `r[f := x]` reads no variable. Only the
/// typechecker can tell; what comes after sees fields alone.
pub(crate) fn resolve_fields(program: &mut ast::Program, fields: &HashMap<Span, String>) {
    fn resolve(expr: &mut ast::Expr, fields: &HashMap<Span, String>) {
        for child in expr.children_mut() {
            resolve(child, fields);
        }
        match &mut expr.kind {
            ExprKind::Index { array, index } if fields.contains_key(&index.span) => {
                let field = ast::Ident {
                    name: fields[&index.span].clone(),
                    span: index.span,
                };
                let record = std::mem::replace(
                    array,
                    Box::new(ast::Expr {
                        kind: ExprKind::Error,
                        span: index.span,
                    }),
                );
                expr.kind = ExprKind::Field { record, field };
            }
            ExprKind::Update { assignments, .. } => {
                for assignment in assignments {
                    if let ast::Target::Index(at) = &assignment.target
                        && let Some(field) = fields.get(&at.span)
                    {
                        assignment.target = ast::Target::Field(ast::Ident {
                            name: field.clone(),
                            span: at.span,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    program.for_each_root_mut(&mut |expr| resolve(expr, fields));
}

struct TypeDef {
    /// `None` for an abstract type.
    definition: Option<ast::Type>,
    span: Span,
}

struct Constant {
    ty: Type,
    span: Span,
}

/// A value of an enumeration.
struct Variant {
    ty: Enum,
    span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VarKind {
    Input,
    /// An input declared `const`: read-only like an input, and usable where a
    /// constant is required.
    ConstantInput,
    Output,
    Local,
    Constant,
    /// The index of an indexed definition, `i` in `A[i] = e`.
    Index,
    /// A ghost variable or constant of a contract.
    Ghost,
}

#[derive(Clone)]
struct Var {
    ty: Type,
    kind: VarKind,
    span: Span,
}

/// The names visible inside one node.
struct Scope<'a> {
    node: &'a ast::Node,
    vars: BTreeMap<String, Var>,
}

/// The modes of a contract, and the contracts it imports, whose modes are
/// `::c::m`.
#[derive(Clone)]
struct ModeScope {
    modes: Vec<String>,
    imports: Vec<String>,
}

impl ModeScope {
    fn of(contract: &ast::Contract) -> Self {
        ModeScope {
            modes: contract
                .modes()
                .map(|mode| mode.name.name.clone())
                .collect(),
            imports: contract
                .imports()
                .map(|import| import.contract.name.clone())
                .collect(),
        }
    }
}

/// Where an expression stands, which decides what it may contain.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Node,
    /// No `pre`, `->`, `fby` or calls to nodes.
    Function,
    /// No variables.
    Constant,
}

struct Checker<'a> {
    out: &'a mut Vec<Diagnostic>,
    /// The program's text, to tell where it has parentheses.
    source: &'a str,
    options: &'a Options,
    /// For a record type that declares a field more than once (feature
    /// `duplicate-fields`): the types of the later declarations, by record
    /// and field. The record type itself keeps the first.
    duplicates: BTreeMap<(String, String), Vec<ast::Type>>,
    /// How many cases of `merge` the expression being checked is inside.
    in_merge: usize,
    /// Every contract, as a node without a body.
    contracts: &'a Contracts,
    /// The modes that `::m` may name: those of the contract being checked.
    /// `None` outside a contract.
    modes: Option<ModeScope>,
    /// The value of each global constant that has one, for array sizes.
    constant_values: BTreeMap<String, ast::Expr>,
    /// The type of every expression checked so far, by its place.
    expressions: HashMap<Span, Type>,
    /// The indices that name a field, by place, with the field.
    fields: HashMap<Span, String>,
    /// The record types being resolved, to stop at one that contains itself.
    resolving: Vec<String>,
    /// The record types on a cycle that is reported already.
    cyclic: BTreeSet<String>,
    types: BTreeMap<String, TypeDef>,
    constants: BTreeMap<String, Constant>,
    variants: BTreeMap<String, Variant>,
    nodes: BTreeMap<String, Signature>,
}

impl Checker<'_> {
    // ---- declarations -----------------------------------------------------

    fn declare_globals(&mut self, program: &ast::Program) {
        for constant in program.constants() {
            if let Some(value) = &constant.value {
                self.constant_values
                    .entry(constant.name.name.clone())
                    .or_insert_with(|| value.clone());
            }
        }
        for declaration in &program.declarations {
            match declaration {
                // Replaced by the declarations of the file when it was read.
                ast::Declaration::Include(_) => {}
                ast::Declaration::Type(ty) => {
                    if let Some(first) = self.types.get(&ty.name.name) {
                        self.already_declared("type", &ty.name, first.span);
                    } else {
                        self.declare_variants(ty);
                        self.check_fields(ty);
                        self.types.insert(
                            ty.name.name.clone(),
                            TypeDef {
                                definition: ty.definition.clone(),
                                span: ty.name.span,
                            },
                        );
                    }
                }
                ast::Declaration::Const(_)
                | ast::Declaration::Node(_)
                | ast::Declaration::Contract(_) => {}
            }
        }
        // Contracts have names of their own, apart from the nodes.
        let mut contract_names: BTreeMap<&str, Span> = BTreeMap::new();
        for contract in program.contracts() {
            if let Some(first) = contract_names.insert(&contract.name.name, contract.name.span) {
                self.already_declared("contract", &contract.name, first);
            }
        }
        // Every record type, used or not, must not contain itself.
        let records: Vec<(String, Span)> = self
            .types
            .iter()
            .filter(|(_, def)| {
                matches!(
                    def.definition,
                    Some(ast::Type {
                        kind: ast::TypeKind::Record(_),
                        ..
                    })
                )
            })
            .map(|(name, def)| (name.clone(), def.span))
            .collect();
        for (name, span) in records {
            self.record(&name, span);
        }

        // Constants and signatures need the types, so they come second.
        for constant in program.constants() {
            if let Some(first) = self.constants.get(&constant.name.name) {
                self.already_declared("constant", &constant.name, first.span);
                continue;
            }
            if let Some(variant) = self.variants.get(&constant.name.name) {
                let first = variant.span;
                self.already_declared("name", &constant.name, first);
                continue;
            }
            let ty = self.constant_type(constant, None);
            self.constants.insert(
                constant.name.name.clone(),
                Constant {
                    ty,
                    span: constant.name.span,
                },
            );
        }
        // Sizes and bounds may use the constants, so they come third.
        for declaration in &program.declarations {
            match declaration {
                ast::Declaration::Type(ast::TypeDecl {
                    definition: Some(definition),
                    ..
                }) => self.check_type(definition, None),
                ast::Declaration::Const(ast::ConstDecl { ty: Some(ty), .. }) => {
                    self.check_type(ty, None);
                }
                _ => {}
            }
        }
        for node in program.nodes() {
            if let Some(first) = self.nodes.get(&node.name.name) {
                self.already_declared("node", &node.name, first.span);
                continue;
            }
            let params = |checker: &mut Self, decls: &[ast::VarDecl]| -> Vec<(String, Type)> {
                decls
                    .iter()
                    .map(|decl| (decl.name.name.clone(), checker.resolve(&decl.ty)))
                    .collect()
            };
            let signature = Signature {
                kind: node.kind,
                inputs: params(self, &node.inputs),
                constant_inputs: node.inputs.iter().map(|decl| decl.constant).collect(),
                outputs: params(self, &node.outputs),
                span: node.name.span,
            };
            self.nodes.insert(node.name.name.clone(), signature);
        }
    }

    /// The fields of a record have different names.
    fn check_fields(&mut self, ty: &ast::TypeDecl) {
        let Some(ast::Type {
            kind: ast::TypeKind::Record(fields),
            ..
        }) = &ty.definition
        else {
            return;
        };
        for (at, (field, ty_of_field)) in fields.iter().enumerate() {
            let Some((first, _)) = fields[..at]
                .iter()
                .find(|(other, _)| other.name == field.name)
            else {
                continue;
            };
            if !self.options.kind2(Feature::DuplicateFields) {
                let diagnostic = Diagnostic::error(
                    codes::ALREADY_DECLARED,
                    format!("field `{}` is already declared", field.name),
                    field.span,
                )
                .label("declared again here")
                .secondary(first.span, "first declared here")
                .note(feature_is_off(Feature::DuplicateFields))
                .note(
                    "Kind 2 accepts it: `r.x` reads the first, and a value for `x` must fit both",
                );
                self.out.push(diagnostic);
                continue;
            }
            // As in Kind 2: the first one counts, the others constrain values.
            self.out.push(
                Diagnostic::warning(
                    codes::DUPLICATE_FIELD,
                    format!("field `{}` is declared twice", field.name),
                    field.span,
                )
                .label("declared again here")
                .secondary(first.span, "`.x` reads this one".replace('x', &field.name))
                .note(format!(
                    "as in Kind 2, a value given for `{}` must fit both declarations",
                    field.name
                ))
                .help("remove one of them, or give it another name"),
            );
            self.duplicates
                .entry((ty.name.name.clone(), field.name.clone()))
                .or_default()
                .push(ty_of_field.clone());
        }
    }

    /// Declares the values of an enumeration. They are global, like
    /// constants.
    fn declare_variants(&mut self, ty: &ast::TypeDecl) {
        let Some(ast::Type {
            kind: ast::TypeKind::Enum(variants),
            ..
        }) = &ty.definition
        else {
            return;
        };
        let enumeration = Enum {
            name: ty.name.name.clone(),
            variants: variants
                .iter()
                .map(|variant| variant.name.clone())
                .collect(),
        };
        for variant in variants {
            if let Some(first) = self.variants.get(&variant.name) {
                let first = first.span;
                self.already_declared("value", variant, first);
                continue;
            }
            self.variants.insert(
                variant.name.clone(),
                Variant {
                    ty: enumeration.clone(),
                    span: variant.span,
                },
            );
        }
    }

    fn already_declared(&mut self, what: &str, name: &ast::Ident, first: Span) {
        self.out.push(
            Diagnostic::error(
                codes::ALREADY_DECLARED,
                format!("{what} `{}` is already declared", name.name),
                name.span,
            )
            .label("declared again here")
            .secondary(first, "first declared here"),
        );
    }

    /// The type that a written type stands for.
    fn resolve(&mut self, ty: &ast::Type) -> Type {
        let mut current = ty;
        // An alias may name another alias. The chain is at most as long as
        // the number of types, unless it is circular.
        for _ in 0..=self.types.len() {
            match &current.kind {
                ast::TypeKind::Bool => return Type::Bool,
                ast::TypeKind::Int => return Type::Int,
                ast::TypeKind::Real => return Type::Real,
                ast::TypeKind::Machine(machine) => return Type::Machine(*machine),
                ast::TypeKind::Array(element, size) => {
                    let (element, size) = (element.clone(), size.clone());
                    let element = self.resolve(&element);
                    return Type::Array(Box::new(element), self.size_of(&size));
                }
                // The bounds are checked where the type is declared.
                ast::TypeKind::Subrange(low, high) => {
                    let bound = |bound: &Option<Box<ast::Expr>>| {
                        bound.as_deref().map(|bound| self.size_of(bound))
                    };
                    return Type::Subrange(Range {
                        low: bound(low),
                        high: bound(high),
                    });
                }
                // A refinement type is its base type wherever a value is used;
                // what it requires is checked apart (`refine.rs`).
                ast::TypeKind::Refinement { base, .. } => {
                    let base = base.clone();
                    return self.resolve(&base);
                }
                ast::TypeKind::Tuple(elements) => {
                    let elements = elements.clone();
                    let elements = elements
                        .iter()
                        .map(|element| self.resolve(element))
                        .collect();
                    return Type::Record(Record::tuple(elements));
                }
                // Only the definition of a named type, handled below.
                ast::TypeKind::Enum(_) | ast::TypeKind::Record(_) => return Type::Error,
                ast::TypeKind::Named(name)
                    if matches!(
                        self.types.get(name),
                        Some(TypeDef {
                            definition: Some(ast::Type {
                                kind: ast::TypeKind::Record(_),
                                ..
                            }),
                            ..
                        })
                    ) =>
                {
                    let name = name.clone();
                    return self.record(&name, current.span);
                }
                ast::TypeKind::Named(name) => match self.types.get(name) {
                    Some(TypeDef {
                        definition:
                            Some(ast::Type {
                                kind: ast::TypeKind::Enum(variants),
                                ..
                            }),
                        ..
                    }) => {
                        return Type::Enum(Enum {
                            name: name.clone(),
                            variants: variants
                                .iter()
                                .map(|variant| variant.name.clone())
                                .collect(),
                        });
                    }
                    Some(TypeDef {
                        definition: Some(definition),
                        ..
                    }) => current = definition,
                    Some(TypeDef {
                        definition: None, ..
                    }) => return Type::Abstract(name.clone()),
                    None => {
                        let known: Vec<&str> = self.types.keys().map(String::as_str).collect();
                        self.out.push(unknown("type", name, current.span, &known));
                        return Type::Error;
                    }
                },
            }
        }
        self.out.push(
            Diagnostic::error(
                codes::MISMATCHED_TYPES,
                "this type is defined in terms of itself",
                ty.span,
            )
            .label("the chain of aliases never reaches a type"),
        );
        Type::Error
    }

    /// The record type declared as `name`, with its fields resolved.
    fn record(&mut self, name: &str, used_at: Span) -> Type {
        if let Some(start) = self
            .resolving
            .iter()
            .position(|resolving| resolving == name)
        {
            // One report per cycle, however often its types are used.
            let cycle = self.resolving[start..].to_vec();
            if cycle.iter().any(|member| self.cyclic.contains(member)) {
                return Type::Error;
            }
            let diagnostic = if let [_] = cycle.as_slice() {
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    format!("the record `{name}` contains itself"),
                    used_at,
                )
                .label("a value of it would never end")
            } else {
                let names: Vec<String> = cycle.iter().map(|name| format!("`{name}`")).collect();
                let last = cycle.last().map_or("", String::as_str);
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    format!("the records {} contain each other", list(&names)),
                    used_at,
                )
                .label(format!("`{last}` contains `{name}` here"))
                .note("a value of them would never end")
            };
            self.cyclic.extend(cycle);
            self.out.push(diagnostic);
            return Type::Error;
        }
        let Some(TypeDef {
            definition:
                Some(ast::Type {
                    kind: ast::TypeKind::Record(fields),
                    ..
                }),
            ..
        }) = self.types.get(name)
        else {
            return Type::Error;
        };
        let fields = fields.clone();
        self.resolving.push(name.to_owned());
        // A field declared twice is one field, of the first type.
        let mut resolved: Vec<(String, Type)> = Vec::new();
        for (field, ty) in &fields {
            let ty = self.resolve(ty);
            if !resolved.iter().any(|(known, _)| *known == field.name) {
                resolved.push((field.name.clone(), ty));
            }
        }
        let fields = resolved;
        self.resolving.pop();
        Type::Record(Record {
            name: name.to_owned(),
            fields,
            tuple: false,
        })
    }

    /// The size that `expr` gives an array: a number if constants alone
    /// decide it, its text otherwise.
    fn size_of(&self, expr: &ast::Expr) -> Size {
        match self.constant_int(expr, 0) {
            Some(size) => Size::Known(size),
            None => {
                let text = self
                    .source
                    .get(expr.span.start..expr.span.end)
                    .unwrap_or("?");
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                Size::Symbolic(text, Box::new(expr.clone()))
            }
        }
    }

    /// The value of an integer expression made of literals and global
    /// constants, if it is one.
    fn constant_int(&self, expr: &ast::Expr, depth: usize) -> Option<i64> {
        // A constant defined in terms of itself has no value.
        if depth > 32 {
            return None;
        }
        Some(match &expr.kind {
            ExprKind::Int(text) => text.parse().ok()?,
            ExprKind::Name(name) => {
                self.constant_int(self.constant_values.get(name)?, depth + 1)?
            }
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
                ..
            } => self.constant_int(operand, depth + 1)?.checked_neg()?,
            ExprKind::Binary { op, lhs, rhs, .. } => {
                let (a, b) = (
                    self.constant_int(lhs, depth + 1)?,
                    self.constant_int(rhs, depth + 1)?,
                );
                match op {
                    BinaryOp::Add => a.checked_add(b)?,
                    BinaryOp::Sub => a.checked_sub(b)?,
                    BinaryOp::Mul => a.checked_mul(b)?,
                    BinaryOp::IntDiv | BinaryOp::Div if b != 0 => a.div_euclid(b),
                    BinaryOp::Mod if b != 0 => a.rem_euclid(b),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The sizes of the arrays and the bounds of the subranges in `ty`, as
    /// written. A size may use constants and, in `node`, its inputs declared
    /// `const`; so may a bound outside a node. A subrange is not empty.
    fn check_type(&mut self, ty: &ast::Type, node: Option<&ast::Node>) {
        match &ty.kind {
            ast::TypeKind::Array(element, size) => {
                self.check_type(element, node);
                self.check_constant(size, node, "the size of an array");
            }
            ast::TypeKind::Record(fields) => {
                for (_, field) in fields {
                    self.check_type(field, node);
                }
            }
            ast::TypeKind::Tuple(elements) => {
                for element in elements {
                    self.check_type(element, node);
                }
            }
            ast::TypeKind::Refinement { base, .. } => self.check_type(base, node),
            ast::TypeKind::Subrange(low, high) => {
                // In a node, a bound is an expression of the node, checked
                // with its body; elsewhere it is made of constants.
                if node.is_none() {
                    for bound in [low, high].into_iter().flatten() {
                        self.check_constant(bound, node, "a bound of a subrange");
                        self.check_int_bound(bound);
                    }
                }
                if let (Some(low), Some(high)) = (low, high)
                    && let (Some(lowest), Some(highest)) =
                        (self.constant_int(low, 0), self.constant_int(high, 0))
                    && lowest > highest
                {
                    self.out.push(
                        Diagnostic::error(codes::EMPTY_RANGE, "this subrange is empty", ty.span)
                            .label(format!("{lowest} is greater than {highest}"))
                            .note("no `int` lies in it, so no run could exist")
                            .help("write the lower bound first"),
                    );
                }
            }
            _ => {}
        }
    }

    /// `expr`, part of a type, uses constants and the `const` inputs of
    /// `node`, nothing else.
    fn check_constant(&mut self, expr: &ast::Expr, node: Option<&ast::Node>, what: &str) {
        expr.walk(&mut |part| {
            let ExprKind::Name(name) = &part.kind else {
                return;
            };
            let constant_input = node.is_some_and(|node| {
                node.inputs
                    .iter()
                    .any(|decl| decl.constant && decl.name.name == *name)
            });
            if constant_input || self.constants.contains_key(name) {
                return;
            }
            let help = match (node, what) {
                (Some(_), _) => "use a constant, or an input declared `const`",
                (None, "a bound of a subrange") => {
                    "use a constant; a subrange written at a variable of a node may use the \
                     node's variables"
                }
                (None, _) => "use a constant",
            };
            let diagnostic = Diagnostic::error(
                codes::NOT_CONSTANT,
                format!("{what} cannot use `{name}`"),
                part.span,
            )
            .label("not a constant")
            .help(help);
            self.out.push(diagnostic);
        });
    }

    /// A bound of a subrange is an `int`: no real number in it.
    fn check_int_bound(&mut self, bound: &ast::Expr) {
        let mut real = None;
        bound.walk(&mut |part| match &part.kind {
            ExprKind::Real(_) => real = real.or(Some(part.span)),
            ExprKind::Name(name)
                if self
                    .constants
                    .get(name)
                    .is_some_and(|constant| constant.ty == Type::Real) =>
            {
                real = real.or(Some(part.span));
            }
            _ => {}
        });
        if let Some(span) = real {
            self.out.push(
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    "a bound of a subrange is an `int`",
                    span,
                )
                .label("a `real`")
                .note("a subrange is a range of `int`, as in Kind 2"),
            );
        }
    }

    /// Checks a constant's value against its declared type and returns the
    /// constant's type.
    fn constant_type(&mut self, constant: &ast::ConstDecl, scope: Option<&Scope<'_>>) -> Type {
        let declared = constant.ty.as_ref().map(|ty| (self.resolve(ty), ty.span));
        let value = constant
            .value
            .as_ref()
            .map(|value| (self.infer(value, scope, Context::Constant), value));
        match (declared, value) {
            (Some((declared, declared_at)), Some((found, value))) => {
                if !declared.accepts(&found) {
                    self.mismatch(
                        &declared,
                        &found,
                        value,
                        Some((declared_at, "declared here")),
                    );
                } else if let Type::Subrange(range) = &declared {
                    self.check_in_range(range, value, declared_at);
                }
                declared
            }
            (Some((declared, _)), None) => declared,
            // The parser has reported the missing type already.
            (None, Some((found, _))) => found,
            (None, None) => Type::Error,
        }
    }

    /// The value of a constant of a subrange type lies in the range. Kind 2
    /// rejects a value that it cannot show to be inside.
    fn check_in_range(&mut self, range: &Range, value: &ast::Expr, declared_at: Span) {
        let known = |bound: &Option<Size>| match bound {
            None => Some(None),
            Some(Size::Known(bound)) => Some(Some(*bound)),
            Some(Size::Symbolic(..)) => None,
        };
        let (Some(low), Some(high), Some(found)) = (
            known(&range.low),
            known(&range.high),
            self.constant_int(value, 0),
        ) else {
            self.out.push(
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    "the value of this constant may lie outside its subrange",
                    value.span,
                )
                .label("not a number known from constants alone")
                .secondary(
                    declared_at,
                    format!("`subrange {range} of int` declared here"),
                )
                .note("as in Kind 2, the value of a constant must be inside its range"),
            );
            return;
        };
        if low.is_some_and(|low| found < low) || high.is_some_and(|high| found > high) {
            self.out.push(
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    format!("{found} lies outside `subrange {range} of int`"),
                    value.span,
                )
                .label(format!("this is {found}"))
                .secondary(declared_at, "declared here"),
            );
        }
    }

    // ---- nodes ------------------------------------------------------------

    fn check_bodies(&mut self, program: &ast::Program) -> BTreeMap<String, BTreeMap<String, Type>> {
        let mut variables = BTreeMap::new();
        let contracts = self.contracts;
        for node in program.nodes().chain(contracts.nodes.values()) {
            let scope = self.scope_of(node);
            self.check_body(&scope);
            let mut types: BTreeMap<String, Type> = scope
                .vars
                .iter()
                .map(|(name, var)| (name.clone(), var.ty.clone()))
                .collect();
            // A contract is checked as the node that stands for it.
            if let Some(contract) = node
                .contract
                .as_ref()
                .filter(|_| contract::is_contract(&node.name.name))
            {
                types.extend(self.check_contract(&scope, contract));
            }
            variables.entry(node.name.name.clone()).or_insert(types);
        }
        variables
    }

    fn scope_of<'n>(&mut self, node: &'n ast::Node) -> Scope<'n> {
        let mut scope = Scope {
            node,
            vars: BTreeMap::new(),
        };
        let groups = [
            (&node.inputs, VarKind::Input),
            (&node.outputs, VarKind::Output),
            (&node.locals, VarKind::Local),
        ];
        for (decls, kind) in groups {
            for decl in decls {
                self.check_type(&decl.ty, Some(node));
                let ty = self.resolve(&decl.ty);
                let kind = match kind {
                    VarKind::Input if decl.constant => VarKind::ConstantInput,
                    kind => kind,
                };
                self.declare(&mut scope, &decl.name, ty, kind);
            }
        }
        for constant in &node.constants {
            let ty = self.constant_type(constant, Some(&scope));
            self.declare(&mut scope, &constant.name, ty, VarKind::Constant);
        }
        scope
    }

    fn declare(&mut self, scope: &mut Scope<'_>, name: &ast::Ident, ty: Type, kind: VarKind) {
        if let Some(first) = scope.vars.get(&name.name) {
            let first = first.span;
            self.already_declared("name", name, first);
            return;
        }
        let global = (self.constants.get(&name.name).map(|c| c.span))
            .or_else(|| self.variants.get(&name.name).map(|v| v.span));
        if let Some(first) = global {
            self.already_declared("name", name, first);
        }
        // Declared even so: the body then reads the name as this variable,
        // as the user meant, and reports no follow-up errors.
        scope.vars.insert(
            name.name.clone(),
            Var {
                ty,
                kind,
                span: name.span,
            },
        );
    }

    fn check_body(&mut self, scope: &Scope<'_>) {
        let node = scope.node;
        let context = match node.kind {
            ast::NodeKind::Node => Context::Node,
            ast::NodeKind::Function => Context::Function,
        };

        // Where each variable is defined, to find the ones defined twice or
        // never.
        let mut defined: BTreeMap<&str, Span> = BTreeMap::new();
        for item in &node.body {
            match item {
                ast::Item::Equation(equation) => {
                    // `A[i] = e`: `e` reads `i`, and gives one element.
                    let indexed;
                    let inner = if equation.indices.is_empty() {
                        scope
                    } else {
                        let mut vars = scope.vars.clone();
                        for index in &equation.indices {
                            vars.insert(
                                index.name.clone(),
                                Var {
                                    ty: Type::Int,
                                    kind: VarKind::Index,
                                    span: index.span,
                                },
                            );
                        }
                        indexed = Scope { node, vars };
                        &indexed
                    };
                    let found = self.infer(&equation.rhs, Some(inner), context);
                    let mut targets = Vec::new();
                    for target in &equation.lhs {
                        let ty = self.target(scope, target, &mut defined);
                        targets.push(self.element_of(ty, target, &equation.indices));
                    }
                    let (expected, declared_at) =
                        match (targets.as_slice(), equation.lhs.as_slice()) {
                            ([only], [name]) => {
                                (only.clone(), scope.vars.get(&name.name).map(|var| var.span))
                            }
                            _ => (Type::Tuple(targets), None),
                        };
                    if !expected.accepts(&found) {
                        let reason = declared_at.map(|span| (span, "declared here"));
                        self.mismatch(&expected, &found, &equation.rhs, reason);
                    }
                }
                ast::Item::Assert(ast::Assert { expr, .. })
                | ast::Item::Property(ast::Property { expr, .. }) => {
                    // `check p provided q;` is `q => p`: `p` and `q` are each
                    // a `bool`, as written.
                    let parts = match &expr.kind {
                        ast::ExprKind::Binary {
                            op: ast::BinaryOp::Implies,
                            op_span,
                            lhs,
                            rhs,
                        } if op_span.text(self.source) == "provided" => vec![&**rhs, &**lhs],
                        _ => vec![expr],
                    };
                    for part in &parts {
                        let found = self.infer(part, Some(scope), context);
                        if !Type::Bool.accepts(&found) {
                            self.mismatch(&Type::Bool, &found, part, None);
                        }
                    }
                    if parts.len() > 1 {
                        self.expressions.insert(expr.span, Type::Bool);
                    }
                }
            }
            if let ast::Item::Property(ast::Property {
                kind: ast::PropertyKind::Reachable(Some(bound)),
                ..
            }) = item
                && context == Context::Function
            {
                self.out.push(
                    Diagnostic::error(
                        codes::STATE_IN_FUNCTION,
                        "a function has no steps to count",
                        bound.span,
                    )
                    .label("counts the steps of a run")
                    .note("as in Kind 2, a function keeps no state, such as a count of its steps")
                    .help("declare it with `node` instead of `function`, or look in every step"),
                );
            }
        }

        for (name, var) in &scope.vars {
            let needs_equation =
                !node.imported && matches!(var.kind, VarKind::Output | VarKind::Local);
            if needs_equation && !defined.contains_key(name.as_str()) {
                let what = if var.kind == VarKind::Output {
                    "output"
                } else {
                    "local variable"
                };
                self.out.push(
                    Diagnostic::error(
                        codes::NOT_DEFINED,
                        format!("{what} `{name}` has no equation"),
                        var.span,
                    )
                    .label("declared here, and never defined")
                    .help(format!("add an equation `{name} = ...;` to the body")),
                );
            }
        }

        // The bounds of subranges: `int` expressions of the node, as in Kind 2,
        // which also lets a function's bounds have state.
        let state_off =
            context == Context::Function && !self.options.kind2(Feature::StateInFunctionBounds);
        for bound in node.bounds() {
            if state_off {
                self.state_in_function_bound(bound);
            }
            let found = self.infer(bound, Some(scope), Context::Node);
            if !Type::Int.accepts(&found) {
                self.mismatch(&Type::Int, &found, bound, None);
            }
        }

        // What the refinement types of the variables require: `bool`
        // expressions of the node. Those of ghosts are checked with the
        // contract, where the ghosts are.
        for constraint in &node.constraints {
            if constraint.role != ast::Role::Ghost {
                self.constraint(constraint, scope, context);
            }
        }

        self.unused_locals(scope);
    }

    // ---- contracts --------------------------------------------------------

    /// Checks a contract, in the scope of the node that stands for it, and
    /// returns the types of its ghosts. The contract sees its inputs and
    /// outputs, which are those of its node, and its own ghosts.
    fn check_contract(
        &mut self,
        scope: &Scope<'_>,
        contract: &ast::Contract,
    ) -> BTreeMap<String, Type> {
        let node = scope.node;
        let context = match node.kind {
            ast::NodeKind::Node => Context::Node,
            ast::NodeKind::Function => Context::Function,
        };
        let mut vars: BTreeMap<String, Var> = scope.vars.clone();
        for ghost in contract.ghosts() {
            // As in Kind 2, a ghost may have the name of an input or an
            // output, which then hides it: the name reads the input or output.
            if let Some(first) = scope.vars.get(&ghost.name.name).map(|var| var.span) {
                self.out.push(
                    Diagnostic::warning(
                        codes::HIDDEN_GHOST,
                        format!("ghost `{}` is never read", ghost.name.name),
                        ghost.name.span,
                    )
                    .label("hidden by a parameter of the same name")
                    .secondary(first, "the name reads this parameter")
                    .note(
                        "Kind 2 reads the parameter wherever the name stands, also in the contract",
                    )
                    .help("give the ghost a name of its own"),
                );
                // Its value is checked all the same.
                self.infer(&ghost.value, Some(scope), Context::Node);
                continue;
            }
            if let Some(first) = vars.get(&ghost.name.name).map(|var| var.span) {
                self.already_declared("name", &ghost.name, first);
                continue;
            }
            let ty = ghost.ty.as_ref().map_or(Type::Error, |ty| {
                self.check_type(ty, Some(node));
                self.resolve(ty)
            });
            vars.insert(
                ghost.name.name.clone(),
                Var {
                    ty,
                    kind: VarKind::Ghost,
                    span: ghost.name.span,
                },
            );
        }
        let mut inner = Scope { node, vars };
        let outer_modes = self.modes.replace(ModeScope::of(contract));
        for constraint in &node.constraints {
            if constraint.role == ast::Role::Ghost {
                self.constraint(constraint, &inner, context);
            }
        }

        for ghost in contract.ghosts() {
            let found = self.infer(&ghost.value, Some(&inner), context);
            let Some(var) = inner.vars.get_mut(&ghost.name.name) else {
                continue;
            };
            if var.kind != VarKind::Ghost || var.span != ghost.name.span {
                continue;
            }
            match &ghost.ty {
                // `const c = 1;`: the type of the value.
                None => var.ty = found,
                Some(ty) => {
                    let expected = var.ty.clone();
                    if !expected.accepts(&found) {
                        self.mismatch(
                            &expected,
                            &found,
                            &ghost.value,
                            Some((ty.span, "declared here")),
                        );
                    }
                }
            }
        }

        // The ghosts that read an output in the same step, directly or
        // through another ghost.
        let mut reading: BTreeMap<String, (Span, String)> = BTreeMap::new();
        loop {
            let before = reading.len();
            for ghost in contract.ghosts() {
                if reading.contains_key(&ghost.name.name) {
                    continue;
                }
                if let Some(found) = current_output(&ghost.value, &inner, &reading) {
                    reading.insert(ghost.name.name.clone(), found);
                }
            }
            if reading.len() == before {
                break;
            }
        }

        for item in &contract.items {
            match item {
                ast::ContractItem::Ghost(_) => {}
                ast::ContractItem::Assume(condition) => {
                    self.condition(condition, &inner, context);
                    if let Some(found) = current_output(&condition.expr, &inner, &reading) {
                        self.reads_output("an assumption", found, &reading);
                    }
                }
                ast::ContractItem::Guarantee(condition) => {
                    self.condition(condition, &inner, context);
                }
                ast::ContractItem::Mode(mode) => {
                    for condition in mode.requires.iter().chain(&mode.ensures) {
                        self.condition(condition, &inner, context);
                    }
                }
                ast::ContractItem::Import(import) => {
                    self.import(import, &inner, context, &reading);
                }
                ast::ContractItem::AssumptionVars(vars) => self.assumption_vars(vars, &inner),
            }
        }
        self.check_modes(contract);
        self.check_imports(contract);

        self.modes = outer_modes;
        inner
            .vars
            .into_iter()
            .filter(|(_, var)| var.kind == VarKind::Ghost)
            .map(|(name, var)| (name, var.ty))
            .collect()
    }

    /// `assumption_vars x, y;`: as in Kind 2, inputs and outputs of a node,
    /// and not of a contract declaration.
    fn assumption_vars(&mut self, vars: &ast::AssumptionVars, scope: &Scope<'_>) {
        let contract = &scope.node.name.name;
        let Some(node) = contract.strip_prefix("contract of ") else {
            self.out.push(
                Diagnostic::error(
                    codes::MISPLACED_ASSUMPTION_VARS,
                    "a contract declaration has no `assumption_vars`",
                    vars.span,
                )
                .label("only the contract of a node has them")
                .note("as in Kind 2, they name inputs and outputs of the node, for its assumption generation"),
            );
            return;
        };
        for name in &vars.names {
            let found = scope.vars.get(&name.name);
            if found.is_some_and(|var| matches!(var.kind, VarKind::Input | VarKind::Output)) {
                continue;
            }
            let mut diagnostic = Diagnostic::error(
                codes::UNKNOWN_NAME,
                format!("`{}` is not an input or output of `{node}`", name.name),
                name.span,
            )
            .label("not an input or output");
            if let Some(var) = found {
                diagnostic = diagnostic.secondary(var.span, "declared here");
            }
            self.out.push(diagnostic.note(
                "as in Kind 2, `assumption_vars` names the inputs and outputs that an assumption may read",
            ));
        }
    }

    fn condition(&mut self, condition: &ast::Condition, scope: &Scope<'_>, context: Context) {
        let found = self.infer(&condition.expr, Some(scope), context);
        if !Type::Bool.accepts(&found) {
            self.mismatch(&Type::Bool, &found, &condition.expr, None);
        }
    }

    /// An assumption, or an argument of an import, that reads an output in
    /// the same step. Kind 2 rejects it: an assumption is about the inputs.
    fn reads_output(
        &mut self,
        what: &str,
        (span, name): (Span, String),
        reading: &BTreeMap<String, (Span, String)>,
    ) {
        let mut diagnostic = match reading.get(&name) {
            Some((_, output)) => Diagnostic::error(
                codes::READS_OUTPUT,
                format!("{what} cannot read `{name}`, which reads output `{output}`"),
                span,
            )
            .label(format!("reads `{output}` in the same step")),
            None => Diagnostic::error(
                codes::READS_OUTPUT,
                format!("{what} cannot read output `{name}`"),
                span,
            )
            .label("the output's value in the same step"),
        };
        diagnostic = diagnostic
            .note("an assumption is about the inputs: it must hold before the node computes its outputs")
            .help("an output of the step before may be read, with `pre`");
        self.out.push(diagnostic);
    }

    /// `::m` or `::c::m`: a mode of the contract being checked, or of a
    /// contract that it imports.
    fn mode_ref(&mut self, path: &[ast::Ident], span: Span) {
        let written = path
            .iter()
            .map(|part| format!("::{}", part.name))
            .collect::<String>();
        let Some(scope) = self.modes.clone() else {
            self.out.push(
                Diagnostic::error(
                    codes::UNKNOWN_NAME,
                    format!("`{written}` names a mode, outside a contract"),
                    span,
                )
                .label("only a contract can read its modes")
                .help("compute the condition in the body, or move this into the contract"),
            );
            return;
        };
        let (mut modes, mut imports) = (scope.modes, scope.imports);
        let (last, steps) = path.split_last().expect("a mode reference names a mode");
        for step in steps {
            let Some(contract) = imports
                .contains(&step.name)
                .then(|| self.contracts.declared(&step.name))
                .flatten()
                .and_then(|node| node.contract.as_ref())
            else {
                let known: Vec<&str> = imports.iter().map(String::as_str).collect();
                let diagnostic = unknown("imported contract", &step.name, step.span, &known);
                self.out
                    .push(diagnostic.note(format!("in the mode reference `{written}`")));
                return;
            };
            let next = ModeScope::of(contract);
            (modes, imports) = (next.modes, next.imports);
        }
        if !modes.contains(&last.name) {
            let known: Vec<&str> = modes.iter().map(String::as_str).collect();
            let diagnostic = unknown("mode", &last.name, last.span, &known);
            self.out
                .push(diagnostic.note(format!("in the mode reference `{written}`")));
        }
    }

    /// The modes of a contract have different names, and no mode reads
    /// itself through `::m`, directly or through other modes.
    fn check_modes(&mut self, contract: &ast::Contract) {
        let modes: Vec<&ast::Mode> = contract.modes().collect();
        for (at, mode) in modes.iter().enumerate() {
            if let Some(first) = modes[..at]
                .iter()
                .find(|other| other.name.name == mode.name.name)
            {
                self.already_declared("mode", &mode.name, first.name.span);
            }
        }
        // `a` reads `b` if a `require` of `a` has `::b`.
        let reads = |mode: &ast::Mode| -> Vec<(String, Span)> {
            let mut found = Vec::new();
            for condition in &mode.requires {
                condition.expr.walk(&mut |expr| {
                    if let ExprKind::ModeRef(path) = &expr.kind
                        && let [only] = path.as_slice()
                    {
                        found.push((only.name.clone(), expr.span));
                    }
                });
            }
            found
        };
        // One report per cycle: a mode on a reported cycle is not reported
        // again.
        let mut reported: BTreeSet<String> = BTreeSet::new();
        for mode in &modes {
            if reported.contains(&mode.name.name) {
                continue;
            }
            // Depth first from `mode`, until it comes back to itself.
            let mut chain = vec![mode.name.name.clone()];
            let mut stack: Vec<(String, Vec<String>)> = reads(mode)
                .into_iter()
                .map(|(name, _)| (name, chain.clone()))
                .collect();
            let mut seen = BTreeSet::new();
            while let Some((name, path)) = stack.pop() {
                if name == mode.name.name {
                    chain = path;
                    chain.push(name);
                    reported.extend(chain.iter().cloned());
                    let span = reads(mode)
                        .into_iter()
                        .map(|(_, span)| span)
                        .next()
                        .unwrap_or(mode.name.span);
                    self.out.push(
                        Diagnostic::error(
                            codes::CAUSALITY_CYCLE,
                            format!("mode `{}` is defined in terms of itself", mode.name.name),
                            mode.name.span,
                        )
                        .label("this mode")
                        .secondary(span, "read here")
                        .note(
                            chain
                                .iter()
                                .map(|name| format!("`::{name}`"))
                                .collect::<Vec<_>>()
                                .join(" reads "),
                        ),
                    );
                    break;
                }
                if !seen.insert(name.clone()) {
                    continue;
                }
                let Some(next) = modes.iter().find(|other| other.name.name == name) else {
                    continue;
                };
                let mut path = path.clone();
                path.push(name);
                stack.extend(
                    reads(next)
                        .into_iter()
                        .map(|(name, _)| (name, path.clone())),
                );
            }
        }
    }

    /// A contract imports another one at most once, as in Kind 2: the
    /// contract's name is what `::c::m` reads its modes by.
    fn check_imports(&mut self, contract: &ast::Contract) {
        let imports: Vec<&ast::Import> = contract.imports().collect();
        for (at, import) in imports.iter().enumerate() {
            if let Some(first) = imports[..at]
                .iter()
                .find(|other| other.contract.name == import.contract.name)
            {
                self.out.push(
                    Diagnostic::error(
                        codes::ALREADY_DECLARED,
                        format!("contract `{}` is imported twice", import.contract.name),
                        import.contract.span,
                    )
                    .label("imported again here")
                    .secondary(first.contract.span, "first imported here")
                    .note("as in Kind 2, a contract is imported once: `::c::m` names its modes by the contract"),
                );
            }
        }
    }

    /// `import c(args) returns (names);`: as many arguments and names as `c`
    /// has inputs and outputs, of their types.
    fn import(
        &mut self,
        import: &ast::Import,
        scope: &Scope<'_>,
        context: Context,
        reading: &BTreeMap<String, (Span, String)>,
    ) {
        let found: Vec<Type> = import
            .arguments
            .iter()
            .map(|argument| self.infer(argument, Some(scope), context))
            .collect();
        for argument in &import.arguments[..import.inputs] {
            if let Some(read) = current_output(argument, scope, reading) {
                self.reads_output("an argument of an imported contract", read, reading);
            }
        }
        let contracts = self.contracts;
        let Some(contract) = contracts.declared(&import.contract.name) else {
            let known = contracts.declared_names();
            let mut diagnostic = unknown(
                "contract",
                &import.contract.name,
                import.contract.span,
                &known,
            );
            if self.nodes.contains_key(&import.contract.name) {
                diagnostic = diagnostic
                    .note(format!(
                        "`{}` is a node, not a contract",
                        import.contract.name
                    ))
                    .help(
                        "declare the contract with `contract name(...) returns (...); let ... tel`",
                    );
            }
            self.out.push(diagnostic);
            return;
        };
        let (inputs, outputs) = (contract.inputs.len(), contract.outputs.len());
        let given = (import.inputs, import.arguments.len() - import.inputs);
        if given != (inputs, outputs) {
            let count =
                |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
            self.out.push(
                Diagnostic::error(
                    codes::WRONG_ARGUMENT_COUNT,
                    format!(
                        "contract `{}` has {} and {}, and this import gives {} and {}",
                        import.contract.name,
                        count(inputs, "input"),
                        count(outputs, "output"),
                        count(given.0, "argument"),
                        count(given.1, "returned name")
                    ),
                    import.span,
                )
                .label("this import")
                .secondary(contract.name.span, "declared here"),
            );
            return;
        }
        let params = contract.inputs.iter().chain(&contract.outputs);
        for ((param, found), argument) in params.zip(&found).zip(&import.arguments) {
            let expected = self.resolve(&param.ty);
            if !expected.accepts(found) {
                let reason = format!(
                    "`{}` of contract `{}` is `{expected}`",
                    param.name.name, import.contract.name
                );
                self.mismatch(&expected, found, argument, Some((param.name.span, &reason)));
            }
        }
    }

    /// The operands of `and then`, `or else` and `==>`, and the branches of
    /// `when c then a else b`, have no state and call no node, as in Kind 2:
    /// they may not be computed at all. `place` says where they are, such as
    /// "an operand of `and then`"; `plain` is the operator without the limit.
    fn stateless_operands(&mut self, place: &str, plain: &str, operands: &[&ast::Expr]) {
        let mut found = None;
        let mut visit = |expr: &ast::Expr| {
            if found.is_some() {
                return;
            }
            found = match &expr.kind {
                ExprKind::Unary {
                    op: UnaryOp::Pre,
                    op_span,
                    ..
                } => Some((*op_span, "`pre`".to_owned())),
                ExprKind::Binary {
                    op: op @ (BinaryOp::Arrow | BinaryOp::Fby),
                    op_span,
                    ..
                } => Some((*op_span, format!("`{}`", binary_symbol(*op)))),
                ExprKind::Call { callee, .. }
                    if self
                        .nodes
                        .get(&callee.name)
                        .is_some_and(|signature| signature.kind == ast::NodeKind::Node) =>
                {
                    Some((callee.span, format!("a call of node `{}`", callee.name)))
                }
                _ => None,
            };
        };
        for operand in operands {
            operand.walk(&mut visit);
        }
        if let Some((span, what)) = found {
            self.out.push(
                Diagnostic::error(
                    codes::STATE_IN_FUNCTION,
                    format!("{what} cannot be {place}"),
                    span,
                )
                .label("keeps state")
                .note(format!(
                    "as in Kind 2, {place} has no state: it may call a function, but not a node"
                ))
                .help(format!("use `{plain}`, which has no such limit")),
            );
        }
    }

    /// With feature `state-in-function-bounds` off: no `pre`, `->` or `fby`
    /// in a bound of a subrange of a function.
    fn state_in_function_bound(&mut self, bound: &ast::Expr) {
        let mut found = Vec::new();
        bound.walk(&mut |part| match &part.kind {
            ExprKind::Unary {
                op: UnaryOp::Pre,
                op_span,
                ..
            } => found.push((*op_span, "pre")),
            ExprKind::Binary {
                op: op @ (BinaryOp::Arrow | BinaryOp::Fby),
                op_span,
                ..
            } => found.push((*op_span, binary_symbol(*op))),
            _ => {}
        });
        for (span, symbol) in found {
            self.out.push(
                Diagnostic::error(
                    codes::STATE_IN_FUNCTION,
                    format!("`{symbol}` cannot be used in a bound of a function"),
                    span,
                )
                .label("needs memory from one step to the next")
                .note(feature_is_off(Feature::StateInFunctionBounds))
                .note("Kind 2 accepts it: the bound then has memory, as in a node"),
            );
        }
    }

    /// The type of a variable on the left-hand side of an equation.
    fn target<'s>(
        &mut self,
        scope: &'s Scope<'_>,
        target: &'s ast::Ident,
        defined: &mut BTreeMap<&'s str, Span>,
    ) -> Type {
        let Some(var) = scope.vars.get(&target.name) else {
            if self.constants.contains_key(&target.name) {
                self.cannot_define(target, "a constant", None);
            } else if let Some(variant) = self.variants.get(&target.name) {
                let (what, first) = (format!("a value of `{}`", variant.ty.name), variant.span);
                self.cannot_define(target, &what, Some(first));
            } else {
                let known: Vec<&str> = scope.vars.keys().map(String::as_str).collect();
                self.out
                    .push(unknown("variable", &target.name, target.span, &known));
            }
            return Type::Error;
        };
        match var.kind {
            VarKind::Input | VarKind::ConstantInput => {
                self.cannot_define(target, "an input", Some(var.span))
            }
            VarKind::Constant => self.cannot_define(target, "a constant", Some(var.span)),
            VarKind::Index => self.cannot_define(target, "an index", Some(var.span)),
            VarKind::Ghost => self.cannot_define(target, "a ghost variable", Some(var.span)),
            VarKind::Output | VarKind::Local => {
                if let Some(first) = defined.insert(target.name.as_str(), target.span) {
                    self.out.push(
                        Diagnostic::error(
                            codes::DEFINED_TWICE,
                            format!("`{}` is defined twice", target.name),
                            target.span,
                        )
                        .label("second equation")
                        .secondary(first, "first equation")
                        .note(
                            "an equation defines a stream for every step; it is not an assignment",
                        ),
                    );
                }
            }
        }
        var.ty.clone()
    }

    /// The type of `A[i][j]` for an array `A` of type `ty`.
    fn element_of(&mut self, ty: Type, target: &ast::Ident, indices: &[ast::Ident]) -> Type {
        let mut ty = ty;
        for (depth, index) in indices.iter().enumerate() {
            ty = match ty {
                Type::Array(element, _) => *element,
                Type::Error => Type::Error,
                other => {
                    self.out.push(
                        Diagnostic::error(
                            codes::MISMATCHED_TYPES,
                            format!(
                                "`{}` has {depth} {}, and is indexed with {}",
                                target.name,
                                if depth == 1 {
                                    "dimension"
                                } else {
                                    "dimensions"
                                },
                                indices.len()
                            ),
                            index.span,
                        )
                        .label(format!("`{other}` has no elements")),
                    );
                    return Type::Error;
                }
            };
        }
        ty
    }

    /// A predicate of a refinement type, with the variable in place.
    fn constraint(&mut self, constraint: &ast::Constraint, scope: &Scope<'_>, context: Context) {
        let found = self.infer(&constraint.expr, Some(scope), context);
        if !Type::Bool.accepts(&found) {
            self.mismatch(
                &Type::Bool,
                &found,
                &constraint.expr,
                Some((
                    constraint.variable.span,
                    "the predicate of this variable's type",
                )),
            );
        }
    }

    fn cannot_define(&mut self, target: &ast::Ident, what: &str, declared: Option<Span>) {
        let mut diagnostic = Diagnostic::error(
            codes::CANNOT_DEFINE,
            format!("cannot define `{}`: it is {what}", target.name),
            target.span,
        )
        .label(format!("{what} cannot have an equation"));
        if let Some(declared) = declared {
            diagnostic = diagnostic.secondary(declared, "declared here");
        }
        self.out.push(diagnostic);
    }

    fn unused_locals(&mut self, scope: &Scope<'_>) {
        let mut used = Vec::new();
        let mut collect = |expr: &ast::Expr| {
            if let ExprKind::Name(name) = &expr.kind {
                used.push(name.clone());
            }
        };
        for item in &scope.node.body {
            match item {
                ast::Item::Equation(equation) => equation.rhs.walk(&mut collect),
                ast::Item::Assert(assert) => assert.expr.walk(&mut collect),
                ast::Item::Property(property) => property.expr.walk(&mut collect),
            }
        }
        for bound in scope.node.bounds() {
            bound.walk(&mut collect);
        }
        for (name, var) in &scope.vars {
            // A leading underscore says that the variable is unused on purpose.
            if var.kind == VarKind::Local && !used.contains(name) && !name.starts_with('_') {
                self.out.push(
                    Diagnostic::warning(
                        codes::UNUSED_VARIABLE,
                        format!("local variable `{name}` is never read"),
                        var.span,
                    )
                    .label("no equation or property uses it")
                    .help(format!(
                        "remove it, or rename it to `_{name}` if it is unused on purpose"
                    )),
                );
            }
        }
    }

    // ---- expressions ------------------------------------------------------

    fn infer(&mut self, expr: &ast::Expr, scope: Option<&Scope<'_>>, context: Context) -> Type {
        // A subrange is an `int` in an expression; only declarations keep it.
        let ty = self.infer_kind(expr, scope, context).widened();
        self.expressions.insert(expr.span, ty.clone());
        ty
    }

    fn infer_kind(
        &mut self,
        expr: &ast::Expr,
        scope: Option<&Scope<'_>>,
        context: Context,
    ) -> Type {
        match &expr.kind {
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Int(_) => Type::Int,
            ExprKind::Real(_) => Type::Real,
            // `any`, `choose` and `(e : T)` are generated calls by now.
            ExprKind::Error | ExprKind::Any { .. } | ExprKind::Ascription { .. } => Type::Error,
            ExprKind::Name(name) => self.name(name, expr.span, scope, context),
            ExprKind::ModeRef(path) => {
                self.mode_ref(path, expr.span);
                Type::Bool
            }
            ExprKind::Tuple(elements) => Type::Tuple(
                elements
                    .iter()
                    .map(|element| self.infer(element, scope, context))
                    .collect(),
            ),
            ExprKind::TupleValue(elements) => {
                let mut types = Vec::new();
                for element in elements {
                    let ty = self.infer(element, scope, context);
                    types.push(self.one_value(ty, element));
                }
                Type::Record(Record::tuple(types))
            }
            ExprKind::Update { value, assignments } => {
                let ty = self.infer(value, scope, context);
                for assignment in assignments {
                    self.assignment(&ty, value, assignment, scope, context);
                }
                ty
            }
            ExprKind::Unary {
                op,
                op_span,
                operand,
            } => {
                let reported = self.out.len();
                let ty = self.infer(operand, scope, context);
                if let UnaryOp::ToMachine(target) = op {
                    self.explain_reach(*target, *op_span, operand, reported);
                }
                self.unary(*op, *op_span, operand, ty, context)
            }
            ExprKind::Binary {
                op,
                op_span,
                lhs,
                rhs,
            } => {
                let left = self.infer(lhs, scope, context);
                let right = self.infer(rhs, scope, context);
                if matches!(op, BinaryOp::Arrow | BinaryOp::Fby) {
                    self.needs_memory(context, *op_span, binary_symbol(*op));
                }
                self.binary(*op, *op_span, (lhs, left), (rhs, right))
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                lazy,
            } => {
                if *lazy {
                    self.stateless_operands(
                        "a branch of `when ... then ... else`",
                        "if ... then ... else",
                        &[then_branch, else_branch],
                    );
                }
                let found = self.infer(condition, scope, context);
                if !Type::Bool.accepts(&found) {
                    self.mismatch(&Type::Bool, &found, condition, None);
                }
                let then_type = self.infer(then_branch, scope, context);
                let else_type = self.infer(else_branch, scope, context);
                if !then_type.accepts(&else_type) {
                    self.mismatch(
                        &then_type,
                        &else_type,
                        else_branch,
                        Some((then_branch.span, "the other branch has this type")),
                    );
                    return Type::Error;
                }
                if then_type == Type::Error {
                    else_type
                } else {
                    then_type
                }
            }
            ExprKind::Index { array, index } => {
                let array_type = self.infer(array, scope, context);
                let index_type = self.infer(index, scope, context);
                if !Type::Int.accepts(&index_type) {
                    self.mismatch(&Type::Int, &index_type, index, None);
                }
                match array_type {
                    Type::Array(element, size) => {
                        self.check_bounds(&size, index);
                        *element
                    }
                    Type::Record(tuple) if tuple.tuple => {
                        self.tuple_element(&tuple, index).unwrap_or(Type::Error)
                    }
                    Type::Error => Type::Error,
                    other => {
                        self.out.push(
                            Diagnostic::error(
                                codes::MISMATCHED_TYPES,
                                format!("`{other}` cannot be indexed"),
                                array.span,
                            )
                            .label(format!("`{other}` is not an array")),
                        );
                        Type::Error
                    }
                }
            }
            ExprKind::Array(elements) => {
                let types: Vec<Type> = elements
                    .iter()
                    .map(|element| self.infer(element, scope, context))
                    .collect();
                let first = types.first().cloned().unwrap_or(Type::Error);
                for (element, ty) in elements.iter().zip(&types).skip(1) {
                    if !first.accepts(ty) {
                        let reason = (elements[0].span, "the first element has this type");
                        self.mismatch(&first, ty, element, Some(reason));
                    }
                }
                let size = i64::try_from(elements.len()).unwrap_or(i64::MAX);
                Type::Array(Box::new(first), Size::Known(size))
            }
            ExprKind::Field { record, field } => match self.infer(record, scope, context) {
                // A tuple has no fields by name: `t[0]`.
                Type::Record(declared) if !declared.tuple => match declared.field(&field.name) {
                    Some(ty) => ty.clone(),
                    None => {
                        self.unknown_field(&declared, field);
                        Type::Error
                    }
                },
                Type::Error => Type::Error,
                other => {
                    self.out.push(
                        Diagnostic::error(
                            codes::MISMATCHED_TYPES,
                            format!("`{other}` has no fields"),
                            record.span,
                        )
                        .label(format!("`{other}` is not a record")),
                    );
                    Type::Error
                }
            },
            ExprKind::Record { name, fields } => {
                let declared = match self.resolve(&ast::Type {
                    kind: ast::TypeKind::Named(name.name.clone()),
                    span: name.span,
                }) {
                    Type::Record(declared) => declared,
                    Type::Error => {
                        for (_, value) in fields {
                            self.infer(value, scope, context);
                        }
                        return Type::Error;
                    }
                    other => {
                        self.out.push(
                            Diagnostic::error(
                                codes::MISMATCHED_TYPES,
                                format!("`{other}` is not a record type"),
                                name.span,
                            )
                            .label("only a record is built with `{ ... }`"),
                        );
                        return Type::Error;
                    }
                };
                let mut given: Vec<&str> = Vec::new();
                for (field, value) in fields {
                    let found = self.infer(value, scope, context);
                    if given.contains(&field.name.as_str()) {
                        self.out.push(
                            Diagnostic::error(
                                codes::ALREADY_DECLARED,
                                format!("field `{}` is given twice", field.name),
                                field.span,
                            )
                            .label("given again here"),
                        );
                        continue;
                    }
                    given.push(&field.name);
                    match declared.field(&field.name) {
                        Some(expected) => {
                            // A field declared twice takes a value that fits
                            // both declarations, as in Kind 2.
                            let key = (declared.name.clone(), field.name.clone());
                            let later: Vec<ast::Type> =
                                self.duplicates.get(&key).cloned().unwrap_or_default();
                            let mut types = vec![expected.clone()];
                            types.extend(later.iter().map(|ty| self.resolve(ty)));
                            for expected in types {
                                if !expected.accepts(&found) {
                                    let reason = format!("field `{}` is `{expected}`", field.name);
                                    self.mismatch(
                                        &expected,
                                        &found,
                                        value,
                                        Some((field.span, &reason)),
                                    );
                                    break;
                                }
                            }
                        }
                        None => {
                            // A field that has a value already is no fix.
                            let known: Vec<&str> = declared
                                .fields
                                .iter()
                                .map(|(name, _)| name.as_str())
                                .filter(|name| !fields.iter().any(|(other, _)| other.name == *name))
                                .collect();
                            let mut diagnostic = Diagnostic::error(
                                codes::UNKNOWN_NAME,
                                format!("`{}` has no field `{}`", declared.name, field.name),
                                field.span,
                            )
                            .label("not a field");
                            if let Some(similar) = closest(&field.name, &known) {
                                diagnostic = diagnostic.suggest(
                                    "a field with a similar name exists",
                                    field.span,
                                    similar,
                                );
                            }
                            self.out.push(diagnostic);
                        }
                    }
                }
                let missing: Vec<String> = declared
                    .fields
                    .iter()
                    .filter(|(field, _)| !given.contains(&field.as_str()))
                    .map(|(field, _)| format!("`{field}`"))
                    .collect();
                if !missing.is_empty() {
                    self.out.push(
                        Diagnostic::error(
                            codes::NOT_DEFINED,
                            format!(
                                "no value for {} {} of `{}`",
                                if missing.len() == 1 {
                                    "field"
                                } else {
                                    "fields"
                                },
                                missing.join(", "),
                                declared.name
                            ),
                            name.span,
                        )
                        .label("every field needs a value"),
                    );
                }
                Type::Record(declared)
            }
            ExprKind::Repeat { value, count } => {
                let element = self.infer(value, scope, context);
                let count_type = self.infer(count, scope, context);
                if !Type::Int.accepts(&count_type) {
                    self.mismatch(&Type::Int, &count_type, count, None);
                }
                if !self.is_fixed(count, scope) {
                    self.out.push(
                        Diagnostic::error(
                            codes::NOT_CONSTANT,
                            "the number of copies must be constant",
                            count.span,
                        )
                        .label("changes from step to step")
                        .help("use a constant, or an input declared `const`"),
                    );
                }
                Type::Array(Box::new(element), self.size_of(count))
            }
            ExprKind::Call { .. } => self.call_expr(expr, scope, context, None),
            ExprKind::When { expr: sampled, .. } => {
                self.out.push(
                    Diagnostic::error(
                        codes::CLOCK_MISMATCH,
                        "`when` can only be the whole of a case of `merge`",
                        expr.span,
                    )
                    .label("part of a larger expression here")
                    .help("as in Kind 2, sample a value only where `merge` picks it"),
                );
                self.infer(sampled, scope, context);
                Type::Error
            }
            ExprKind::Merge { on, cases } => self.merge(on, cases, expr.span, scope, context),
        }
    }

    /// A call, perhaps clocked. In a case of `merge`, `case` gives the clock
    /// of the case: an activation there may leave out its defaults, and its
    /// arguments may be sampled on that clock.
    fn call_expr(
        &mut self,
        expr: &ast::Expr,
        scope: Option<&Scope<'_>>,
        context: Context,
        case: Option<(&ast::Ident, &ast::ClockValue)>,
    ) -> Type {
        let ExprKind::Call {
            callee,
            args,
            clock,
        } = &expr.kind
        else {
            return self.infer(expr, scope, context);
        };
        // As in Kind 2, only an activation without defaults, in a case of
        // `merge`, takes arguments sampled on the case's clock.
        let samples = case.filter(|_| {
            clock.as_ref().is_some_and(|clock| {
                clock.form == ast::CallForm::Activate && clock.defaults.is_none()
            })
        });
        let found: Vec<Type> = args
            .iter()
            .map(|arg| match (&arg.kind, samples) {
                (
                    ExprKind::When {
                        expr: sampled,
                        clock: sample,
                    },
                    Some(case),
                ) => {
                    self.sampled(sample, case);
                    let ty = self.infer(sampled, scope, context);
                    self.expressions.insert(arg.span, ty.clone());
                    ty
                }
                _ => self.infer(arg, scope, context),
            })
            .collect();
        self.constant_arguments(callee, args, scope);
        let result = self.call(callee, args, &found, expr.span, context);
        if let Some(clock) = clock {
            self.call_clock(callee, clock, &result, scope, context, case);
        }
        result
    }

    /// The clocking of a call: `every`, `restart` and the defaults.
    fn call_clock(
        &mut self,
        callee: &ast::Ident,
        clock: &ast::CallClock,
        result: &Type,
        scope: Option<&Scope<'_>>,
        context: Context,
        case: Option<(&ast::Ident, &ast::ClockValue)>,
    ) {
        let word = match clock.form {
            ast::CallForm::Activate => "activate",
            ast::CallForm::Restart => "restart",
            ast::CallForm::Condact => "condact",
        };
        self.needs_memory(context, clock.span, word);
        for condition in clock.every.iter().chain(&clock.restart) {
            let found = self.infer(condition, scope, context);
            if !Type::Bool.accepts(&found) {
                self.mismatch(&Type::Bool, &found, condition, None);
            }
        }
        if let (Some(every), Some((on, ast::ClockValue::True | ast::ClockValue::False))) =
            (&clock.every, case)
        {
            // In a case of `merge` on a `bool`, the node steps on the case's clock.
            let (label, matches) = match case.map(|(_, value)| value) {
                Some(ast::ClockValue::True) => ("true", is_name(every, &on.name)),
                _ => ("false", is_negated_name(every, &on.name)),
            };
            if !matches && clock.defaults.is_none() {
                let expected = if label == "true" {
                    format!("`{}`", on.name)
                } else {
                    format!("`not {}`", on.name)
                };
                self.out.push(
                    Diagnostic::error(
                        codes::CLOCK_MISMATCH,
                        "the node steps on another clock than its case of `merge`",
                        every.span,
                    )
                    .label(format!("the case for `{label}` needs {expected} here")),
                );
            }
        }
        let outputs: Vec<Type> = match result {
            Type::Tuple(types) => types.clone(),
            Type::Error => return,
            single => vec![single.clone()],
        };
        match &clock.defaults {
            None if clock.form == ast::CallForm::Activate && case.is_none() => {
                self.out.push(
                    Diagnostic::error(
                        codes::CLOCK_MISMATCH,
                        "an activated node without `initial default` must be a case of `merge`",
                        clock.span,
                    )
                    .label("its outputs have no value before its first step")
                    .help("add `initial default` with a value for each output, as in Kind 2"),
                );
            }
            None => {}
            Some(defaults) => {
                let types: Vec<Type> = defaults
                    .iter()
                    .map(|default| self.infer(default, scope, context))
                    .collect();
                if defaults.len() != outputs.len() {
                    let plural = |count: usize| if count == 1 { "value" } else { "values" };
                    self.out.push(
                        Diagnostic::error(
                            codes::WRONG_ARGUMENT_COUNT,
                            format!(
                                "`{}` has {} {}, and {} default {} given",
                                callee.name,
                                outputs.len(),
                                if outputs.len() == 1 {
                                    "output"
                                } else {
                                    "outputs"
                                },
                                defaults.len(),
                                if defaults.len() == 1 { "is" } else { "are" },
                            ),
                            clock.span,
                        )
                        .label(format!(
                            "{} default {}",
                            defaults.len(),
                            plural(defaults.len())
                        ))
                        .help("give one default for each output"),
                    );
                    return;
                }
                for ((default, found), expected) in defaults.iter().zip(&types).zip(&outputs) {
                    if !expected.accepts(found) {
                        let reason = format!("the output of `{}` is `{expected}`", callee.name);
                        self.mismatch(expected, found, default, Some((callee.span, &reason)));
                    }
                }
            }
        }
    }

    /// `merge(c; a; b)` or `merge c (A -> a) (B -> b)`.
    fn merge(
        &mut self,
        on: &ast::Ident,
        cases: &[ast::MergeCase],
        span: Span,
        scope: Option<&Scope<'_>>,
        context: Context,
    ) -> Type {
        let clock_type = self.name(&on.name, on.span, scope, context);
        self.expressions.insert(on.span, clock_type.clone());
        // The labels that the cases must have, in order for a `bool`.
        match &clock_type {
            Type::Bool => {
                let labels: Vec<&ast::ClockValue> = cases.iter().map(|case| &case.label).collect();
                if labels != [&ast::ClockValue::True, &ast::ClockValue::False] {
                    self.out.push(
                        Diagnostic::error(
                            codes::CLOCK_MISMATCH,
                            format!(
                                "the cases of `merge` on `{}` are not `true`, then `false`",
                                on.name
                            ),
                            span,
                        )
                        .label("one case for `true`, then one for `false`, as in Kind 2"),
                    );
                }
            }
            Type::Enum(enumeration) => {
                let mut seen: Vec<&str> = Vec::new();
                for case in cases {
                    let ast::ClockValue::Variant(label) = &case.label else {
                        self.out.push(
                            Diagnostic::error(
                                codes::CLOCK_MISMATCH,
                                format!(
                                    "`{}` is not a value of `{}`",
                                    label_text(&case.label),
                                    enumeration.name
                                ),
                                case.label_span,
                            )
                            .label(format!("`{}` is an enumeration", on.name)),
                        );
                        continue;
                    };
                    if !enumeration.variants.contains(&label.name) {
                        self.out.push(unknown(
                            &format!("value of `{}`", enumeration.name),
                            &label.name,
                            label.span,
                            &enumeration
                                .variants
                                .iter()
                                .map(String::as_str)
                                .collect::<Vec<_>>(),
                        ));
                    } else if seen.contains(&label.name.as_str()) {
                        self.out.push(
                            Diagnostic::error(
                                codes::CLOCK_MISMATCH,
                                format!("`{}` has two cases", label.name),
                                label.span,
                            )
                            .label("a second case for this value"),
                        );
                    }
                    seen.push(&label.name);
                }
                let missing: Vec<String> = enumeration
                    .variants
                    .iter()
                    .filter(|variant| !seen.contains(&variant.as_str()))
                    .map(|variant| format!("`{variant}`"))
                    .collect();
                if !missing.is_empty() {
                    self.out.push(
                        Diagnostic::error(
                            codes::CLOCK_MISMATCH,
                            format!("`merge` has no case for {}", missing.join(", ")),
                            span,
                        )
                        .label(format!(
                            "every value of `{}` needs a case",
                            enumeration.name
                        )),
                    );
                }
            }
            Type::Error => {}
            other => {
                self.out.push(
                    Diagnostic::error(
                        codes::MISMATCHED_TYPES,
                        format!("`merge` cannot be on `{other}`"),
                        on.span,
                    )
                    .label("a clock is a `bool` or an enumeration"),
                );
            }
        }

        let nested = self.in_merge > 0;
        self.in_merge += 1;
        let mut result = Type::Error;
        let mut first: Option<&ast::Expr> = None;
        for case in cases {
            let ty = match &case.expr.kind {
                ExprKind::When {
                    expr: sampled,
                    clock,
                } => {
                    if nested {
                        // Kind 2 reports this as a clock mismatch too.
                        self.out.push(
                            Diagnostic::error(
                                codes::CLOCK_MISMATCH,
                                "a `merge` inside a case of another `merge` cannot sample its cases",
                                case.expr.span,
                            )
                            .label("sampled with `when` here")
                            .help("leave out `when` here: `merge(d; a; b)` is the same value"),
                        );
                    } else {
                        self.sampled(clock, (on, &case.label));
                    }
                    let ty = match &sampled.kind {
                        ExprKind::Call { .. } => {
                            self.call_expr(sampled, scope, context, Some((on, &case.label)))
                        }
                        _ => self.infer(sampled, scope, context),
                    };
                    let ty = ty.widened();
                    self.expressions.insert(sampled.span, ty.clone());
                    self.expressions.insert(case.expr.span, ty.clone());
                    ty
                }
                ExprKind::Call { .. } => {
                    let ty = self.call_expr(&case.expr, scope, context, Some((on, &case.label)));
                    let ty = ty.widened();
                    self.expressions.insert(case.expr.span, ty.clone());
                    ty
                }
                _ => self.infer(&case.expr, scope, context),
            };
            match first {
                None => {
                    first = Some(&case.expr);
                    result = ty;
                }
                Some(first) if !result.accepts(&ty) && ty != Type::Error => {
                    self.mismatch(
                        &result,
                        &ty,
                        &case.expr,
                        Some((first.span, "the first case has this type")),
                    );
                }
                Some(_) if result == Type::Error => result = ty,
                Some(_) => {}
            }
        }
        self.in_merge -= 1;
        result
    }

    /// `e when c` in a case of `merge` on `on`, for the label `label`: the
    /// clock must be the case's.
    fn sampled(&mut self, clock: &ast::Clock, (on, label): (&ast::Ident, &ast::ClockValue)) {
        let same_value = match (&clock.value, label) {
            (ast::ClockValue::Variant(a), ast::ClockValue::Variant(b)) => a.name == b.name,
            (a, b) => a == b,
        };
        if clock.name.name != on.name || !same_value {
            let expected = match label {
                ast::ClockValue::True => on.name.clone(),
                ast::ClockValue::False => format!("not {}", on.name),
                ast::ClockValue::Variant(variant) => format!("{}({})", variant.name, on.name),
            };
            self.out.push(
                Diagnostic::error(
                    codes::CLOCK_MISMATCH,
                    "the value is sampled on another clock than its case of `merge`",
                    clock.span,
                )
                .label(format!(
                    "the case for `{}` needs `when {expected}`",
                    label_text(label)
                ))
                .suggest("sample it on the case's clock", clock.span, expected),
            );
        }
    }

    fn name(
        &mut self,
        name: &str,
        span: Span,
        scope: Option<&Scope<'_>>,
        context: Context,
    ) -> Type {
        let var = scope.and_then(|scope| scope.vars.get(name));
        if let Some(var) = var {
            let fixed = matches!(var.kind, VarKind::Constant | VarKind::ConstantInput);
            if context == Context::Constant && !fixed {
                self.out.push(
                    Diagnostic::error(
                        codes::NOT_CONSTANT,
                        format!("the value of a constant cannot use the variable `{name}`"),
                        span,
                    )
                    .label("changes from step to step")
                    .secondary(var.span, "declared as a variable here")
                    .help("use a local variable with an equation instead of a constant"),
                );
            }
            return var.ty.clone();
        }
        if let Some(constant) = self.constants.get(name) {
            return constant.ty.clone();
        }
        if let Some(variant) = self.variants.get(name) {
            return Type::Enum(variant.ty.clone());
        }
        let mut known: Vec<&str> = self.constants.keys().map(String::as_str).collect();
        known.extend(self.variants.keys().map(String::as_str));
        if let Some(scope) = scope {
            known.extend(scope.vars.keys().map(String::as_str));
        }
        self.out.push(unknown("variable", name, span, &known));
        Type::Error
    }

    /// An argument for an input declared `const` must itself be fixed for the
    /// whole run.
    fn constant_arguments(
        &mut self,
        callee: &ast::Ident,
        args: &[ast::Expr],
        scope: Option<&Scope<'_>>,
    ) {
        let Some(signature) = self.nodes.get(&callee.name).cloned() else {
            return;
        };
        for (index, arg) in args.iter().enumerate() {
            let constant = signature
                .constant_inputs
                .get(index)
                .copied()
                .unwrap_or(false);
            if !constant || self.is_fixed(arg, scope) {
                continue;
            }
            let name = signature
                .inputs
                .get(index)
                .map_or("", |(name, _)| name.as_str());
            self.out.push(
                Diagnostic::error(
                    codes::NOT_CONSTANT,
                    format!(
                        "input `{name}` of `{}` is constant, and this argument is not",
                        callee.name
                    ),
                    arg.span,
                )
                .label("changes from step to step")
                .secondary(signature.span, format!("`{name}` is declared `const` here")),
            );
        }
    }

    /// Whether `expr` has the same value in every step: it uses constants and
    /// constant inputs only, and no memory.
    fn is_fixed(&self, expr: &ast::Expr, scope: Option<&Scope<'_>>) -> bool {
        let mut fixed = true;
        expr.walk(&mut |part| match &part.kind {
            ExprKind::Name(name) => {
                let var = scope.and_then(|scope| scope.vars.get(name));
                fixed &= match var {
                    Some(var) => matches!(var.kind, VarKind::Constant | VarKind::ConstantInput),
                    None => self.constants.contains_key(name) || self.variants.contains_key(name),
                };
            }
            ExprKind::Unary {
                op: UnaryOp::Pre, ..
            }
            | ExprKind::Binary {
                op: BinaryOp::Arrow | BinaryOp::Fby,
                ..
            } => fixed = false,
            ExprKind::Call { callee, .. } => {
                fixed &= self
                    .nodes
                    .get(&callee.name)
                    .is_some_and(|signature| signature.kind == ast::NodeKind::Function);
            }
            _ => {}
        });
        fixed
    }

    /// A conversion such as `uint16 e` reaches as far right as it can, as in
    /// Kind 2: `uint16 a -> b` is `uint16 (a -> b)`. If that left a problem
    /// in its operand, the first problem since `reported` says so.
    fn explain_reach(
        &mut self,
        target: ast::MachineType,
        op_span: Span,
        operand: &ast::Expr,
        reported: usize,
    ) {
        let (ExprKind::Binary { lhs: first, .. }
        | ExprKind::If {
            condition: first, ..
        }) = &operand.kind
        else {
            return;
        };
        let between = self
            .source
            .get(op_span.end..operand.span.start)
            .unwrap_or("");
        if between.contains('(') || self.out.len() == reported {
            return;
        }
        let first_text = self
            .source
            .get(first.span.start..first.span.end)
            .unwrap_or("");
        let whole = Span::new(op_span.start, first.span.end);
        let problem = self.out[reported].clone();
        self.out[reported] = problem
            .note(format!(
                "`{target}` converts all that follows it, not only `{first_text}`"
            ))
            .suggest(
                format!("convert only `{first_text}`"),
                whole,
                format!("({target} {first_text})"),
            );
    }

    /// A value where one is expected: not the several of a call.
    fn one_value(&mut self, ty: Type, expr: &ast::Expr) -> Type {
        let Type::Tuple(values) = &ty else {
            return ty;
        };
        self.out.push(
            Diagnostic::error(
                codes::MISMATCHED_TYPES,
                format!("expected one value, found {}", values.len()),
                expr.span,
            )
            .label("the outputs of this call")
            .help("call a node with one output, or make the outputs a tuple `'(a, b)`"),
        );
        Type::Error
    }

    /// `t[0]`: the element of a tuple at a constant index, as in Kind 2.
    fn tuple_element(&mut self, tuple: &Record, index: &ast::Expr) -> Option<Type> {
        let Some(at) = self.constant_int(index, 0) else {
            self.out.push(
                Diagnostic::error(
                    codes::NOT_CONSTANT,
                    "the element of a tuple is chosen by a constant",
                    index.span,
                )
                .label("not a constant")
                .note(format!(
                    "as in Kind 2, the elements of `{}` may have different types",
                    Type::Record(tuple.clone())
                ))
                .help("write a number, or use an array"),
            );
            return None;
        };
        let element = usize::try_from(at)
            .ok()
            .and_then(|at| tuple.fields.get(at))
            .map(|(_, ty)| ty.clone());
        if element.is_some() {
            self.fields.insert(index.span, at.to_string());
        } else {
            self.out.push(
                Diagnostic::error(
                    codes::MISMATCHED_TYPES,
                    format!("`{}` has no element {at}", Type::Record(tuple.clone())),
                    index.span,
                )
                .label(format!("its elements are 0 to {}", tuple.fields.len() - 1)),
            );
        }
        element
    }

    /// `i := x` in an update of a value of type `ty`.
    fn assignment(
        &mut self,
        ty: &Type,
        updated: &ast::Expr,
        assignment: &ast::Assignment,
        scope: Option<&Scope<'_>>,
        context: Context,
    ) {
        let found = self.infer(&assignment.value, scope, context);
        let at = match &assignment.target {
            ast::Target::Index(at) => at,
            // Only after this check.
            ast::Target::Field(_) => return,
        };
        let expected = match ty {
            Type::Array(element, size) => {
                let index = self.infer(at, scope, context);
                if !Type::Int.accepts(&index) {
                    self.mismatch(&Type::Int, &index, at, None);
                }
                self.check_bounds(size, at);
                Some((**element).clone())
            }
            Type::Record(tuple) if tuple.tuple => self.tuple_element(tuple, at),
            Type::Record(record) => match &at.kind {
                ExprKind::Name(field) => match record.field(field) {
                    Some(ty) => {
                        self.fields.insert(at.span, field.clone());
                        Some(ty.clone())
                    }
                    None => {
                        let field = ast::Ident {
                            name: field.clone(),
                            span: at.span,
                        };
                        self.unknown_field(record, &field);
                        None
                    }
                },
                _ => {
                    self.out.push(
                        Diagnostic::error(
                            codes::MISMATCHED_TYPES,
                            format!("`{}` is a record: a field is changed by name", record.name),
                            at.span,
                        )
                        .label("not the name of a field"),
                    );
                    None
                }
            },
            Type::Error => None,
            other => {
                self.out.push(
                    Diagnostic::error(
                        codes::MISMATCHED_TYPES,
                        format!("`{other}` has no elements or fields to change"),
                        updated.span,
                    )
                    .label(format!("`{other}` is not an array, a record or a tuple")),
                );
                None
            }
        };
        if let Some(expected) = expected
            && !expected.accepts(&found)
        {
            self.mismatch(&expected, &found, &assignment.value, None);
        }
    }

    /// `r.f` or `r[f := x]` for a field `f` that `record` does not have.
    fn unknown_field(&mut self, record: &Record, field: &ast::Ident) {
        let known: Vec<&str> = record
            .fields
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let mut diagnostic = Diagnostic::error(
            codes::UNKNOWN_NAME,
            format!("`{}` has no field `{}`", record.name, field.name),
            field.span,
        )
        .label("not a field");
        if let Some(similar) = closest(&field.name, &known) {
            diagnostic =
                diagnostic.suggest("a field with a similar name exists", field.span, similar);
        }
        self.out.push(diagnostic.note(format!(
            "its fields are {}",
            known
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }

    /// Warns about a constant index outside an array of known size: Kind 2
    /// gives the element any value.
    fn check_bounds(&mut self, size: &Size, index: &ast::Expr) {
        let (Size::Known(size), Some(at)) = (size, self.constant_int(index, 0)) else {
            return;
        };
        if (0..*size).contains(&at) {
            return;
        }
        self.out.push(
            Diagnostic::warning(
                codes::OUT_OF_BOUNDS,
                format!("index {at} is outside an array of {size}"),
                index.span,
            )
            .label(format!("the indices are 0 to {}", size - 1))
            .note("the element there can have any value, as in Kind 2"),
        );
    }

    fn needs_memory(&mut self, context: Context, span: Span, what: &str) {
        if context != Context::Function {
            return;
        }
        self.out.push(
            Diagnostic::error(
                codes::STATE_IN_FUNCTION,
                format!("`{what}` cannot be used in a function"),
                span,
            )
            .label("needs memory from one step to the next")
            .note("the outputs of a function depend only on its inputs in the same step")
            .help("declare it with `node` instead of `function`"),
        );
    }

    fn unary(
        &mut self,
        op: UnaryOp,
        op_span: Span,
        operand: &ast::Expr,
        ty: Type,
        context: Context,
    ) -> Type {
        match op {
            UnaryOp::Pre => {
                self.needs_memory(context, op_span, "pre");
                ty
            }
            UnaryOp::Not => {
                if !Type::Bool.accepts(&ty) {
                    self.mismatch(
                        &Type::Bool,
                        &ty,
                        operand,
                        Some((op_span, "`not` takes a `bool`")),
                    );
                }
                Type::Bool
            }
            UnaryOp::Neg => {
                if !ty.is_number() {
                    self.operand_kind(op_span, "-", "a number", operand, &ty);
                    return Type::Error;
                }
                ty
            }
            UnaryOp::BitNot => match ty {
                Type::Machine(_) | Type::Error => ty,
                // On a `bool`, `!` is the `not` of other languages.
                Type::Bool => {
                    self.out.push(
                        Diagnostic::error(
                            lustre_parser::codes::FOREIGN_OPERATOR,
                            "`!` is not a Lustre operator on `bool`",
                            op_span,
                        )
                        .label("Lustre writes `not`")
                        .note("on machine integers, `!` flips every bit")
                        .suggest("use `not`", op_span, "not "),
                    );
                    Type::Bool
                }
                _ => {
                    self.operand_kind(op_span, "!", "a machine integer", operand, &ty);
                    Type::Error
                }
            },
            // Kind 2 also accepts a conversion that changes nothing.
            UnaryOp::ToInt => {
                if !ty.is_number() {
                    self.operand_kind(op_span, "int", "a number", operand, &ty);
                }
                Type::Int
            }
            UnaryOp::ToReal => {
                if let Type::Machine(_) = ty {
                    self.operand_kind(op_span, "real", "an `int` or a `real`", operand, &ty);
                    if let Some(last) = self.out.last_mut() {
                        *last = last
                            .clone()
                            .help("convert it to `int` first: `real (int x)`");
                    }
                } else if !ty.is_numeric() {
                    self.operand_kind(op_span, "real", "a number", operand, &ty);
                }
                Type::Real
            }
            UnaryOp::ToMachine(target) => {
                match &ty {
                    Type::Int | Type::Error => {}
                    Type::Machine(from) if from.signed == target.signed => {}
                    Type::Machine(from) => {
                        let wanted = if target.signed {
                            "a signed"
                        } else {
                            "an unsigned"
                        };
                        self.operand_kind(
                            op_span,
                            &target.to_string(),
                            &format!("an `int` or {wanted} machine integer"),
                            operand,
                            &ty,
                        );
                        if let Some(last) = self.out.last_mut() {
                            *last = last.clone().help(format!(
                                "Kind 2 does not convert `{from}` to `{target}` directly; go \
                                 through `int`: `{target} (int x)`"
                            ));
                        }
                    }
                    _ => self.operand_kind(
                        op_span,
                        &target.to_string(),
                        "an `int` or a machine integer",
                        operand,
                        &ty,
                    ),
                }
                Type::Machine(target)
            }
        }
    }

    fn operand_kind(
        &mut self,
        op_span: Span,
        symbol: &str,
        wanted: &str,
        operand: &ast::Expr,
        ty: &Type,
    ) {
        self.out.push(
            Diagnostic::error(
                codes::MISMATCHED_TYPES,
                format!("`{symbol}` cannot be applied to `{ty}`"),
                operand.span,
            )
            .label(format!("expected {wanted}, found `{ty}`"))
            .secondary(op_span, format!("`{symbol}` takes {wanted}")),
        );
    }

    fn binary(
        &mut self,
        op: BinaryOp,
        op_span: Span,
        (lhs, left): (&ast::Expr, Type),
        (rhs, right): (&ast::Expr, Type),
    ) -> Type {
        use BinaryOp::*;
        let symbol = binary_symbol(op);
        if let Some(plain) = match op {
            AndThen => Some("and"),
            OrElse => Some("or"),
            LazyImplies => Some("=>"),
            _ => None,
        } {
            self.stateless_operands(&format!("an operand of `{symbol}`"), plain, &[lhs, rhs]);
        }
        if matches!(op, Lsh | Rsh) {
            return self.shift(symbol, op_span, (lhs, left), (rhs, right));
        }
        // Next to a `bool`, `&&` and `||` are the `and` and `or` of other
        // languages. They bind tighter than comparisons, so `a && x > 0`
        // reads as `(a && x) > 0`: an operand may be the `int` of a comparison.
        let on_bool = |ty: &Type| matches!(ty, Type::Bool);
        let on_machine = |ty: &Type| matches!(ty, Type::Machine(_));
        if matches!(op, BitAnd | BitOr)
            && (on_bool(&left) || on_bool(&right))
            && !on_machine(&left)
            && !on_machine(&right)
        {
            let lustre = if op == BitAnd { "and" } else { "or" };
            self.out.push(
                Diagnostic::error(
                    lustre_parser::codes::FOREIGN_OPERATOR,
                    format!("`{symbol}` is not a Lustre operator on `bool`"),
                    op_span,
                )
                .label(format!("Lustre writes `{lustre}`"))
                .note(format!(
                    "on machine integers, `{symbol}` is a bitwise {lustre}; it binds tighter than `*`"
                ))
                .suggest(format!("use `{lustre}`"), op_span, lustre),
            );
            return Type::Bool;
        }
        let machine = |ty: &Type| matches!(ty, Type::Machine(_));
        let machines = machine(&left) || machine(&right);
        let (wanted, result) = match op {
            Add | Sub | Mul | Div | Lt | Le | Gt | Ge if machines => {
                ("two numbers of the same type", None)
            }
            Add | Sub | Mul | Div => ("two `int` or two `real` operands", None),
            IntDiv | Mod if machines => ("two machine integers of the same type", None),
            BitAnd | BitOr => ("two machine integers of the same type", None),
            IntDiv | Mod => ("two `int` operands", None),
            Lt | Le | Gt | Ge => ("two `int` or two `real` operands", None),
            Eq | Ne => ("two operands of the same type", Some(Type::Bool)),
            And | AndThen | Or | OrElse | Xor | Implies | LazyImplies => {
                ("two `bool` operands", Some(Type::Bool))
            }
            Arrow | Fby | Lsh | Rsh => ("two operands of the same type", None),
        };
        let result = match op {
            Lt | Le | Gt | Ge => Some(Type::Bool),
            _ => result,
        };
        let fits = |ty: &Type| match op {
            Add | Sub | Mul | Lt | Le | Gt | Ge => ty.is_number(),
            // On machine integers, `/` is `div`, as in Kind 2.
            Div => ty.is_number(),
            IntDiv | Mod => Type::Int.accepts(ty) || machine(ty),
            And | AndThen | Or | OrElse | Xor | Implies | LazyImplies => Type::Bool.accepts(ty),
            BitAnd | BitOr => machine(ty) || *ty == Type::Error,
            Eq | Ne | Arrow | Fby | Lsh | Rsh => true,
        };

        if fits(&left) && fits(&right) && left.accepts(&right) {
            // The type of the operands, where it is known.
            let operands = if left == Type::Error { right } else { left };
            return result.unwrap_or(operands);
        }
        let mut diagnostic = Diagnostic::error(
            codes::MISMATCHED_TYPES,
            format!("`{symbol}` cannot be applied to `{left}` and `{right}`"),
            op_span,
        )
        .label(format!("takes {wanted}"))
        .secondary(lhs.span, format!("`{left}`"))
        .secondary(rhs.span, format!("`{right}`"));
        let enumeration = |ty: &Type| matches!(ty, Type::Enum(_));
        if matches!(op, Lt | Le | Gt | Ge) && (enumeration(&left) || enumeration(&right)) {
            diagnostic = diagnostic.note("the values of an enumeration have no order");
        }
        // The usual cause is an `int` literal next to a `real` or a machine
        // integer.
        let literal_fix = match (&left, &right) {
            (Type::Int, Type::Real | Type::Machine(_)) => {
                literal_as(lhs, &right).map(|fix| (fix, right.clone()))
            }
            (Type::Real | Type::Machine(_), Type::Int) => {
                literal_as(rhs, &left).map(|fix| (fix, left.clone()))
            }
            _ => None,
        };
        diagnostic = match literal_fix {
            Some(((span, replacement), ty)) => {
                diagnostic.suggest(format!("write the literal as `{ty}`"), span, replacement)
            }
            None if matches!(op, BitAnd | BitOr) => diagnostic.help(format!(
                "`{symbol}` works bit by bit on two machine integers of one type, such as `uint8`"
            )),
            None if left.is_numeric() && right.is_numeric() => {
                diagnostic.help("convert one operand with `real` or `int`")
            }
            None if left.is_number() && right.is_number() => {
                let target = if machine(&left) { &left } else { &right };
                diagnostic.help(format!("convert one operand, with `int` or `{target}`"))
            }
            None => diagnostic,
        };
        self.out.push(diagnostic);
        result.unwrap_or(Type::Error)
    }

    /// `a lsh b` and `a rsh b`: `a` a machine integer, `b` an unsigned one
    /// of the same width.
    fn shift(
        &mut self,
        symbol: &str,
        op_span: Span,
        (lhs, left): (&ast::Expr, Type),
        (rhs, right): (&ast::Expr, Type),
    ) -> Type {
        match (&left, &right) {
            (Type::Machine(_), Type::Error) => return left,
            (Type::Error, _) => return Type::Error,
            (Type::Machine(value), Type::Machine(amount))
                if !amount.signed && amount.bits == value.bits =>
            {
                return left;
            }
            _ => {}
        }
        let mut diagnostic = Diagnostic::error(
            codes::MISMATCHED_TYPES,
            format!("`{symbol}` cannot be applied to `{left}` and `{right}`"),
            op_span,
        )
        .label("takes a machine integer, and an unsigned one of the same width")
        .secondary(lhs.span, format!("`{left}`"))
        .secondary(rhs.span, format!("`{right}`"));
        if let Type::Machine(value) = left {
            let amount = ast::MachineType {
                signed: false,
                bits: value.bits,
            };
            diagnostic = match literal_as(rhs, &Type::Machine(amount)) {
                Some((span, replacement)) => {
                    diagnostic.suggest(format!("write the amount as `{amount}`"), span, replacement)
                }
                None => diagnostic.help(format!("the amount must be a `{amount}`")),
            };
        }
        self.out.push(diagnostic);
        if matches!(left, Type::Machine(_)) {
            left
        } else {
            Type::Error
        }
    }

    fn call(
        &mut self,
        callee: &ast::Ident,
        args: &[ast::Expr],
        found: &[Type],
        span: Span,
        context: Context,
    ) -> Type {
        let Some(signature) = self.nodes.get(&callee.name).cloned() else {
            let known: Vec<&str> = self.nodes.keys().map(String::as_str).collect();
            let mut diagnostic = unknown("node", &callee.name, callee.span, &known);
            if self.contracts.declared(&callee.name).is_some() {
                diagnostic = diagnostic
                    .note(format!("`{}` is a contract, not a node", callee.name))
                    .help(format!(
                        "a node uses it with `import {}(...) returns (...);` in its contract",
                        callee.name
                    ));
            }
            self.out.push(diagnostic);
            return Type::Error;
        };

        if signature.kind == ast::NodeKind::Node && context != Context::Node {
            let caller = if context == Context::Function {
                "a function"
            } else {
                "the value of a constant"
            };
            self.out.push(
                Diagnostic::error(
                    codes::STATE_IN_FUNCTION,
                    format!("{caller} cannot call the node `{}`", callee.name),
                    callee.span,
                )
                .label("a node may keep state")
                .secondary(signature.span, "declared as a node here")
                .note("only functions can be called here"),
            );
        }

        if args.len() != signature.inputs.len() {
            let plural = |count: usize| if count == 1 { "argument" } else { "arguments" };
            self.out.push(
                Diagnostic::error(
                    codes::WRONG_ARGUMENT_COUNT,
                    format!(
                        "`{}` takes {} {}, and {} {} given",
                        callee.name,
                        signature.inputs.len(),
                        plural(signature.inputs.len()),
                        args.len(),
                        if args.len() == 1 { "is" } else { "are" },
                    ),
                    span,
                )
                .label(format!("{} {}", args.len(), plural(args.len())))
                .secondary(signature.span, "declared here"),
            );
            return signature.result();
        }

        for ((arg, found), (name, expected)) in args.iter().zip(found).zip(&signature.inputs) {
            if !expected.accepts(found) {
                let reason = match crate::generated::written(&callee.name) {
                    Some(written) => format!("{written} of type `{expected}`"),
                    None => format!("input `{name}` of `{}` is `{expected}`", callee.name),
                };
                self.mismatch(expected, found, arg, Some((signature.span, &reason)));
            }
        }
        signature.result()
    }

    /// Reports that `expr` has type `found` where `expected` is required.
    fn mismatch(
        &mut self,
        expected: &Type,
        found: &Type,
        expr: &ast::Expr,
        reason: Option<(Span, &str)>,
    ) {
        let mut diagnostic =
            Diagnostic::error(codes::MISMATCHED_TYPES, "mismatched types", expr.span)
                .label(format!("expected `{expected}`, found `{found}`"));
        if let Some((span, text)) = reason {
            diagnostic = diagnostic.secondary(span, text);
        }
        if let Some((span, replacement)) = literal_as(expr, expected) {
            diagnostic = diagnostic.suggest(
                format!("write the literal as `{expected}`"),
                span,
                replacement,
            );
        } else if expected.is_numeric() && found.is_numeric() {
            diagnostic = diagnostic.help(format!("convert the value with `{expected} ...`"));
        }
        // `(a, b)` and the outputs of a call are several values; `'(a, b)` is
        // one, as in Kind 2.
        let tuple = |ty: &Type| matches!(ty, Type::Record(record) if record.tuple);
        if tuple(expected) && matches!(found, Type::Tuple(_)) {
            diagnostic = diagnostic
                .note("these are several values, and a tuple is one")
                .help("write a tuple as `'(a, b)`");
        } else if matches!(expected, Type::Tuple(_)) && tuple(found) {
            diagnostic = diagnostic
                .note("this is one value, a tuple, and several are expected")
                .help("read its elements one by one: `t[0]`, `t[1]`");
        }
        self.out.push(diagnostic);
    }
}

/// Whether `expr` is the variable `name`.
fn is_name(expr: &ast::Expr, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Name(found) if found == name)
}

/// Whether `expr` is `not name`.
fn is_negated_name(expr: &ast::Expr, name: &str) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Unary { op: UnaryOp::Not, operand, .. } if is_name(operand, name)
    )
}

/// A label of `merge` as written.
fn label_text(label: &ast::ClockValue) -> &str {
    match label {
        ast::ClockValue::True => "true",
        ast::ClockValue::False => "false",
        ast::ClockValue::Variant(variant) => &variant.name,
    }
}

fn unknown(what: &str, name: &str, span: Span, known: &[&str]) -> Diagnostic {
    let diagnostic = Diagnostic::error(
        codes::UNKNOWN_NAME,
        format!("unknown {what} `{name}`"),
        span,
    )
    .label("not declared");
    match closest(name, known) {
        Some(similar) => diagnostic.suggest(
            format!("a {what} with a similar name exists"),
            span,
            similar,
        ),
        None => diagnostic,
    }
}

/// The first place where `expr` reads an output of the node in the same
/// step, directly or through a ghost in `reading`: not under `pre`, and not
/// on the right of `fby`. The name read, and its place.
fn current_output(
    expr: &ast::Expr,
    scope: &Scope<'_>,
    reading: &BTreeMap<String, (Span, String)>,
) -> Option<(Span, String)> {
    match &expr.kind {
        ExprKind::Unary {
            op: UnaryOp::Pre, ..
        } => None,
        ExprKind::Binary {
            op: BinaryOp::Fby,
            lhs,
            ..
        } => current_output(lhs, scope, reading),
        ExprKind::Name(name) => {
            let var = scope.vars.get(name)?;
            let read = var.kind == VarKind::Output
                || (var.kind == VarKind::Ghost && reading.contains_key(name));
            read.then(|| (expr.span, name.clone()))
        }
        _ => expr
            .children()
            .into_iter()
            .find_map(|child| current_output(child, scope, reading)),
    }
}

/// How to write the literal `expr` so that it has type `wanted`, if `expr` is
/// a literal of the other numeric type and nothing is lost.
fn literal_as(expr: &ast::Expr, wanted: &Type) -> Option<(Span, String)> {
    match (&expr.kind, wanted) {
        (ExprKind::Int(text), Type::Real) => Some((expr.span, format!("{text}.0"))),
        (ExprKind::Int(text), Type::Machine(machine)) => {
            Some((expr.span, format!("({machine} {text})")))
        }
        (ExprKind::Real(text), Type::Int) => {
            let (whole, fraction) = text.split_once('.')?;
            let exact = !whole.is_empty() && fraction.chars().all(|c| c == '0');
            exact.then(|| (expr.span, whole.to_owned()))
        }
        _ => None,
    }
}

fn binary_symbol(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::IntDiv => "div",
        BinaryOp::Mod => "mod",
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Eq => "=",
        BinaryOp::Ne => "<>",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::And => "and",
        BinaryOp::AndThen => "and then",
        BinaryOp::Or => "or",
        BinaryOp::OrElse => "or else",
        BinaryOp::Xor => "xor",
        BinaryOp::Implies => "=>",
        BinaryOp::LazyImplies => "==>",
        BinaryOp::Arrow => "->",
        BinaryOp::Fby => "fby",
        BinaryOp::Lsh => "lsh",
        BinaryOp::Rsh => "rsh",
        BinaryOp::BitAnd => "&&",
        BinaryOp::BitOr => "||",
    }
}

/// The known name that `name` is most likely a misspelling of.
fn closest<'a>(name: &str, known: &[&'a str]) -> Option<&'a str> {
    let limit = if name.chars().count() > 4 { 2 } else { 1 };
    known
        .iter()
        .map(|candidate| (edit_distance(name, candidate), *candidate))
        .filter(|(distance, _)| *distance > 0 && *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

/// The number of single-character insertions, deletions, substitutions and
/// swaps of neighbours that turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let substitution = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = substitution.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

/// `a and b`, `a, b, and c`.
fn list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

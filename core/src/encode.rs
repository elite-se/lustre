//! Turns a node into SMT constraints over step-indexed variables.
//!
//! Every call of a node becomes its own instance with its own variables, so
//! the result is flat. Each variable `x` of each instance has one solver
//! constant per position: `path.x@k`. An equation `x = e` becomes
//! `path.x@k = [e at k]` for every position `k`.
//!
//! `pre e` at position `k` is `e` at position `k - 1`. At position 0 there is
//! no earlier position, so it is a fresh, unconstrained constant. That fits
//! both uses of an unrolling:
//!
//! - [`Mode::Initial`]: position 0 is the first step of a run. Lustre leaves
//!   `pre` undefined there, and Kind 2 lets it take any value. `a -> b` is `a`.
//! - [`Mode::Arbitrary`]: position 0 is some later step of a run, reached in
//!   an unknown way. Whatever came before is unknown, so any value is right.
//!   `a -> b` is `b` at every position.

use std::collections::{HashMap, HashSet};

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};

use crate::smt::{Sort, Term, field_symbol, record_symbol, variant_symbol};
use crate::types::{Enum, MachineType, Size, Type};
use crate::value::parse_real;
use crate::{Analysis, Span};
use num_bigint::BigInt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Initial,
    Arbitrary,
}

/// One copy of a node: the root, or the target of one call.
struct Instance<'a> {
    path: String,
    node: &'a ast::Node,
    /// For each call in the body: the place of the call, its arguments, and
    /// the instance behind it.
    calls: Vec<(Span, &'a [ast::Expr], usize)>,
}

/// A property of the root node or of a node that it calls. A node that is
/// called in several places has one property per instance.
pub(crate) struct Property<'a> {
    pub span: Span,
    pub name: Option<String>,
    /// The instance that the property belongs to; 0 is the root.
    pub instance: usize,
    check: Check<'a>,
}

/// What a property says.
enum Check<'a> {
    /// A property written in the program.
    Expr(&'a ast::Expr),
    /// A variable of a subrange type stays in its range.
    Range { variable: &'a str, ty: &'a Type },
}

/// A `pre` or `fby` of an instance, and the operand whose value it keeps.
pub(crate) struct Delayed<'a> {
    pub instance: usize,
    pub expr: &'a ast::Expr,
    pub operand: &'a ast::Expr,
    /// The indexed definition it is part of, if any: then it keeps a value
    /// per element.
    pub owner: Option<&'a ast::Equation>,
}

/// Names in the program paired with their names in the solver.
pub(crate) type Named = Vec<(String, String)>;

/// The flattened program: the root node and every instance below it.
pub(crate) struct System<'a> {
    analysis: &'a Analysis,
    instances: Vec<Instance<'a>>,
    pub properties: Vec<Property<'a>>,
}

/// What one position adds to the solver.
#[derive(Default)]
pub(crate) struct Position {
    pub declarations: Vec<(String, Sort)>,
    pub constraints: Vec<Term>,
}

impl<'a> System<'a> {
    pub(crate) fn new(analysis: &'a Analysis, root: &str) -> Result<Self, String> {
        let nodes: HashMap<&str, &ast::Node> = analysis
            .program
            .nodes()
            .map(|node| (node.name.name.as_str(), node))
            .collect();
        let root = *nodes
            .get(root)
            .ok_or_else(|| format!("the program has no node `{root}`"))?;

        let mut system = System {
            analysis,
            instances: Vec::new(),
            properties: Vec::new(),
        };
        system.instantiate(&nodes, root, root.name.name.clone());
        let mut properties: Vec<Property<'a>> = system
            .instances
            .iter()
            .enumerate()
            .flat_map(|(instance, each)| {
                each.node.body.iter().filter_map(move |item| match item {
                    ast::Item::Property(property) => Some(Property {
                        span: property.span,
                        name: property.name.clone(),
                        instance,
                        check: Check::Expr(&property.expr),
                    }),
                    _ => None,
                })
            })
            .collect();
        // Subranges, as in Kind 2: the outputs and local variables of the
        // root, and the inputs and outputs of every call, stay in their
        // ranges. The inputs of the root are assumed to (`position`).
        for (instance, each) in system.instances.iter().enumerate() {
            let node = each.node;
            let decls: Vec<&'a ast::VarDecl> = if instance == 0 {
                node.outputs.iter().chain(&node.locals).collect()
            } else {
                node.inputs.iter().chain(&node.outputs).collect()
            };
            for decl in decls {
                let name = decl.name.name.as_str();
                let Some(ty) = analysis
                    .symbols
                    .variables
                    .get(&node.name.name)
                    .and_then(|variables| variables.get(name))
                    .filter(|ty| ty.has_range())
                else {
                    continue;
                };
                properties.push(Property {
                    span: decl.name.span,
                    name: Some(format!("{name} in {}", ty.range_text())),
                    instance,
                    check: Check::Range { variable: name, ty },
                });
            }
        }
        system.properties = properties;
        Ok(system)
    }

    fn instantiate(
        &mut self,
        nodes: &HashMap<&str, &'a ast::Node>,
        node: &'a ast::Node,
        path: String,
    ) -> usize {
        let index = self.instances.len();
        self.instances.push(Instance {
            path: path.clone(),
            node,
            calls: Vec::new(),
        });

        let mut calls = Vec::new();
        let mut collect = |expr: &'a ast::Expr| {
            if let ExprKind::Call { callee, args } = &expr.kind {
                calls.push((expr.span, callee.name.as_str(), args.as_slice()));
            }
        };
        for item in &node.body {
            match item {
                ast::Item::Equation(equation) => equation.rhs.walk(&mut collect),
                ast::Item::Assert(assert) => assert.expr.walk(&mut collect),
                ast::Item::Property(property) => property.expr.walk(&mut collect),
            }
        }
        for bound in node.bounds() {
            bound.walk(&mut collect);
        }
        for (span, callee, args) in calls {
            if let Some(target) = nodes.get(callee) {
                let child =
                    self.instantiate(nodes, target, format!("{path}/{callee}@{}", span.start));
                self.instances[index].calls.push((span, args, child));
            }
        }
        index
    }

    /// Every instance with its path and node; the root comes first.
    pub(crate) fn instances(&self) -> impl Iterator<Item = (&str, &'a ast::Node)> {
        self.instances
            .iter()
            .map(|instance| (instance.path.as_str(), instance.node))
    }

    /// Every `pre` and `fby` in the equations and assertions of every
    /// instance, with its operand: what a run remembers from one step to the
    /// next. Properties are left out; they do not change what a run does.
    pub(crate) fn delayed(&self) -> Vec<Delayed<'a>> {
        let mut delayed = Vec::new();
        for (instance, each) in self.instances.iter().enumerate() {
            // The bounds of subranges are read in every step, like assertions.
            let bounds = each.node.bounds().into_iter().map(|bound| (bound, None));
            let items = each.node.body.iter().filter_map(|item| match item {
                ast::Item::Equation(equation) => Some((
                    &equation.rhs,
                    (!equation.indices.is_empty()).then_some(equation),
                )),
                ast::Item::Assert(assert) => Some((&assert.expr, None)),
                ast::Item::Property(_) => None,
            });
            for (expr, owner) in items.chain(bounds) {
                expr.walk(&mut |expr: &'a ast::Expr| match &expr.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Pre,
                        operand,
                        ..
                    } => delayed.push(Delayed {
                        instance,
                        expr,
                        operand,
                        owner,
                    }),
                    ExprKind::Binary {
                        op: BinaryOp::Fby,
                        rhs,
                        ..
                    } => delayed.push(Delayed {
                        instance,
                        expr,
                        operand: rhs,
                        owner,
                    }),
                    _ => {}
                });
            }
        }
        delayed
    }

    /// Where the instance of a property sits, as a chain of calls from the
    /// root: `top/counter@120`. `None` for the root itself.
    pub(crate) fn path_of(&self, property: &Property<'_>) -> Option<&str> {
        (property.instance != 0).then(|| self.instances[property.instance].path.as_str())
    }

    /// The abstract types of the program, each of which is a solver sort.
    pub(crate) fn sorts(&self) -> Vec<String> {
        self.analysis
            .program
            .declarations
            .iter()
            .filter_map(|declaration| match declaration {
                ast::Declaration::Type(ty) if ty.definition.is_none() => Some(ty.name.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// The enumerations of the program, each of which is a solver datatype.
    pub(crate) fn enums(&self) -> Vec<&Enum> {
        let mut enums: Vec<&Enum> = Vec::new();
        for enumeration in self.analysis.symbols.variants.values() {
            if !enums.iter().any(|known| known.name == enumeration.name) {
                enums.push(enumeration);
            }
        }
        enums
    }

    /// The record types of the program, each after the records its fields
    /// use: each is a solver datatype.
    pub(crate) fn records(&self) -> Vec<(String, Vec<(String, Sort)>)> {
        fn visit(ty: &Type, done: &mut Vec<String>, out: &mut Vec<(String, Vec<(String, Sort)>)>) {
            match ty {
                Type::Array(element, _) => visit(element, done, out),
                Type::Tuple(elements) => elements.iter().for_each(|ty| visit(ty, done, out)),
                Type::Record(record) if !done.contains(&record.name) => {
                    done.push(record.name.clone());
                    for (_, field) in &record.fields {
                        visit(field, done, out);
                    }
                    let fields = record
                        .fields
                        .iter()
                        .filter_map(|(name, ty)| Some((name.clone(), sort_of(ty)?)))
                        .collect();
                    out.push((record.name.clone(), fields));
                }
                _ => {}
            }
        }
        let symbols = &self.analysis.symbols;
        let mut done = Vec::new();
        let mut records = Vec::new();
        let types = symbols
            .variables
            .values()
            .flat_map(|variables| variables.values())
            .chain(symbols.constants.values())
            .chain(symbols.expressions.values());
        for ty in types {
            visit(ty, &mut done, &mut records);
        }
        records
    }

    /// The global constants without a value: one solver constant each, the
    /// same at every position.
    pub(crate) fn free_constants(&self) -> Vec<(String, String, Sort)> {
        self.analysis
            .program
            .constants()
            .filter(|constant| constant.value.is_none())
            .filter_map(|constant| {
                let name = &constant.name.name;
                let sort = sort_of(self.analysis.symbols.constants.get(name)?)?;
                Some((name.clone(), format!("const.{name}"), sort))
            })
            .collect()
    }

    /// The variables of the root node with their solver names at position
    /// `k`: the inputs, and then the outputs and the local variables.
    pub(crate) fn observed(&self, k: usize) -> (Named, Named) {
        let root = &self.instances[0];
        let names = |decls: &mut dyn Iterator<Item = &ast::VarDecl>| {
            decls
                .map(|decl| {
                    let name = &decl.name.name;
                    (name.clone(), format!("{}.{name}@{k}", root.path))
                })
                .collect()
        };
        let node = root.node;
        (
            names(&mut node.inputs.iter()),
            names(&mut node.outputs.iter().chain(&node.locals)),
        )
    }

    fn variable_type(&self, instance: &Instance<'_>, name: &str) -> Option<&Type> {
        let symbols = &self.analysis.symbols;
        symbols
            .variables
            .get(&instance.node.name.name)
            .and_then(|variables| variables.get(name))
            .or_else(|| symbols.constants.get(name))
    }
}

/// The bit vector operator of SMT-LIB for `op` on machine integers, if it
/// has its own.
fn bit_vector_symbol(op: BinaryOp, signed: bool) -> Option<&'static str> {
    Some(match (op, signed) {
        (BinaryOp::Add, _) => "bvadd",
        (BinaryOp::Sub, _) => "bvsub",
        (BinaryOp::Mul, _) => "bvmul",
        // Machine integers divide towards zero, as in Kind 2.
        (BinaryOp::IntDiv | BinaryOp::Div, true) => "bvsdiv",
        (BinaryOp::IntDiv | BinaryOp::Div, false) => "bvudiv",
        (BinaryOp::Mod, true) => "bvsrem",
        (BinaryOp::Mod, false) => "bvurem",
        (BinaryOp::Lt, true) => "bvslt",
        (BinaryOp::Lt, false) => "bvult",
        (BinaryOp::Le, true) => "bvsle",
        (BinaryOp::Le, false) => "bvule",
        (BinaryOp::Gt, true) => "bvsgt",
        (BinaryOp::Gt, false) => "bvugt",
        (BinaryOp::Ge, true) => "bvsge",
        (BinaryOp::Ge, false) => "bvuge",
        (BinaryOp::Lsh, _) => "bvshl",
        (BinaryOp::Rsh, true) => "bvashr",
        (BinaryOp::Rsh, false) => "bvlshr",
        _ => return None,
    })
}

/// `int x` for a machine integer `x`: its value as a number.
fn to_integer(machine: MachineType, value: Term) -> Term {
    let unsigned = Term::App("bv2nat", vec![value.clone()]);
    if !machine.signed {
        return unsigned;
    }
    let zero = Term::Bits(machine, BigInt::from(0));
    let size = Term::Int(BigInt::from(1) << machine.bits);
    Term::App(
        "ite",
        vec![
            Term::App("bvslt", vec![value, zero]),
            Term::App("-", vec![unsigned.clone(), size]),
            unsigned,
        ],
    )
}

/// `int8 x` and the like: from an `int`, wrapped around, or from a machine
/// integer of the same sign, cut or extended.
fn to_machine(target: MachineType, sort: Option<Sort>, value: Term) -> Term {
    match (sort, value) {
        // A literal is converted here, so that the solver sees a constant.
        (_, Term::Int(literal)) => Term::Bits(target, crate::value::wrap(target, &literal)),
        (_, Term::App("-", negated)) if matches!(negated.as_slice(), [Term::Int(_)]) => {
            let Some(Term::Int(literal)) = negated.first() else {
                unreachable!("matched above")
            };
            Term::Bits(target, crate::value::wrap(target, &-literal))
        }
        (Some(Sort::BitVec(from)), value) => match from.bits.cmp(&target.bits) {
            std::cmp::Ordering::Equal => value,
            std::cmp::Ordering::Greater => converted(
                target,
                value.clone(),
                Term::Indexed("extract", vec![target.bits - 1, 0], vec![value]),
            ),
            std::cmp::Ordering::Less => {
                let extend = if from.signed {
                    "sign_extend"
                } else {
                    "zero_extend"
                };
                converted(
                    target,
                    value.clone(),
                    Term::Indexed(extend, vec![target.bits - from.bits], vec![value]),
                )
            }
        },
        (_, value) => converted(
            target,
            value.clone(),
            Term::Indexed("int2bv", vec![target.bits], vec![value]),
        ),
    }
}

/// A conversion as the solver gets it, `term`, and as people read it.
fn converted(to: MachineType, from: Term, term: Term) -> Term {
    Term::Converted {
        to,
        from: Box::new(from),
        term: Box::new(term),
    }
}

pub(crate) fn sort_of(ty: &Type) -> Option<Sort> {
    Some(match ty {
        Type::Bool => Sort::Bool,
        Type::Int | Type::Subrange(_) => Sort::Int,
        Type::Real => Sort::Real,
        Type::Abstract(name) => Sort::Uninterpreted(name.clone()),
        Type::Enum(enumeration) => Sort::Enum(enumeration.name.clone()),
        Type::Machine(machine) => Sort::BitVec(*machine),
        Type::Array(element, _) => Sort::Array(Box::new(sort_of(element)?)),
        Type::Record(record) => Sort::Record(record.name.clone()),
        Type::Tuple(_) | Type::Error => return None,
    })
}

/// A sequence of positions of a system, in one of the two modes.
pub(crate) struct Unrolling<'a> {
    system: &'a System<'a>,
    mode: Mode,
    /// Fresh constants that stand for `pre` at position 0, to be declared
    /// with the next position.
    pending: Vec<(String, Sort)>,
    declared: HashSet<String>,
    /// The index variables of the indexed definition being encoded, with the
    /// terms that stand for them: numbers, or the variables of a `forall`.
    bound: Vec<(String, Term)>,
    /// A counter for the names of the variables of `forall`.
    fresh: usize,
}

impl<'a> Unrolling<'a> {
    pub(crate) fn new(system: &'a System<'a>, mode: Mode) -> Self {
        Self {
            system,
            mode,
            pending: Vec::new(),
            declared: HashSet::new(),
            bound: Vec::new(),
            fresh: 0,
        }
    }

    /// Gives the index variables of an indexed definition these terms, for
    /// the terms that follow; an empty list unbinds them.
    pub(crate) fn bind(&mut self, bound: Vec<(String, Term)>) {
        self.bound = bound;
    }

    /// The declarations and constraints of position `k`. Positions must be
    /// asked for in order, starting at 0.
    pub(crate) fn position(&mut self, k: usize) -> Result<Position, String> {
        let system = self.system;
        let mut position = Position::default();

        for (index, instance) in system.instances.iter().enumerate() {
            let node = instance.node;
            for decl in node.inputs.iter().chain(&node.outputs).chain(&node.locals) {
                let name = &decl.name.name;
                let sort = system
                    .variable_type(instance, name)
                    .and_then(sort_of)
                    .ok_or_else(|| format!("`{name}` has a type that the prover cannot handle"))?;
                position
                    .declarations
                    .push((format!("{}.{name}@{k}", instance.path), sort));
            }

            for item in &node.body {
                match item {
                    ast::Item::Equation(equation) if !equation.indices.is_empty() => {
                        position
                            .constraints
                            .extend(self.indexed(index, equation, k)?);
                    }
                    ast::Item::Equation(equation) => {
                        let values = self.term(index, &equation.rhs, k)?;
                        if values.len() != equation.lhs.len() {
                            return Err(
                                "an equation has a different number of values on its two sides"
                                    .to_owned(),
                            );
                        }
                        for (target, value) in equation.lhs.iter().zip(values) {
                            let variable =
                                Term::var(format!("{}.{}@{k}", instance.path, target.name));
                            position.constraints.push(variable.eq(value));
                        }
                    }
                    // An assertion is an assumption about the environment.
                    ast::Item::Assert(assert) => {
                        position
                            .constraints
                            .extend(self.term(index, &assert.expr, k)?);
                    }
                    ast::Item::Property(_) => {}
                }
            }

            // The inputs of every called node are its arguments here.
            for (_, args, child) in &instance.calls {
                let child = &system.instances[*child];
                for (input, arg) in child.node.inputs.iter().zip(*args) {
                    let value = self.term(index, arg, k)?.into_iter().next();
                    let variable = Term::var(format!("{}.{}@{k}", child.path, input.name.name));
                    position
                        .constraints
                        .push(variable.eq(value.ok_or("an argument has no value")?));
                }
            }
        }

        // The inputs of the root stay in their subranges: an assumption, as
        // in Kind 2.
        let root = &system.instances[0];
        for input in &root.node.inputs {
            let name = &input.name.name;
            if let Some(ty) = system.variable_type(root, name)
                && let Some(in_range) =
                    self.in_range(0, ty, Term::var(format!("{}.{name}@{k}", root.path)), k)?
            {
                position.constraints.push(in_range);
            }
        }

        // An input declared `const` keeps its value.
        if k > 0 {
            for input in root.node.inputs.iter().filter(|input| input.constant) {
                let at = |k: usize| Term::var(format!("{}.{}@{k}", root.path, input.name.name));
                position.constraints.push(at(k).eq(at(k - 1)));
            }
        }

        position.declarations.append(&mut self.pending);
        Ok(position)
    }

    /// `A[i][j] = e` at position `k`: one constraint per element if the sizes
    /// are known and small, one `forall` otherwise. Elements outside the
    /// sizes stay free, as in Kind 2.
    fn indexed(
        &mut self,
        index: usize,
        equation: &'a ast::Equation,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        const MOST: i64 = 256;
        let system = self.system;
        let instance = &system.instances[index];
        let target = &equation.lhs[0];
        let array = Term::var(format!("{}.{}@{k}", instance.path, target.name));
        let mut ty: &'a Type = system
            .variable_type(instance, &target.name)
            .ok_or_else(|| format!("`{}` has no type", target.name))?;
        let mut sizes = Vec::new();
        for _ in &equation.indices {
            let Type::Array(element, size) = ty else {
                return Err(format!(
                    "`{}` has fewer dimensions than indices",
                    target.name
                ));
            };
            sizes.push(self.size_term(index, size, k)?);
            ty = element;
        }
        let known: Option<Vec<i64>> = sizes
            .iter()
            .map(|size| match size {
                Term::Int(size) => i64::try_from(size).ok(),
                _ => None,
            })
            .collect();
        let element = |indices: &[Term]| {
            indices.iter().fold(array.clone(), |array, index| {
                Term::App("select", vec![array, index.clone()])
            })
        };

        let small = known.as_ref().filter(|known| {
            known
                .iter()
                .try_fold(1i64, |all, size| all.checked_mul((*size).max(0)))
                .is_some_and(|count| count <= MOST)
        });
        let mut constraints = Vec::new();
        if let Some(known) = small {
            let sizes: Vec<usize> = known.iter().map(|size| (*size).max(0) as usize).collect();
            for path in index_paths(&sizes) {
                let indices: Vec<Term> =
                    path.iter().map(|at| Term::Int(BigInt::from(*at))).collect();
                self.bound = equation
                    .indices
                    .iter()
                    .zip(&indices)
                    .map(|(name, term)| (name.name.clone(), term.clone()))
                    .collect();
                let value = self.term(index, &equation.rhs, k);
                self.bound.clear();
                let value = value?.into_iter().next().ok_or("an element has no value")?;
                constraints.push(element(&indices).eq(value));
            }
            return Ok(constraints);
        }

        let names: Vec<String> = equation
            .indices
            .iter()
            .map(|_| {
                self.fresh += 1;
                format!("index!{}", self.fresh)
            })
            .collect();
        let indices: Vec<Term> = names.iter().map(|name| Term::var(name.clone())).collect();
        self.bound = equation
            .indices
            .iter()
            .zip(&indices)
            .map(|(name, term)| (name.name.clone(), term.clone()))
            .collect();
        let value = self.term(index, &equation.rhs, k);
        self.bound.clear();
        let value = value?.into_iter().next().ok_or("an element has no value")?;
        let in_range = indices
            .iter()
            .zip(&sizes)
            .flat_map(|(index, size)| {
                [
                    Term::App("<=", vec![Term::Int(BigInt::from(0)), index.clone()]),
                    Term::App("<", vec![index.clone(), size.clone()]),
                ]
            })
            .collect();
        let body = Term::App("=>", vec![Term::and(in_range), element(&indices).eq(value)]);
        let bound = names.into_iter().map(|name| (name, Sort::Int)).collect();
        constraints.push(Term::Forall(bound, Box::new(body)));
        Ok(constraints)
    }

    /// The number of elements of an array type, as a term.
    fn size_term(&mut self, index: usize, size: &'a Size, k: usize) -> Result<Term, String> {
        match size {
            Size::Known(size) => Ok(Term::Int(BigInt::from(*size))),
            Size::Symbolic(_, expr) => self
                .term(index, expr, k)?
                .into_iter()
                .next()
                .ok_or_else(|| "an array size has no value".to_owned()),
        }
    }

    /// `a = b` for values of type `ty`: arrays element by element within
    /// their size, everything else as the solver compares it.
    fn equal(
        &mut self,
        index: usize,
        ty: &'a Type,
        a: Term,
        b: Term,
        k: usize,
    ) -> Result<Term, String> {
        const MOST: i64 = 64;
        if let Type::Record(record) = ty {
            let mut equal = Vec::new();
            for (field, field_type) in &record.fields {
                let accessor = field_symbol(&record.name, field);
                let (x, y) = (
                    Term::Call(accessor.clone(), vec![a.clone()]),
                    Term::Call(accessor, vec![b.clone()]),
                );
                equal.push(self.equal(index, field_type, x, y, k)?);
            }
            return Ok(Term::and(equal));
        }
        let Type::Array(element, size) = ty else {
            return Ok(a.eq(b));
        };
        let size = self.size_term(index, size, k)?;
        let select = |array: &Term, at: Term| Term::App("select", vec![array.clone(), at]);
        if let Term::Int(known) = &size
            && let Ok(known) = i64::try_from(known)
            && known <= MOST
        {
            let mut equal = Vec::new();
            for at in 0..known.max(0) {
                let at = Term::Int(BigInt::from(at));
                equal.push(self.equal(
                    index,
                    element,
                    select(&a, at.clone()),
                    select(&b, at),
                    k,
                )?);
            }
            return Ok(Term::and(equal));
        }
        self.fresh += 1;
        let name = format!("index!{}", self.fresh);
        let at = Term::var(name.clone());
        let in_range = Term::and(vec![
            Term::App("<=", vec![Term::Int(BigInt::from(0)), at.clone()]),
            Term::App("<", vec![at.clone(), size]),
        ]);
        let same = self.equal(index, element, select(&a, at.clone()), select(&b, at), k)?;
        Ok(Term::Forall(
            vec![(name, Sort::Int)],
            Box::new(Term::App("=>", vec![in_range, same])),
        ))
    }

    /// Property `index` of the system at position `k`.
    pub(crate) fn property(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let property = &self.system.properties[index];
        let instance = property.instance;
        match property.check {
            Check::Expr(expr) => {
                let term = self.term(instance, expr, k)?.into_iter().next();
                term.ok_or_else(|| "a property has no value".to_owned())
            }
            Check::Range { variable, ty } => {
                let path = &self.system.instances[instance].path;
                let value = Term::var(format!("{path}.{variable}@{k}"));
                Ok(self
                    .in_range(instance, ty, value, k)?
                    .unwrap_or(Term::Bool(true)))
            }
        }
    }

    /// That `value`, of type `ty`, lies in the subranges in `ty`: every
    /// element of an array within its size, every field of a record. `None`
    /// if `ty` has no subrange.
    fn in_range(
        &mut self,
        index: usize,
        ty: &'a Type,
        value: Term,
        k: usize,
    ) -> Result<Option<Term>, String> {
        const MOST: i64 = 64;
        if !ty.has_range() {
            return Ok(None);
        }
        match ty {
            Type::Subrange(range) => {
                let mut sides = Vec::new();
                if let Some(low) = &range.low {
                    sides.push(Term::App(
                        "<=",
                        vec![self.size_term(index, low, k)?, value.clone()],
                    ));
                }
                if let Some(high) = &range.high {
                    sides.push(Term::App(
                        "<=",
                        vec![value, self.size_term(index, high, k)?],
                    ));
                }
                Ok(Some(Term::and(sides)))
            }
            Type::Record(record) => {
                let mut fields = Vec::new();
                for (field, field_type) in &record.fields {
                    let read = Term::Call(field_symbol(&record.name, field), vec![value.clone()]);
                    fields.extend(self.in_range(index, field_type, read, k)?);
                }
                Ok(Some(Term::and(fields)))
            }
            Type::Array(element, size) => {
                let size = self.size_term(index, size, k)?;
                let select = |at: Term| Term::App("select", vec![value.clone(), at]);
                if let Term::Int(known) = &size
                    && let Ok(known) = i64::try_from(known)
                    && known <= MOST
                {
                    let mut elements = Vec::new();
                    for at in 0..known.max(0) {
                        let at = Term::Int(BigInt::from(at));
                        elements.extend(self.in_range(index, element, select(at), k)?);
                    }
                    return Ok(Some(Term::and(elements)));
                }
                self.fresh += 1;
                let name = format!("index!{}", self.fresh);
                let at = Term::var(name.clone());
                let within = Term::and(vec![
                    Term::App("<=", vec![Term::Int(BigInt::from(0)), at.clone()]),
                    Term::App("<", vec![at.clone(), size]),
                ]);
                let inside = self
                    .in_range(index, element, select(at), k)?
                    .unwrap_or(Term::Bool(true));
                Ok(Some(Term::Forall(
                    vec![(name, Sort::Int)],
                    Box::new(Term::App("=>", vec![within, inside])),
                )))
            }
            _ => Ok(None),
        }
    }

    /// Fresh constants that `property` introduced and that are not declared
    /// yet.
    pub(crate) fn take_pending(&mut self) -> Vec<(String, Sort)> {
        std::mem::take(&mut self.pending)
    }

    /// One fresh constant per component of `operand`, for a `pre` or `fby` at
    /// position 0.
    fn before_first(
        &mut self,
        instance: usize,
        place: Span,
        operand: &ast::Expr,
    ) -> Result<Vec<Term>, String> {
        let path = &self.system.instances[instance].path;
        let sorts = self.sorts(instance, operand)?;
        // Inside an indexed definition, `pre a[i - 1]` has a value of its own
        // for every index: an array of them, one dimension per index.
        let mut used: Vec<Term> = Vec::new();
        operand.walk(&mut |part| {
            if let ExprKind::Name(name) = &part.kind
                && let Some((_, term)) = self.bound.iter().find(|(bound, _)| bound == name)
                && !used.contains(term)
            {
                used.push(term.clone());
            }
        });
        let used: Vec<Term> = self
            .bound
            .iter()
            .filter(|(_, term)| used.contains(term))
            .map(|(_, term)| term.clone())
            .collect();
        let mut terms = Vec::new();
        for (component, sort) in sorts.into_iter().enumerate() {
            let name = format!("{path}.pre@{}#{component}", place.start);
            let sort = used
                .iter()
                .fold(sort, |sort, _| Sort::Array(Box::new(sort)));
            if self.declared.insert(name.clone()) {
                self.pending.push((name.clone(), sort));
            }
            let term = used.iter().fold(Term::Var(name), |array, index| {
                Term::App("select", vec![array, index.clone()])
            });
            terms.push(term);
        }
        Ok(terms)
    }

    /// The value of `expr` in instance `index` at position `k`: one term per
    /// component.
    pub(crate) fn term(
        &mut self,
        index: usize,
        expr: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        let system = self.system;
        let instance = &system.instances[index];
        let one = |term: Term| Ok(vec![term]);
        match &expr.kind {
            ExprKind::Bool(value) => one(Term::Bool(*value)),
            ExprKind::Int(text) => one(Term::Int(text.parse().map_err(|_| "not an integer")?)),
            ExprKind::Real(text) => one(Term::Real(parse_real(text).ok_or("not a real number")?)),
            ExprKind::Error => Err("the program has errors".to_owned()),
            ExprKind::Name(name) if self.bound.iter().any(|(bound, _)| bound == name) => {
                let (_, term) = self
                    .bound
                    .iter()
                    .find(|(bound, _)| bound == name)
                    .expect("found above");
                one(term.clone())
            }
            ExprKind::Index { array, index: at } => {
                let array = self.term(index, array, k)?.remove(0);
                let at = self.term(index, at, k)?.remove(0);
                one(Term::App("select", vec![array, at]))
            }
            ExprKind::Array(elements) => {
                // Out of range, a literal array holds anything, as in Kind 2.
                let sort = self.sorts(index, expr)?.remove(0);
                let name = format!("{}.array@{}@{k}", instance.path, expr.span.start);
                if self.declared.insert(name.clone()) {
                    self.pending.push((name.clone(), sort));
                }
                let mut array = Term::var(name);
                for (at, element) in elements.iter().enumerate() {
                    let value = self.term(index, element, k)?.remove(0);
                    array = Term::App("store", vec![array, Term::Int(BigInt::from(at)), value]);
                }
                one(array)
            }
            ExprKind::Field { record, field } => {
                let Some(Type::Record(declared)) =
                    system.analysis.symbols.expressions.get(&record.span)
                else {
                    return Err("a field of something not a record".to_owned());
                };
                let value = self.term(index, record, k)?.remove(0);
                one(Term::Call(
                    field_symbol(&declared.name, &field.name),
                    vec![value],
                ))
            }
            ExprKind::Record { fields, .. } => {
                let Some(Type::Record(declared)) =
                    system.analysis.symbols.expressions.get(&expr.span)
                else {
                    return Err("a record of no known type".to_owned());
                };
                let mut values = Vec::new();
                for (field, _) in &declared.fields {
                    let (_, given) = fields
                        .iter()
                        .find(|(name, _)| name.name == *field)
                        .ok_or_else(|| format!("no value for field `{field}`"))?;
                    values.push(self.term(index, given, k)?.remove(0));
                }
                one(Term::Call(record_symbol(&declared.name), values))
            }
            ExprKind::Repeat { value, .. } => {
                let sort = self.sorts(index, expr)?.remove(0);
                let value = self.term(index, value, k)?.remove(0);
                one(Term::ConstArray(sort, Box::new(value)))
            }
            ExprKind::Name(name) => {
                let node = instance.node;
                let is_variable = node
                    .inputs
                    .iter()
                    .chain(&node.outputs)
                    .chain(&node.locals)
                    .any(|decl| &decl.name.name == name);
                if is_variable {
                    return one(Term::var(format!("{}.{name}@{k}", instance.path)));
                }
                let local = node
                    .constants
                    .iter()
                    .find(|constant| &constant.name.name == name);
                let global = || {
                    system
                        .analysis
                        .program
                        .constants()
                        .find(|constant| &constant.name.name == name)
                };
                match local.or_else(global) {
                    Some(ast::ConstDecl {
                        value: Some(value), ..
                    }) => self.term(index, value, k),
                    Some(_) => one(Term::var(format!("const.{name}"))),
                    None if system.analysis.symbols.variants.contains_key(name) => {
                        one(Term::var(variant_symbol(name)))
                    }
                    None => Err(format!("`{name}` is not declared")),
                }
            }
            ExprKind::Tuple(elements) => {
                let mut terms = Vec::new();
                for element in elements {
                    terms.extend(self.term(index, element, k)?);
                }
                Ok(terms)
            }
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => match k {
                0 => self.before_first(index, expr.span, operand),
                _ => self.term(index, operand, k - 1),
            },
            ExprKind::Unary { op, operand, .. } => {
                let sort = self.sorts(index, operand)?.into_iter().next();
                let value = self.term(index, operand, k)?.remove(0);
                one(match (op, sort) {
                    (UnaryOp::Not, _) => value.negated(),
                    (UnaryOp::Neg, Some(Sort::BitVec(_))) => Term::App("bvneg", vec![value]),
                    (UnaryOp::Neg, _) => Term::App("-", vec![value]),
                    (UnaryOp::BitNot, _) => Term::App("bvnot", vec![value]),
                    (UnaryOp::ToInt, Some(Sort::Real)) => Term::App("to_int", vec![value]),
                    (UnaryOp::ToInt, Some(Sort::BitVec(machine))) => to_integer(machine, value),
                    (UnaryOp::ToReal, Some(Sort::Int)) => Term::App("to_real", vec![value]),
                    (UnaryOp::ToMachine(target), sort) => to_machine(*target, sort, value),
                    _ => value,
                })
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => {
                if self.mode == Mode::Initial && k == 0 {
                    self.term(index, lhs, k)
                } else {
                    self.term(index, rhs, k)
                }
            }
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => match (self.mode, k) {
                (Mode::Initial, 0) => self.term(index, lhs, k),
                (Mode::Arbitrary, 0) => self.before_first(index, expr.span, rhs),
                _ => self.term(index, rhs, k - 1),
            },
            ExprKind::Binary { op, lhs, rhs, .. } => {
                let sort = self.sorts(index, lhs)?.into_iter().next();
                let integers = sort == Some(Sort::Int);
                let left = self.term(index, lhs, k)?;
                let right = self.term(index, rhs, k)?;
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                    // The types of the components, for arrays.
                    let types: Vec<&'a Type> =
                        match system.analysis.symbols.expressions.get(&lhs.span) {
                            Some(Type::Tuple(types)) => types.iter().collect(),
                            Some(ty) => vec![ty],
                            None => Vec::new(),
                        };
                    let mut parts = Vec::new();
                    for (component, (a, b)) in left.into_iter().zip(right).enumerate() {
                        parts.push(match types.get(component) {
                            Some(ty) => self.equal(index, ty, a, b, k)?,
                            None => a.eq(b),
                        });
                    }
                    let equal = Term::and(parts);
                    return one(if *op == BinaryOp::Eq {
                        equal
                    } else {
                        equal.negated()
                    });
                }
                let symbol = match (op, &sort) {
                    (_, Some(Sort::BitVec(machine))) => bit_vector_symbol(*op, machine.signed),
                    _ => None,
                };
                let symbol = match symbol {
                    Some(symbol) => symbol,
                    None => match op {
                        BinaryOp::Mul => "*",
                        // On integers `/` is `div`, as in Kind 2.
                        BinaryOp::Div if integers => "div",
                        BinaryOp::Div => "/",
                        BinaryOp::IntDiv => "div",
                        BinaryOp::Mod => "mod",
                        BinaryOp::Add => "+",
                        BinaryOp::Sub => "-",
                        BinaryOp::Lt => "<",
                        BinaryOp::Le => "<=",
                        BinaryOp::Gt => ">",
                        BinaryOp::Ge => ">=",
                        BinaryOp::And => "and",
                        BinaryOp::Or => "or",
                        BinaryOp::Xor => "xor",
                        BinaryOp::Implies => "=>",
                        BinaryOp::Lsh | BinaryOp::Rsh => {
                            return Err("a shift of something not a machine integer".to_owned());
                        }
                        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Arrow | BinaryOp::Fby => {
                            unreachable!("handled above")
                        }
                    },
                };
                let (left, right) = (left.into_iter().next(), right.into_iter().next());
                match (left, right) {
                    (Some(left), Some(right)) => one(Term::App(symbol, vec![left, right])),
                    _ => Err("an operand has no value".to_owned()),
                }
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition = self.term(index, condition, k)?.remove(0);
                let then_values = self.term(index, then_branch, k)?;
                let else_values = self.term(index, else_branch, k)?;
                Ok(then_values
                    .into_iter()
                    .zip(else_values)
                    .map(|(a, b)| Term::App("ite", vec![condition.clone(), a, b]))
                    .collect())
            }
            ExprKind::Call { callee, .. } => {
                let child = instance
                    .calls
                    .iter()
                    .find(|(place, _, _)| *place == expr.span)
                    .map(|(_, _, child)| &system.instances[*child])
                    .ok_or_else(|| format!("the call of `{}` cannot be resolved", callee.name))?;
                Ok(child
                    .node
                    .outputs
                    .iter()
                    .map(|output| Term::var(format!("{}.{}@{k}", child.path, output.name.name)))
                    .collect())
            }
        }
    }

    /// The sort of each component of `expr`.
    pub(crate) fn sorts(&self, index: usize, expr: &ast::Expr) -> Result<Vec<Sort>, String> {
        let system = self.system;
        let instance = &system.instances[index];
        Ok(match &expr.kind {
            ExprKind::Bool(_) => vec![Sort::Bool],
            ExprKind::Int(_) => vec![Sort::Int],
            ExprKind::Real(_) => vec![Sort::Real],
            ExprKind::Error => return Err("the program has errors".to_owned()),
            ExprKind::Name(name) if self.bound.iter().any(|(bound, _)| bound == name) => {
                vec![Sort::Int]
            }
            ExprKind::Name(name) => {
                let variant = system.analysis.symbols.variants.get(name);
                let sort = system
                    .variable_type(instance, name)
                    .and_then(sort_of)
                    .or_else(|| variant.map(|enumeration| Sort::Enum(enumeration.name.clone())));
                vec![
                    sort.ok_or_else(|| {
                        format!("`{name}` has a type that the prover cannot handle")
                    })?,
                ]
            }
            ExprKind::Tuple(elements) => {
                let mut sorts = Vec::new();
                for element in elements {
                    sorts.extend(self.sorts(index, element)?);
                }
                sorts
            }
            ExprKind::Index { array, .. } => match self.sorts(index, array)?.remove(0) {
                Sort::Array(element) => vec![*element],
                _ => return Err("an index into something not an array".to_owned()),
            },
            ExprKind::Array(elements) => {
                let element = elements.first().ok_or("an empty array")?;
                vec![Sort::Array(Box::new(self.sorts(index, element)?.remove(0)))]
            }
            ExprKind::Repeat { value, .. } => {
                vec![Sort::Array(Box::new(self.sorts(index, value)?.remove(0)))]
            }
            ExprKind::Field { .. } | ExprKind::Record { .. } => {
                let ty = system
                    .analysis
                    .symbols
                    .expressions
                    .get(&expr.span)
                    .ok_or("an expression of no known type")?;
                vec![sort_of(ty).ok_or("a type the prover cannot handle")?]
            }
            ExprKind::Unary { op, operand, .. } => match op {
                UnaryOp::Not => vec![Sort::Bool],
                UnaryOp::ToInt => vec![Sort::Int],
                UnaryOp::ToReal => vec![Sort::Real],
                UnaryOp::ToMachine(machine) => vec![Sort::BitVec(*machine)],
                UnaryOp::Neg | UnaryOp::BitNot | UnaryOp::Pre => self.sorts(index, operand)?,
            },
            ExprKind::Binary { op, lhs, .. } => match op {
                BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::IntDiv
                | BinaryOp::Mod
                | BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Lsh
                | BinaryOp::Rsh
                | BinaryOp::Arrow
                | BinaryOp::Fby => self.sorts(index, lhs)?,
                _ => vec![Sort::Bool],
            },
            ExprKind::If { then_branch, .. } => self.sorts(index, then_branch)?,
            ExprKind::Call { callee, .. } => {
                let signature = system
                    .analysis
                    .symbols
                    .nodes
                    .get(&callee.name)
                    .ok_or_else(|| format!("unknown node `{}`", callee.name))?;
                signature
                    .outputs
                    .iter()
                    .map(|(name, ty)| {
                        sort_of(ty).ok_or_else(|| {
                            format!("`{name}` has a type that the prover cannot handle")
                        })
                    })
                    .collect::<Result<_, _>>()?
            }
        })
    }
}

/// Every index of an array of the given sizes, outermost first, the last
/// index running fastest.
pub(crate) fn index_paths(sizes: &[usize]) -> Vec<Vec<usize>> {
    let mut paths = vec![Vec::new()];
    for size in sizes {
        paths = paths
            .into_iter()
            .flat_map(|path| {
                (0..*size).map(move |at| {
                    let mut longer = path.clone();
                    longer.push(at);
                    longer
                })
            })
            .collect();
    }
    paths
}

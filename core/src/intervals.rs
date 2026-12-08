//! Kind 2's interval analysis of a node, which decides which subranges of
//! its outputs Kind 2 checks (feature `subrange-candidates`).
//!
//! Kind 2 3.0.0 narrows the type of each variable by the ranges that its
//! equation can give it (`lustreAbstractInterpretation.ml`). Where an output
//! of the node analysed narrows, Kind 2 makes its subrange check a mere
//! candidate for invariant generation, and the check of the declared range
//! that it also makes is lost under the candidate's name: a violation is not
//! reported. This module repeats the analysis as Kind 2 does it, quirks
//! included:
//!
//! - one pass over the equations, in reverse source order, each seeing the
//!   ranges found so far;
//! - `+`, `-` and `*` apply to the lower bounds and to the upper bounds
//!   separately (`3 - x` with `x` in `[0, 2]` gives `[3, 1]`);
//! - a variable gives its narrowed range if it has one, its declared range
//!   otherwise; a constant gives its value; a call the declared range of the
//!   output.

use std::collections::HashMap;

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};

use crate::Analysis;
use crate::types::{Size, Type};

/// A type as the analysis sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    /// An integer, with the bounds known so far; `None` for a side without.
    Int(Option<BigInt>, Option<BigInt>),
    Array(Box<Shape>),
    Record(Vec<(String, Shape)>),
    Tuple(Vec<Shape>),
    /// Anything else, also a subrange whose bound is not a constant: never
    /// narrowed.
    Other,
}

type Bounds = (Option<BigInt>, Option<BigInt>);

fn shape_of(ty: &Type) -> Shape {
    match ty {
        Type::Int => Shape::Int(None, None),
        Type::Subrange(range) => {
            let constant = |bound: &Option<Size>| match bound {
                None => Some(None),
                Some(Size::Known(bound)) => Some(Some(BigInt::from(*bound))),
                Some(Size::Symbolic(..)) => None,
            };
            match (constant(&range.low), constant(&range.high)) {
                (Some(low), Some(high)) => Shape::Int(low, high),
                _ => Shape::Other,
            }
        }
        Type::Array(element, _) => Shape::Array(Box::new(shape_of(element))),
        Type::Record(record) => Shape::Record(
            record
                .fields
                .iter()
                .map(|(name, field)| (name.clone(), shape_of(field)))
                .collect(),
        ),
        Type::Tuple(elements) => Shape::Tuple(elements.iter().map(shape_of).collect()),
        _ => Shape::Other,
    }
}

fn bounds_of(shape: &Shape) -> Bounds {
    match shape {
        Shape::Int(low, high) => (low.clone(), high.clone()),
        _ => (None, None),
    }
}

/// The type of `ty` with the subranges that the analysis narrows in output
/// `name` of `node` taken out, as Kind 2 checks it; `None` if nothing of it is
/// checked. Only the outputs of the node analysed are concerned.
pub(crate) fn checked_output(
    analysis: &Analysis,
    node: &ast::Node,
    name: &str,
    ty: &Type,
) -> Option<Type> {
    let narrowed = narrow(analysis, node);
    let checked = match narrowed.get(name) {
        Some(narrowed) => unnarrowed(ty, narrowed),
        None => ty.clone(),
    };
    checked.has_range().then_some(checked)
}

/// `ty` with each subrange whose bounds `narrowed` changes made a plain `int`.
fn unnarrowed(ty: &Type, narrowed: &Shape) -> Type {
    match (ty, narrowed) {
        (Type::Subrange(_), Shape::Int(..)) => {
            if shape_of(ty) == *narrowed {
                ty.clone()
            } else {
                Type::Int
            }
        }
        (Type::Array(element, size), Shape::Array(inner)) => {
            Type::Array(Box::new(unnarrowed(element, inner)), size.clone())
        }
        (Type::Record(record), Shape::Record(fields)) => {
            let mut record = record.clone();
            for ((_, field), (_, inner)) in record.fields.iter_mut().zip(fields) {
                *field = unnarrowed(field, inner);
            }
            Type::Record(record)
        }
        _ => ty.clone(),
    }
}

/// The narrowed types of the variables of `node`, as Kind 2 finds them.
fn narrow(analysis: &Analysis, node: &ast::Node) -> HashMap<String, Shape> {
    let mut pass = Pass {
        analysis,
        node,
        narrowed: HashMap::new(),
    };
    let equations: Vec<&ast::Equation> = node
        .body
        .iter()
        .filter_map(|item| match item {
            ast::Item::Equation(equation) => Some(equation),
            _ => None,
        })
        .collect();
    for equation in equations.into_iter().rev() {
        for (proj, target) in equation.lhs.iter().enumerate() {
            let Some(declared) = pass.declared(&target.name) else {
                continue;
            };
            // `A[i] = e`: the element, for each index.
            let mut element = declared.clone();
            for _ in &equation.indices {
                element = match element {
                    Shape::Array(inner) => *inner,
                    _ => Shape::Other,
                };
            }
            let restriction = pass.by_type(&element, proj, &equation.rhs);
            let (mut ty, restricted) = restrict(&element, &restriction);
            for _ in &equation.indices {
                ty = Shape::Array(Box::new(ty));
            }
            if restricted {
                pass.narrowed.insert(target.name.clone(), ty);
            }
        }
    }
    pass.narrowed
}

struct Pass<'a> {
    analysis: &'a Analysis,
    node: &'a ast::Node,
    narrowed: HashMap<String, Shape>,
}

impl Pass<'_> {
    fn declared(&self, name: &str) -> Option<Shape> {
        let types = self.analysis.symbols.variables.get(&self.node.name.name)?;
        types.get(name).map(shape_of)
    }

    /// The value of a constant, as Kind 2 inlines it.
    fn constant(&self, name: &str) -> Option<&ast::Expr> {
        self.node
            .constants
            .iter()
            .chain(self.analysis.program.constants())
            .find(|constant| constant.name.name == name)
            .and_then(|constant| constant.value.as_ref())
    }

    /// What a name gives: its narrowed type, its declared type, or the value
    /// of a constant.
    fn name(&self, name: &str, ty: &Shape, proj: usize) -> Shape {
        if let Some(narrowed) = self.narrowed.get(name) {
            return narrowed.clone();
        }
        if let Some(declared) = self.declared(name) {
            return declared;
        }
        if let Some(value) = self.constant(name) {
            return self.by_type(ty, proj, value);
        }
        match self.analysis.symbols.constants.get(name) {
            Some(constant) => shape_of(constant),
            None => Shape::Other,
        }
    }

    /// `interpret_expr_by_type`: what `expr` gives a variable of shape `ty`.
    fn by_type(&self, ty: &Shape, proj: usize, expr: &ast::Expr) -> Shape {
        match ty {
            Shape::Int(low, high) => {
                let (found_low, found_high) = self.int_expr(proj, expr);
                let side = |declared: &Option<BigInt>,
                            found: Option<BigInt>,
                            pick: fn(BigInt, BigInt) -> BigInt| {
                    match (declared, found) {
                        (Some(declared), Some(found)) => Some(pick(declared.clone(), found)),
                        (Some(declared), None) => Some(declared.clone()),
                        (None, found) => found,
                    }
                };
                Shape::Int(
                    side(low, found_low, std::cmp::max),
                    side(high, found_high, std::cmp::min),
                )
            }
            Shape::Record(fields) => match &expr.kind {
                ExprKind::Record { fields: values, .. } => Shape::Record(
                    fields
                        .iter()
                        .map(|(name, field)| {
                            let value = values.iter().find(|(given, _)| given.name == *name);
                            let shape = value.map_or(field.clone(), |(_, value)| {
                                self.by_type(field, proj, value)
                            });
                            (name.clone(), shape)
                        })
                        .collect(),
                ),
                _ => self.structured(ty, proj, expr),
            },
            Shape::Array(element) => match &expr.kind {
                ExprKind::Array(elements) if !elements.is_empty() => {
                    let first = self.by_type(element, 0, &elements[0]);
                    let merged = elements.iter().fold(first, |acc, each| {
                        merge(&acc, &self.by_type(element, proj, each))
                    });
                    Shape::Array(Box::new(merged))
                }
                ExprKind::Repeat { value, .. } => {
                    Shape::Array(Box::new(self.by_type(element, proj, value)))
                }
                _ => self.structured(ty, proj, expr),
            },
            Shape::Tuple(elements) => match &expr.kind {
                ExprKind::Tuple(values) => Shape::Tuple(
                    elements
                        .iter()
                        .zip(values)
                        .map(|(element, value)| self.by_type(element, proj, value))
                        .collect(),
                ),
                _ => self.structured(ty, proj, expr),
            },
            Shape::Other => Shape::Other,
        }
    }

    /// `interpret_structured_expr`, for a value that is not written out.
    fn structured(&self, ty: &Shape, proj: usize, expr: &ast::Expr) -> Shape {
        match &expr.kind {
            ExprKind::Name(name) => self.name(name, ty, proj),
            ExprKind::Call { .. } => ty.clone(),
            ExprKind::If {
                then_branch,
                else_branch,
                ..
            } => merge(
                &self.by_type(ty, proj, then_branch),
                &self.by_type(ty, proj, else_branch),
            ),
            ExprKind::Binary {
                op: BinaryOp::Arrow | BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => merge(&self.by_type(ty, proj, lhs), &self.by_type(ty, proj, rhs)),
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => self.by_type(ty, proj, operand),
            ExprKind::Field { record, field } => match self.parent(record, proj) {
                Shape::Record(fields) => fields
                    .into_iter()
                    .find(|(name, _)| *name == field.name)
                    .map_or(Shape::Other, |(_, shape)| shape),
                _ => Shape::Other,
            },
            ExprKind::Index { array, .. } => match self.parent(array, proj) {
                Shape::Array(element) => *element,
                _ => Shape::Other,
            },
            ExprKind::Tuple(values) => values
                .get(proj)
                .map_or(Shape::Other, |value| self.by_type(ty, 0, value)),
            _ => ty.clone(),
        }
    }

    /// The shape of an expression whose field or element is read: its type,
    /// narrowed by what it is.
    fn parent(&self, expr: &ast::Expr, proj: usize) -> Shape {
        let ty = self
            .analysis
            .symbols
            .expressions
            .get(&expr.span)
            .map_or(Shape::Other, shape_of);
        self.by_type(&ty, proj, expr)
    }

    /// `interpret_int_expr`: the range of an integer expression.
    fn int_expr(&self, proj: usize, expr: &ast::Expr) -> Bounds {
        match &expr.kind {
            ExprKind::Int(text) => {
                let value: Option<BigInt> = text.parse().ok();
                (value.clone(), value)
            }
            ExprKind::Name(name) => {
                if let Some(narrowed) = self.narrowed.get(name) {
                    return bounds_of(narrowed);
                }
                if let Some(declared) = self.declared(name) {
                    return bounds_of(&declared);
                }
                if let Some(value) = self.constant(name) {
                    return self.int_expr(proj, value);
                }
                self.analysis
                    .symbols
                    .constants
                    .get(name)
                    .map_or((None, None), |ty| bounds_of(&shape_of(ty)))
            }
            ExprKind::Field { record, field } => match self.parent(record, proj) {
                Shape::Record(fields) => fields
                    .iter()
                    .find(|(name, _)| *name == field.name)
                    .map_or((None, None), |(_, shape)| bounds_of(shape)),
                _ => (None, None),
            },
            ExprKind::Index { array, .. } => match self.parent(array, proj) {
                Shape::Array(element) => bounds_of(&element),
                _ => (None, None),
            },
            ExprKind::Unary { op, operand, .. } => {
                let (low, high) = self.int_expr(proj, operand);
                match op {
                    UnaryOp::Neg => (high.map(|high| -high), low.map(|low| -low)),
                    UnaryOp::Pre | UnaryOp::ToInt | UnaryOp::ToReal | UnaryOp::ToMachine(_) => {
                        (low, high)
                    }
                    UnaryOp::Not | UnaryOp::BitNot => (None, None),
                }
            }
            ExprKind::Binary { op, lhs, rhs, .. } => {
                let (l1, r1) = self.int_expr(proj, lhs);
                let (l2, r2) = self.int_expr(proj, rhs);
                // Kind 2 applies `+`, `-` and `*` to the lower bounds and to
                // the upper bounds separately.
                let template = |f: fn(&BigInt, &BigInt) -> BigInt| {
                    let low = l1.as_ref().zip(l2.as_ref()).map(|(a, b)| f(a, b));
                    let high = r1.as_ref().zip(r2.as_ref()).map(|(a, b)| f(a, b));
                    (low, high)
                };
                match op {
                    BinaryOp::Add => template(|a, b| a + b),
                    BinaryOp::Sub => template(|a, b| a - b),
                    BinaryOp::Mul => template(|a, b| a * b),
                    BinaryOp::Mod => {
                        let high = r1
                            .as_ref()
                            .zip(r2.as_ref())
                            .map(|(a, b)| std::cmp::max(a.abs(), b.abs()) - 1);
                        (Some(BigInt::zero()), high)
                    }
                    BinaryOp::IntDiv | BinaryOp::Div => match (l1, l2, r1, r2) {
                        (Some(l1), Some(l2), Some(r1), Some(r2)) => {
                            let (lmin, lmax) = (
                                std::cmp::min(&l1, &l2).clone(),
                                std::cmp::max(&l1, &l2).clone(),
                            );
                            let (rmin, rmax) = (
                                std::cmp::min(&r1, &r2).clone(),
                                std::cmp::max(&r1, &r2).clone(),
                            );
                            let low = (!rmax.is_zero()).then(|| div_floor(&lmin, &rmax));
                            let high = (!rmin.is_zero()).then(|| div_floor(&lmax, &rmin));
                            (low, high)
                        }
                        _ => (None, None),
                    },
                    BinaryOp::Arrow | BinaryOp::Fby => join((l1, r1), (l2, r2)),
                    _ => (None, None),
                }
            }
            ExprKind::If {
                then_branch,
                else_branch,
                ..
            } => join(
                self.int_expr(proj, then_branch),
                self.int_expr(proj, else_branch),
            ),
            // As in Kind 2, also for an activated node, whose defaults may lie
            // outside the range (`kind2-caveats.md`).
            ExprKind::Call { callee, .. } => {
                let output = self
                    .analysis
                    .symbols
                    .nodes
                    .get(&callee.name)
                    .and_then(|signature| signature.outputs.get(proj));
                output.map_or((None, None), |(_, ty)| bounds_of(&shape_of(ty)))
            }
            ExprKind::Tuple(values) => values
                .get(proj)
                .map_or((None, None), |value| self.int_expr(0, value)),
            _ => (None, None),
        }
    }
}

/// `a / b`, rounded down.
fn div_floor(a: &BigInt, b: &BigInt) -> BigInt {
    let quotient = a / b;
    if (a % b).is_zero() || (a.is_negative() == b.is_negative()) {
        quotient
    } else {
        quotient - 1
    }
}

/// The range of either of two branches.
fn join((l1, r1): Bounds, (l2, r2): Bounds) -> Bounds {
    let low = l1.zip(l2).map(|(a, b)| std::cmp::min(a, b));
    let high = r1.zip(r2).map(|(a, b)| std::cmp::max(a, b));
    (low, high)
}

/// `merge_types`: the widest of two shapes.
fn merge(a: &Shape, b: &Shape) -> Shape {
    match (a, b) {
        (Shape::Int(l1, u1), Shape::Int(l2, u2)) => {
            let (low, high) = join((l1.clone(), u1.clone()), (l2.clone(), u2.clone()));
            Shape::Int(low, high)
        }
        (Shape::Array(a), Shape::Array(b)) => Shape::Array(Box::new(merge(a, b))),
        (Shape::Record(a), Shape::Record(b)) => Shape::Record(
            a.iter()
                .zip(b)
                .map(|((name, a), (_, b))| (name.clone(), merge(a, b)))
                .collect(),
        ),
        (Shape::Tuple(a), Shape::Tuple(b)) => {
            Shape::Tuple(a.iter().zip(b).map(|(a, b)| merge(a, b)).collect())
        }
        (a, _) => a.clone(),
    }
}

/// `restrict_type_by`: the declared shape narrowed by a restriction, and
/// whether it narrows.
fn restrict(declared: &Shape, restriction: &Shape) -> (Shape, bool) {
    match (declared, restriction) {
        (Shape::Int(l1, u1), Shape::Int(l2, u2)) => {
            let side = |declared: &Option<BigInt>,
                        found: &Option<BigInt>,
                        pick: fn(BigInt, BigInt) -> BigInt| {
                match (declared, found) {
                    (Some(declared), Some(found)) => {
                        let picked = pick(declared.clone(), found.clone());
                        let restricted = picked != *declared;
                        (Some(picked), restricted)
                    }
                    (Some(declared), None) => (Some(declared.clone()), false),
                    (None, Some(found)) => (Some(found.clone()), true),
                    (None, None) => (None, false),
                }
            };
            let (low, r1) = side(l1, l2, std::cmp::max);
            let (high, r2) = side(u1, u2, std::cmp::min);
            (Shape::Int(low, high), r1 || r2)
        }
        (Shape::Array(a), Shape::Array(b)) => {
            let (element, restricted) = restrict(a, b);
            (Shape::Array(Box::new(element)), restricted)
        }
        (Shape::Record(a), Shape::Record(b)) => {
            let mut restricted = false;
            let fields = a
                .iter()
                .zip(b)
                .map(|((name, a), (_, b))| {
                    let (field, narrowed) = restrict(a, b);
                    restricted |= narrowed;
                    (name.clone(), field)
                })
                .collect();
            (Shape::Record(fields), restricted)
        }
        (Shape::Tuple(a), Shape::Tuple(b)) => {
            let mut restricted = false;
            let elements = a
                .iter()
                .zip(b)
                .map(|(a, b)| {
                    let (element, narrowed) = restrict(a, b);
                    restricted |= narrowed;
                    element
                })
                .collect();
            (Shape::Tuple(elements), restricted)
        }
        (declared, _) => (declared.clone(), false),
    }
}

#[cfg(test)]
mod tests {
    use crate::{Options, Type, analyze};

    /// Whether the subrange of output `y` of node `n` is checked, as Kind 2
    /// 3.0.0 decides it. Each case was run in Kind 2 first.
    fn checked(source: &str) -> bool {
        let analysis = analyze(source, &Options::default());
        assert!(!analysis.has_errors(), "{:?}", analysis.diagnostics);
        let node = analysis
            .program
            .nodes()
            .find(|node| node.name.name == "n")
            .unwrap();
        let ty: &Type = &analysis.symbols.variables["n"]["y"];
        super::checked_output(&analysis, node, "y", ty).is_some()
    }

    fn node(inputs: &str, body: &str) -> String {
        format!("node n({inputs}) returns (y: subrange [0, 3] of int); {body} tel")
    }

    #[test]
    fn narrowed_outputs_are_not_checked() {
        for body in [
            "let y = 2;",
            "let y = 5;",
            "let y = 1 + 4;",
            "let y = if x > 0 then 1 else 5;",
            // Kind 2 subtracts bound from bound: [3, 1].
            "let y = 3 - z;",
            "let y = z mod 3;",
        ] {
            let source = node("x: int; z: subrange [0, 2] of int", body);
            assert!(!checked(&source), "{body}");
        }
    }

    #[test]
    fn outputs_that_keep_their_range_are_checked() {
        for body in [
            "let y = x;",
            "let y = w;",
            "let y = w + w;",
            "let y = 0 -> 7;",
            "let y = 0 -> pre y + 1;",
            "let y = x mod 4;",
        ] {
            let source = node("x: int; w: subrange [0, 3] of int", body);
            assert!(checked(&source), "{body}");
        }
    }

    /// One pass in reverse source order: `z = 2` narrows `z` only if it is
    /// seen first, that is, written after `y = z`.
    #[test]
    fn equations_are_seen_in_reverse_source_order() {
        assert!(!checked(&node("x: int", "var z: int; let y = z; z = 2;")));
        assert!(checked(&node("x: int", "var z: int; let z = 2; y = z;")));
    }

    #[test]
    fn constants_and_calls_give_their_ranges() {
        assert!(!checked(&format!(
            "const k: int = 2; {}",
            node("x: int", "let y = k;")
        )));
        let callee = "node f(a: int) returns (b: subrange [1, 2] of int); let b = 1; tel ";
        assert!(!checked(&format!(
            "{callee}{}",
            node("x: int", "let y = f(x);")
        )));
    }
}

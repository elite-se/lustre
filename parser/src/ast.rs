//! The abstract syntax tree shared by all dialects.

use crate::span::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub declarations: Vec<Declaration>,
}

impl Program {
    /// The nodes and functions, in source order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Declaration::Node(node) => Some(node),
                _ => None,
            })
    }

    /// The global constants, in source order.
    pub fn constants(&self) -> impl Iterator<Item = &ConstDecl> {
        self.declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Declaration::Const(constant) => Some(constant),
                _ => None,
            })
    }

    /// Calls `visit` on every expression of the program, parents before
    /// children.
    pub fn for_each_expr<'a>(&'a self, visit: &mut impl FnMut(&'a Expr)) {
        for constant in self.constants() {
            constant.value.iter().for_each(|value| value.walk(visit));
        }
        for node in self.nodes() {
            for constant in &node.constants {
                constant.value.iter().for_each(|value| value.walk(visit));
            }
            for item in &node.body {
                match item {
                    Item::Equation(equation) => equation.rhs.walk(visit),
                    Item::Assert(assert) => assert.expr.walk(visit),
                    Item::Property(property) => property.expr.walk(visit),
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declaration {
    Include(Include),
    Const(ConstDecl),
    Type(TypeDecl),
    Node(Node),
}

/// `include "file.lus"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Include {
    /// The path as written, without the quotes.
    pub path: String,
    pub span: Span,
}

/// One constant. `const a, b: int;` yields two of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstDecl {
    pub name: Ident,
    pub ty: Option<Type>,
    /// `None` for a constant whose value comes from outside the program.
    pub value: Option<Expr>,
    pub span: Span,
}

/// One type name. `type a, b;` yields two of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDecl {
    pub name: Ident,
    /// `None` for an abstract type.
    pub definition: Option<Type>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// May keep state between steps.
    Node,
    /// Stateless: the outputs depend only on the current inputs.
    Function,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub name: Ident,
    pub inputs: Vec<VarDecl>,
    pub outputs: Vec<VarDecl>,
    pub locals: Vec<VarDecl>,
    pub constants: Vec<ConstDecl>,
    pub body: Vec<Item>,
    /// Whether the node carries the annotation that makes it the one to
    /// analyse (`--%MAIN;` in the `kind2` dialect).
    pub is_main: bool,
    pub span: Span,
}

impl Node {
    /// The bounds of the subranges in the types of the node's variables:
    /// `k` in `x: subrange [0, k] of int`. They are expressions of the node,
    /// read in every step like its equations.
    pub fn bounds(&self) -> Vec<&Expr> {
        fn visit<'a>(ty: &'a Type, out: &mut Vec<&'a Expr>) {
            match &ty.kind {
                TypeKind::Array(element, _) => visit(element, out),
                TypeKind::Subrange(low, high) => {
                    out.extend([low, high].into_iter().flatten().map(|bound| &**bound));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for decl in self.inputs.iter().chain(&self.outputs).chain(&self.locals) {
            visit(&decl.ty, &mut out);
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VarDecl {
    pub name: Ident,
    pub ty: Type,
    /// An input declared `const`: its value is fixed for the whole run.
    pub constant: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Type {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeKind {
    Bool,
    Int,
    Real,
    /// `int8` to `int64`, `uint8` to `uint64`.
    Machine(MachineType),
    /// `T^n`: `n` elements of type `T`. The size is a constant expression.
    Array(Box<Type>, Box<Expr>),
    /// A type declared with `type`.
    Named(String),
    /// `enum { red, green }`: only the definition of a named type.
    Enum(Vec<Ident>),
    /// `struct { x: int; y: bool }`: only the definition of a named type.
    Record(Vec<(Ident, Type)>),
    /// `subrange [low, high] of int`: an `int` between two constant
    /// expressions; `None` for a side left open with `*`.
    Subrange(Option<Box<Expr>>, Option<Box<Expr>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Equation(Equation),
    Assert(Assert),
    Property(Property),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equation {
    pub lhs: Vec<Ident>,
    /// `A[i][j] = e`: the index variables, which `e` may read. Only with a
    /// single variable on the left.
    pub indices: Vec<Ident>,
    pub rhs: Expr,
    pub span: Span,
}

/// `assert e;`: an assumption about the node's environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assert {
    pub expr: Expr,
    pub span: Span,
}

/// A property to prove: `check e;` or `--%PROPERTY e;` in the `kind2` dialect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    /// The name given to the property, without the quotes.
    pub name: Option<String>,
    pub expr: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// Calls `visit` on this expression and then on everything inside it.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Expr)) {
        visit(self);
        match &self.kind {
            ExprKind::Unary { operand, .. } => operand.walk(visit),
            ExprKind::Binary { lhs, rhs, .. } => {
                lhs.walk(visit);
                rhs.walk(visit);
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                condition.walk(visit);
                then_branch.walk(visit);
                else_branch.walk(visit);
            }
            ExprKind::Call { args: elements, .. }
            | ExprKind::Tuple(elements)
            | ExprKind::Array(elements) => {
                elements.iter().for_each(|element| element.walk(visit));
            }
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                a.walk(visit);
                b.walk(visit);
            }
            ExprKind::Field { record, .. } => record.walk(visit),
            ExprKind::Record { fields, .. } => {
                fields.iter().for_each(|(_, value)| value.walk(visit));
            }
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::Name(_)
            | ExprKind::Error => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Bool(bool),
    /// The literal as written; `int` is unbounded, so it is not parsed here.
    Int(String),
    /// The literal as written; `real` is an exact rational.
    Real(String),
    Name(String),
    Unary {
        op: UnaryOp,
        /// Where the operator itself is written.
        op_span: Span,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        /// Where the operator itself is written.
        op_span: Span,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    If {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Call {
        callee: Ident,
        args: Vec<Expr>,
    },
    /// `(a, b)`: at least two elements.
    Tuple(Vec<Expr>),
    /// `a[i]`.
    Index {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    /// `[a, b, c]`.
    Array(Vec<Expr>),
    /// `x^n`: an array of `n` copies of `x`.
    Repeat {
        value: Box<Expr>,
        count: Box<Expr>,
    },
    /// `r.x`.
    Field {
        record: Box<Expr>,
        field: Ident,
    },
    /// `point { x = 1; y = 2 }`, with the fields in the order written.
    Record {
        name: Ident,
        fields: Vec<(Ident, Expr)>,
    },
    /// Stands in for an expression that could not be parsed. A diagnostic has
    /// already been reported for it.
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    /// `!e`: every bit of a machine integer flipped.
    BitNot,
    Pre,
    /// `int e`: conversion from `real` or a machine integer.
    ToInt,
    /// `real e`: conversion from `int`.
    ToReal,
    /// `int8 e` and the like: conversion to a machine integer, which wraps
    /// around.
    ToMachine(MachineType),
}

/// A machine integer type: a number of bits, two's complement if signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MachineType {
    pub signed: bool,
    pub bits: u32,
}

impl MachineType {
    /// `int8`, `uint64`, and the like.
    pub fn from_name(name: &str) -> Option<MachineType> {
        let (signed, bits) = match name.strip_prefix('u') {
            Some(rest) => (false, rest.strip_prefix("int")?),
            None => (true, name.strip_prefix("int")?),
        };
        let bits = bits
            .parse()
            .ok()
            .filter(|bits| [8, 16, 32, 64].contains(bits))?;
        Some(MachineType { signed, bits })
    }
}

impl std::fmt::Display for MachineType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.signed { "" } else { "u" };
        write!(f, "{sign}int{}", self.bits)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Mul,
    Div,
    IntDiv,
    Mod,
    Add,
    Sub,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Xor,
    Implies,
    /// `a -> b`: `a` in the first step, `b` afterwards.
    Arrow,
    /// `a fby b`: `a` in the first step, the previous value of `b` afterwards.
    Fby,
    /// `a lsh b`: the bits of a machine integer shifted left.
    Lsh,
    /// `a rsh b`: shifted right, keeping the sign if the type is signed.
    Rsh,
}

//! The abstract syntax tree shared by all dialects.

use crate::span::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub declarations: Vec<Declaration>,
    /// What the refinement types of the global constants require. Not
    /// written: `core` generates them from the types.
    pub constraints: Vec<Constraint>,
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

    /// The contracts declared on their own, in source order.
    pub fn contracts(&self) -> impl Iterator<Item = &ContractDecl> {
        self.declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Declaration::Contract(contract) => Some(contract),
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
        for contract in self.contracts() {
            contract.contract.for_each_expr(visit);
        }
        for node in self.nodes() {
            for constant in &node.constants {
                constant.value.iter().for_each(|value| value.walk(visit));
            }
            if let Some(contract) = &node.contract {
                contract.for_each_expr(visit);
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

    /// Calls `visit` on every outermost expression of the program: the values
    /// of constants, the expressions of contracts and bodies, and what
    /// refinement types require. Not the expressions in types.
    pub fn for_each_root_mut(&mut self, visit: &mut impl FnMut(&mut Expr)) {
        fn contract(contract: &mut Contract, visit: &mut impl FnMut(&mut Expr)) {
            for item in &mut contract.items {
                match item {
                    ContractItem::Ghost(ghost) => visit(&mut ghost.value),
                    ContractItem::Assume(condition) | ContractItem::Guarantee(condition) => {
                        visit(&mut condition.expr);
                    }
                    ContractItem::Mode(mode) => {
                        for condition in mode.requires.iter_mut().chain(&mut mode.ensures) {
                            visit(&mut condition.expr);
                        }
                    }
                    ContractItem::Import(import) => {
                        import.arguments.iter_mut().for_each(&mut *visit)
                    }
                    ContractItem::AssumptionVars(_) => {}
                }
            }
        }
        for constraint in &mut self.constraints {
            visit(&mut constraint.expr);
        }
        for declaration in &mut self.declarations {
            match declaration {
                Declaration::Const(constant) => constant.value.iter_mut().for_each(&mut *visit),
                Declaration::Contract(declared) => contract(&mut declared.contract, visit),
                Declaration::Node(node) => {
                    for constant in &mut node.constants {
                        constant.value.iter_mut().for_each(&mut *visit);
                    }
                    if let Some(declared) = &mut node.contract {
                        contract(declared, visit);
                    }
                    for constraint in &mut node.constraints {
                        visit(&mut constraint.expr);
                    }
                    for item in &mut node.body {
                        match item {
                            Item::Equation(equation) => visit(&mut equation.rhs),
                            Item::Assert(assert) => visit(&mut assert.expr),
                            Item::Property(property) => visit(&mut property.expr),
                        }
                    }
                }
                Declaration::Include(_) | Declaration::Type(_) => {}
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
    Contract(ContractDecl),
}

/// `include "file.lus"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Include {
    /// The path as written, without the quotes.
    pub path: String,
    /// Where the path is written, with its quotes.
    pub path_span: Span,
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
    /// `node imported`: a node without a body, known only by its contract.
    pub imported: bool,
    /// `opaque node`: called, a node known only by its contract, as if it
    /// were imported; analysed itself, by its body.
    pub opaque: bool,
    pub contract: Option<Contract>,
    /// What the refinement types of its variables require. Not written:
    /// `core` generates them from the types.
    pub constraints: Vec<Constraint>,
    pub span: Span,
}

/// What a refinement type requires of one variable or constant: the
/// predicate, with the variable in place of the type's own, `v` in
/// `subtype { v: int | v > 0 }`. For a record or an array, one per field or
/// element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraint {
    /// The variable whose type requires it.
    pub variable: Ident,
    pub role: Role,
    pub expr: Expr,
}

/// What a variable is to its node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Input,
    Output,
    Local,
    /// A ghost variable of the node's contract.
    Ghost,
    /// A global constant.
    Constant,
}

impl Node {
    /// The expressions of the node's types that are read in every step: the
    /// bounds of its subranges and what its refinement types require.
    pub fn type_exprs(&self) -> Vec<&Expr> {
        let mut exprs = self.bounds();
        exprs.extend(self.constraints.iter().map(|constraint| &constraint.expr));
        exprs
    }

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

/// What a node assumes of its inputs and guarantees of its outputs:
/// `(*@contract ... *)` after its signature, in the `kind2` dialect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub items: Vec<ContractItem>,
    pub span: Span,
}

impl Contract {
    /// Calls `visit` on every expression of the contract, parents before
    /// children.
    pub fn for_each_expr<'a>(&'a self, visit: &mut impl FnMut(&'a Expr)) {
        for item in &self.items {
            match item {
                ContractItem::Ghost(ghost) => ghost.value.walk(visit),
                ContractItem::Assume(condition) | ContractItem::Guarantee(condition) => {
                    condition.expr.walk(visit);
                }
                ContractItem::Mode(mode) => {
                    for condition in mode.requires.iter().chain(&mode.ensures) {
                        condition.expr.walk(visit);
                    }
                }
                ContractItem::Import(import) => {
                    import.arguments.iter().for_each(|arg| arg.walk(visit));
                }
                ContractItem::AssumptionVars(_) => {}
            }
        }
    }

    /// The modes, in source order.
    pub fn modes(&self) -> impl Iterator<Item = &Mode> {
        self.items.iter().filter_map(|item| match item {
            ContractItem::Mode(mode) => Some(mode),
            _ => None,
        })
    }

    /// The imported contracts, in source order.
    pub fn imports(&self) -> impl Iterator<Item = &Import> {
        self.items.iter().filter_map(|item| match item {
            ContractItem::Import(import) => Some(import),
            _ => None,
        })
    }

    /// The ghost variables and constants, in source order.
    pub fn ghosts(&self) -> impl Iterator<Item = &Ghost> {
        self.items.iter().filter_map(|item| match item {
            ContractItem::Ghost(ghost) => Some(ghost),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractItem {
    Ghost(Ghost),
    /// `assume e;`: what the node expects of its inputs.
    Assume(Condition),
    /// `guarantee e;`: what the node promises, while the assumptions hold.
    Guarantee(Condition),
    Mode(Mode),
    Import(Import),
    /// `assumption_vars x, y;`: the inputs and outputs that Kind 2's
    /// assumption generation may read. It changes no verdict.
    AssumptionVars(AssumptionVars),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssumptionVars {
    pub names: Vec<Ident>,
    pub span: Span,
}

/// `var x: int = e;` or `const c = e;`: a stream that only the contract sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ghost {
    pub name: Ident,
    /// Always there for a `var`; a `const` may leave it out.
    pub ty: Option<Type>,
    pub value: Expr,
    pub constant: bool,
    pub span: Span,
}

/// An assumption, a guarantee, or a `require` or `ensure` of a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    /// The name given to it, without the quotes.
    pub name: Option<String>,
    /// `weakly assume` and `weakly guarantee`. Kind 2 treats them like the
    /// others when it proves.
    pub weakly: bool,
    pub expr: Expr,
    pub span: Span,
}

/// `mode m (require r; ensure e;);`: while every `require` holds, every
/// `ensure` must.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: Ident,
    pub requires: Vec<Condition>,
    pub ensures: Vec<Condition>,
    pub span: Span,
}

/// `import c(x, y) returns (z);`: the items of contract `c`, with its inputs
/// and outputs standing for these expressions and names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub contract: Ident,
    /// The inputs, then the returned names as expressions: what the
    /// contract's parameters stand for, in the order of its parameters.
    pub arguments: Vec<Expr>,
    /// How many of the arguments are inputs.
    pub inputs: usize,
    pub span: Span,
}

/// `contract c(x: int) returns (y: int); let ... tel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractDecl {
    pub name: Ident,
    pub inputs: Vec<VarDecl>,
    pub outputs: Vec<VarDecl>,
    pub contract: Contract,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

/// The clock of `e when c`: where variable `name` has the value `value`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    pub name: Ident,
    pub value: ClockValue,
    pub span: Span,
}

/// A value that a clock ticks at, and the label of a case of `merge`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClockValue {
    /// `c`, or `true` as a label.
    True,
    /// `not c`, or `false` as a label.
    False,
    /// `A(c)`, or `A` as a label: a value of an enumeration.
    Variant(Ident),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeCase {
    pub label: ClockValue,
    /// Where the label is written; for `merge(c; a; b)`, the case itself.
    pub label_span: Span,
    pub expr: Expr,
}

/// How a call is clocked: `(activate f every c initial default d)(args)`,
/// `(restart f every r)(args)` or `condact(c, f(args), d)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallClock {
    pub form: CallForm,
    /// Where the node takes a step: `every c` of `activate`, the first
    /// argument of `condact`. Without it, in every step of the caller.
    pub every: Option<Expr>,
    /// Where the node starts again as in its first step: `every r` of
    /// `restart`.
    pub restart: Option<Expr>,
    /// The outputs before the first step: `initial default` or the defaults
    /// of `condact`. Kind 2 leaves them out only inside `merge`.
    pub defaults: Option<Vec<Expr>>,
    /// The words around the callee, for diagnostics: from `(` to `)` of the
    /// clocking part, or `condact`.
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallForm {
    Activate,
    Restart,
    Condact,
}

impl CallClock {
    /// The expressions of the clocking, in source order.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.every
            .iter()
            .chain(&self.restart)
            .chain(self.defaults.iter().flatten())
    }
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
    /// `[int, bool]`: a tuple, whose elements are read as `t[0]`, `t[1]`.
    Tuple(Vec<Type>),
    /// `subrange [low, high] of int`: an `int` between two constant
    /// expressions; `None` for a side left open with `*`.
    Subrange(Option<Box<Expr>>, Option<Box<Expr>>),
    /// `subtype { v: T | p }`, or `x: T | p` for one variable `x`: the
    /// values of `T` that make `p` true, `v` standing for the value.
    Refinement {
        variable: Ident,
        base: Box<Type>,
        predicate: Box<Expr>,
    },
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
    pub kind: PropertyKind,
    pub expr: Expr,
    pub span: Span,
}

/// What a property claims of its expression. As in Kind 2, `check p provided
/// q;` is two properties: `q => p`, an invariant, and the guard `q`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    /// `check p;`: true in every step of every run.
    Invariant,
    /// `check reachable p;`: true in some step of some run, in the steps of
    /// the bound if it has one.
    Reachable(Option<Bound>),
    /// The guard `q` of `check p provided q;`: true in some step of some run.
    Guard,
}

/// `from 2 within 8`, `within 8`, `at 3`: the steps of a run, counted from 0,
/// in which `check reachable` looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    pub first: usize,
    /// The last step, if any.
    pub last: Option<usize>,
    pub span: Span,
}

/// `i := x` in `a[i := x]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub target: Target,
    pub value: Expr,
}

/// What an assignment of an update changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An element of an array or a tuple, or, as parsed, any of them.
    Index(Expr),
    /// A field of a record. The parser cannot tell `r[f := x]` from
    /// `a[i := x]`; the typechecker, which knows the type of `r`, can.
    Field(Ident),
}

impl Assignment {
    /// The expressions in it, in source order: not the name of a field.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        let index = match &self.target {
            Target::Index(index) => Some(index),
            Target::Field(_) => None,
        };
        index.into_iter().chain(std::iter::once(&self.value))
    }

    pub fn exprs_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        let index = match &mut self.target {
            Target::Index(index) => Some(index),
            Target::Field(_) => None,
        };
        index.into_iter().chain(std::iter::once(&mut self.value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// The expressions directly inside this one, in source order.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Unary { operand, .. } => vec![operand],
            ExprKind::Binary { lhs, rhs, .. } => vec![lhs, rhs],
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => vec![condition, then_branch, else_branch],
            ExprKind::Call { args, clock, .. } => clock
                .iter()
                .flat_map(|clock| clock.exprs())
                .chain(args)
                .collect(),
            ExprKind::When { expr, .. } => vec![expr],
            ExprKind::Merge { cases, .. } => cases.iter().map(|case| &case.expr).collect(),
            ExprKind::Tuple(elements)
            | ExprKind::TupleValue(elements)
            | ExprKind::Array(elements) => elements.iter().collect(),
            ExprKind::Update { value, assignments } => std::iter::once(&**value)
                .chain(assignments.iter().flat_map(Assignment::exprs))
                .collect(),
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                vec![a, b]
            }
            ExprKind::Field { record, .. } => vec![record],
            ExprKind::Record { fields, .. } => fields.iter().map(|(_, value)| value).collect(),
            ExprKind::Any { predicate, .. } => predicate.iter().map(|p| &**p).collect(),
            ExprKind::Ascription { expr, .. } => vec![expr],
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::Name(_)
            | ExprKind::ModeRef(_)
            | ExprKind::Error => Vec::new(),
        }
    }

    /// [`Expr::children`], to change.
    pub fn children_mut(&mut self) -> Vec<&mut Expr> {
        match &mut self.kind {
            ExprKind::Unary { operand, .. } => vec![operand],
            ExprKind::Binary { lhs, rhs, .. } => vec![lhs, rhs],
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => vec![condition, then_branch, else_branch],
            ExprKind::Call { args, clock, .. } => {
                let mut children: Vec<&mut Expr> = Vec::new();
                if let Some(clock) = clock {
                    let CallClock {
                        every,
                        restart,
                        defaults,
                        ..
                    } = &mut **clock;
                    children.extend(every.iter_mut());
                    children.extend(restart.iter_mut());
                    children.extend(defaults.iter_mut().flatten());
                }
                children.extend(args.iter_mut());
                children
            }
            ExprKind::When { expr, .. } => vec![expr],
            ExprKind::Merge { cases, .. } => cases.iter_mut().map(|case| &mut case.expr).collect(),
            ExprKind::Tuple(elements)
            | ExprKind::TupleValue(elements)
            | ExprKind::Array(elements) => elements.iter_mut().collect(),
            ExprKind::Update { value, assignments } => std::iter::once(&mut **value)
                .chain(assignments.iter_mut().flat_map(Assignment::exprs_mut))
                .collect(),
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                vec![a, b]
            }
            ExprKind::Field { record, .. } => vec![record],
            ExprKind::Record { fields, .. } => fields.iter_mut().map(|(_, value)| value).collect(),
            ExprKind::Any { predicate, .. } => predicate.iter_mut().map(|p| &mut **p).collect(),
            ExprKind::Ascription { expr, .. } => vec![expr],
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::Name(_)
            | ExprKind::ModeRef(_)
            | ExprKind::Error => Vec::new(),
        }
    }

    /// Writes `to` for every `Name(from)` in the expression.
    pub fn rename(&mut self, from: &str, to: &str) {
        if let ExprKind::Name(name) = &mut self.kind
            && name == from
        {
            *name = to.to_owned();
        }
        for child in self.children_mut() {
            child.rename(from, to);
        }
    }

    /// The `pre`s in this expression that may be read in the first step,
    /// where they have no value: those that no `->` guards, as Kind 2 3.0.0
    /// finds them.
    ///
    /// The right operand of `a -> b` is guarded, and so is everything in it,
    /// with two exceptions. The operand of a `pre` is not: in `0 -> pre pre x`
    /// the inner `pre` reads before the first step. Nor are the arguments of a
    /// call: a called node keeps state from its first step on. Kind 2 treats
    /// the arguments of a function the same, though a function keeps none. The
    /// clock and the defaults of an activated call keep the guard. The
    /// operands of `and then`, `or else` and `==>`, and the branches of
    /// `when c then a else b`, have no state at all, or an error says so;
    /// they are left out.
    pub fn unguarded_pres(&self) -> Vec<&Expr> {
        let mut found = Vec::new();
        self.find_unguarded_pres(false, &mut found);
        found
    }

    fn find_unguarded_pres<'a>(&'a self, guarded: bool, found: &mut Vec<&'a Expr>) {
        match &self.kind {
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => {
                if !guarded {
                    found.push(self);
                }
                operand.find_unguarded_pres(false, found);
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => {
                lhs.find_unguarded_pres(guarded, found);
                rhs.find_unguarded_pres(true, found);
            }
            // `a fby b` is `a -> pre b`: `b` is the operand of a `pre`.
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => {
                lhs.find_unguarded_pres(guarded, found);
                rhs.find_unguarded_pres(false, found);
            }
            ExprKind::Binary {
                op: BinaryOp::AndThen | BinaryOp::OrElse | BinaryOp::LazyImplies,
                ..
            } => {}
            ExprKind::If {
                condition,
                lazy: true,
                ..
            } => condition.find_unguarded_pres(guarded, found),
            ExprKind::Call { args, clock, .. } => {
                for part in clock.iter().flat_map(|clock| clock.exprs()) {
                    part.find_unguarded_pres(guarded, found);
                }
                for arg in args {
                    arg.find_unguarded_pres(false, found);
                }
            }
            _ => {
                for child in self.children() {
                    child.find_unguarded_pres(guarded, found);
                }
            }
        }
    }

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
                ..
            } => {
                condition.walk(visit);
                then_branch.walk(visit);
                else_branch.walk(visit);
            }
            ExprKind::Call { args, clock, .. } => {
                for part in clock.iter().flat_map(|clock| clock.exprs()).chain(args) {
                    part.walk(visit);
                }
            }
            ExprKind::When { expr, .. } => expr.walk(visit),
            ExprKind::Merge { cases, .. } => cases.iter().for_each(|case| case.expr.walk(visit)),
            ExprKind::Tuple(elements)
            | ExprKind::TupleValue(elements)
            | ExprKind::Array(elements) => {
                elements.iter().for_each(|element| element.walk(visit));
            }
            ExprKind::Update { value, assignments } => {
                value.walk(visit);
                for part in assignments.iter().flat_map(Assignment::exprs) {
                    part.walk(visit);
                }
            }
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                a.walk(visit);
                b.walk(visit);
            }
            ExprKind::Field { record, .. } => record.walk(visit),
            ExprKind::Record { fields, .. } => {
                fields.iter().for_each(|(_, value)| value.walk(visit));
            }
            ExprKind::Any { predicate, .. } => {
                predicate.iter().for_each(|predicate| predicate.walk(visit));
            }
            ExprKind::Ascription { expr, .. } => expr.walk(visit),
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::Name(_)
            | ExprKind::ModeRef(_)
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
        /// `when c then a else b`: Kind 2's lazy `if`, whose branches have no
        /// state. It means what `if` means.
        lazy: bool,
    },
    /// A call, perhaps clocked: `(activate f every c)(x)`.
    Call {
        callee: Ident,
        args: Vec<Expr>,
        clock: Option<Box<CallClock>>,
    },
    /// `e when c`: `e` where clock `c` ticks.
    When {
        expr: Box<Expr>,
        clock: Clock,
    },
    /// `merge(c; a; b)` or `merge c (true -> a) (false -> b)`: the value of
    /// the case whose label is the value of `on`.
    Merge {
        on: Ident,
        cases: Vec<MergeCase>,
    },
    /// `(a, b)`: at least two elements.
    Tuple(Vec<Expr>),
    /// `'(a, b)`: a value of a tuple type, `[int, bool]`; unlike `(a, b)`,
    /// one value.
    TupleValue(Vec<Expr>),
    /// `a[i := x; j := y]`, `r[f := x]`, `t[0 := x]`: a copy of `value` with
    /// these elements, fields or tuple elements changed, in order.
    Update {
        value: Box<Expr>,
        assignments: Vec<Assignment>,
    },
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
    /// `(e : T)`: `e`, of which `T` requires what it requires of a variable.
    /// Only until `core` replaces it with a call of a generated function, as
    /// Kind 2 does.
    Ascription {
        expr: Box<Expr>,
        ty: Box<Type>,
    },
    /// `any { v: T | p }`, or `choose { ... }`: a value of `T` that makes `p`
    /// true, which may change in every step (`any`) or is a function of what
    /// `p` reads (`choose`). `any@<T>` has no predicate. Only until `core`
    /// replaces it with a call of a generated imported node or function, as
    /// Kind 2 does.
    Any {
        choose: bool,
        variable: Ident,
        ty: Box<Type>,
        predicate: Option<Box<Expr>>,
    },
    /// `::m` or `::c::m`: whether mode `m` is active, that is, all its
    /// `require`s hold. Before the mode, the imports that lead to it.
    ModeRef(Vec<Ident>),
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
    /// `a and then b`: `and`, with operands that have no state, as in Kind 2.
    AndThen,
    /// `a or else b`: `or`, with operands that have no state.
    OrElse,
    Xor,
    Implies,
    /// `a ==> b`: `=>`, with operands that have no state, as in Kind 2.
    LazyImplies,
    /// `a -> b`: `a` in the first step, `b` afterwards.
    Arrow,
    /// `a fby b`: `a` in the first step, the previous value of `b` afterwards.
    Fby,
    /// `a lsh b`: the bits of a machine integer shifted left.
    Lsh,
    /// `a rsh b`: shifted right, keeping the sign if the type is signed.
    Rsh,
    /// `a && b`: the bitwise and of two machine integers, as in Kind 2.
    BitAnd,
    /// `a || b`: the bitwise or of two machine integers.
    BitOr,
}

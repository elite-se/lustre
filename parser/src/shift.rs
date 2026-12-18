//! Moves every span of a parsed file by the offset of the file in
//! [`Sources`](crate::Sources).
//!
//! Each type is taken apart field by field, without `..`, so that a span
//! added to the AST later cannot be missed here without a compile error.

use crate::ast::*;
use crate::diagnostic::{Diagnostic, Edit, Label, Suggestion};
use crate::span::Span;

pub(crate) trait Shift {
    fn shift(&mut self, by: usize);
}

impl Shift for Span {
    fn shift(&mut self, by: usize) {
        self.start += by;
        self.end += by;
    }
}

impl<T: Shift> Shift for Option<T> {
    fn shift(&mut self, by: usize) {
        if let Some(inner) = self {
            inner.shift(by);
        }
    }
}

impl<T: Shift> Shift for Vec<T> {
    fn shift(&mut self, by: usize) {
        self.iter_mut().for_each(|item| item.shift(by));
    }
}

impl<T: Shift> Shift for Box<T> {
    fn shift(&mut self, by: usize) {
        (**self).shift(by);
    }
}

impl<A: Shift, B: Shift> Shift for (A, B) {
    fn shift(&mut self, by: usize) {
        self.0.shift(by);
        self.1.shift(by);
    }
}

impl Shift for Program {
    fn shift(&mut self, by: usize) {
        let Program {
            declarations,
            constraints,
        } = self;
        declarations.shift(by);
        constraints.shift(by);
    }
}

impl Shift for Declaration {
    fn shift(&mut self, by: usize) {
        match self {
            Declaration::Include(include) => include.shift(by),
            Declaration::Const(constant) => constant.shift(by),
            Declaration::Type(ty) => ty.shift(by),
            Declaration::Node(node) => node.shift(by),
            Declaration::Contract(contract) => contract.shift(by),
        }
    }
}

impl Shift for Include {
    fn shift(&mut self, by: usize) {
        let Include {
            path: _,
            path_span,
            span,
        } = self;
        path_span.shift(by);
        span.shift(by);
    }
}

impl Shift for ConstDecl {
    fn shift(&mut self, by: usize) {
        let ConstDecl {
            name,
            ty,
            value,
            span,
        } = self;
        name.shift(by);
        ty.shift(by);
        value.shift(by);
        span.shift(by);
    }
}

impl Shift for TypeDecl {
    fn shift(&mut self, by: usize) {
        let TypeDecl {
            name,
            definition,
            span,
        } = self;
        name.shift(by);
        definition.shift(by);
        span.shift(by);
    }
}

impl Shift for Node {
    fn shift(&mut self, by: usize) {
        let Node {
            kind: _,
            name,
            inputs,
            outputs,
            locals,
            constants,
            body,
            is_main: _,
            imported: _,
            opaque: _,
            contract,
            constraints,
            span,
        } = self;
        constraints.shift(by);
        name.shift(by);
        inputs.shift(by);
        outputs.shift(by);
        locals.shift(by);
        constants.shift(by);
        body.shift(by);
        contract.shift(by);
        span.shift(by);
    }
}

impl Shift for Constraint {
    fn shift(&mut self, by: usize) {
        let Constraint {
            variable,
            role: _,
            expr,
        } = self;
        variable.shift(by);
        expr.shift(by);
    }
}

impl Shift for Contract {
    fn shift(&mut self, by: usize) {
        let Contract { items, span } = self;
        items.shift(by);
        span.shift(by);
    }
}

impl Shift for ContractItem {
    fn shift(&mut self, by: usize) {
        match self {
            ContractItem::Ghost(ghost) => ghost.shift(by),
            ContractItem::Assume(condition) | ContractItem::Guarantee(condition) => {
                condition.shift(by);
            }
            ContractItem::Mode(mode) => mode.shift(by),
            ContractItem::Import(import) => import.shift(by),
            ContractItem::AssumptionVars(AssumptionVars { names, span }) => {
                for name in names {
                    name.shift(by);
                }
                span.shift(by);
            }
        }
    }
}

impl Shift for Ghost {
    fn shift(&mut self, by: usize) {
        let Ghost {
            name,
            ty,
            value,
            constant: _,
            span,
        } = self;
        name.shift(by);
        ty.shift(by);
        value.shift(by);
        span.shift(by);
    }
}

impl Shift for Condition {
    fn shift(&mut self, by: usize) {
        let Condition {
            name: _,
            weakly: _,
            expr,
            span,
        } = self;
        expr.shift(by);
        span.shift(by);
    }
}

impl Shift for Mode {
    fn shift(&mut self, by: usize) {
        let Mode {
            name,
            requires,
            ensures,
            span,
        } = self;
        name.shift(by);
        requires.shift(by);
        ensures.shift(by);
        span.shift(by);
    }
}

impl Shift for Import {
    fn shift(&mut self, by: usize) {
        let Import {
            contract,
            arguments,
            inputs: _,
            span,
        } = self;
        contract.shift(by);
        arguments.shift(by);
        span.shift(by);
    }
}

impl Shift for ContractDecl {
    fn shift(&mut self, by: usize) {
        let ContractDecl {
            name,
            inputs,
            outputs,
            contract,
            span,
        } = self;
        name.shift(by);
        inputs.shift(by);
        outputs.shift(by);
        contract.shift(by);
        span.shift(by);
    }
}

impl Shift for Ident {
    fn shift(&mut self, by: usize) {
        let Ident { name: _, span } = self;
        span.shift(by);
    }
}

impl Shift for Clock {
    fn shift(&mut self, by: usize) {
        let Clock { name, value, span } = self;
        name.shift(by);
        value.shift(by);
        span.shift(by);
    }
}

impl Shift for ClockValue {
    fn shift(&mut self, by: usize) {
        match self {
            ClockValue::True | ClockValue::False => {}
            ClockValue::Variant(variant) => variant.shift(by),
        }
    }
}

impl Shift for MergeCase {
    fn shift(&mut self, by: usize) {
        let MergeCase {
            label,
            label_span,
            expr,
        } = self;
        label.shift(by);
        label_span.shift(by);
        expr.shift(by);
    }
}

impl Shift for CallClock {
    fn shift(&mut self, by: usize) {
        let CallClock {
            form: _,
            every,
            restart,
            defaults,
            span,
        } = self;
        every.shift(by);
        restart.shift(by);
        defaults.shift(by);
        span.shift(by);
    }
}

impl Shift for VarDecl {
    fn shift(&mut self, by: usize) {
        let VarDecl {
            name,
            ty,
            constant: _,
        } = self;
        name.shift(by);
        ty.shift(by);
    }
}

impl Shift for Type {
    fn shift(&mut self, by: usize) {
        let Type { kind, span } = self;
        match kind {
            TypeKind::Bool
            | TypeKind::Int
            | TypeKind::Real
            | TypeKind::Machine(_)
            | TypeKind::Named(_) => {}
            TypeKind::Array(element, size) => {
                element.shift(by);
                size.shift(by);
            }
            TypeKind::Enum(variants) => variants.shift(by),
            TypeKind::Record(fields) => fields.shift(by),
            TypeKind::Tuple(elements) => elements.shift(by),
            TypeKind::Subrange(low, high) => {
                low.shift(by);
                high.shift(by);
            }
            TypeKind::Refinement {
                variable,
                base,
                predicate,
            } => {
                variable.shift(by);
                base.shift(by);
                predicate.shift(by);
            }
        }
        span.shift(by);
    }
}

impl Shift for Item {
    fn shift(&mut self, by: usize) {
        match self {
            Item::Equation(Equation {
                lhs,
                indices,
                rhs,
                span,
            }) => {
                lhs.shift(by);
                indices.shift(by);
                rhs.shift(by);
                span.shift(by);
            }
            Item::Assert(Assert { expr, span }) => {
                expr.shift(by);
                span.shift(by);
            }
            Item::Property(Property {
                name: _,
                kind,
                expr,
                span,
            }) => {
                if let PropertyKind::Reachable(Some(bound)) = kind {
                    bound.span.shift(by);
                }
                expr.shift(by);
                span.shift(by);
            }
        }
    }
}

impl Shift for Expr {
    fn shift(&mut self, by: usize) {
        let Expr { kind, span } = self;
        match kind {
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::Name(_)
            | ExprKind::Error => {}
            ExprKind::Unary {
                op: _,
                op_span,
                operand,
            } => {
                op_span.shift(by);
                operand.shift(by);
            }
            ExprKind::Binary {
                op: _,
                op_span,
                lhs,
                rhs,
            } => {
                op_span.shift(by);
                lhs.shift(by);
                rhs.shift(by);
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                lazy: _,
            } => {
                condition.shift(by);
                then_branch.shift(by);
                else_branch.shift(by);
            }
            ExprKind::Call {
                callee,
                args,
                clock,
            } => {
                callee.shift(by);
                args.shift(by);
                clock.shift(by);
            }
            ExprKind::When { expr, clock } => {
                expr.shift(by);
                clock.shift(by);
            }
            ExprKind::Merge { on, cases } => {
                on.shift(by);
                cases.shift(by);
            }
            ExprKind::Tuple(elements)
            | ExprKind::TupleValue(elements)
            | ExprKind::Array(elements) => elements.shift(by),
            ExprKind::Update { value, assignments } => {
                value.shift(by);
                for Assignment { target, value } in assignments {
                    match target {
                        Target::Index(index) => index.shift(by),
                        Target::Field(field) => field.shift(by),
                    }
                    value.shift(by);
                }
            }
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                a.shift(by);
                b.shift(by);
            }
            ExprKind::Field { record, field } => {
                record.shift(by);
                field.shift(by);
            }
            ExprKind::Record { name, fields } => {
                name.shift(by);
                fields.shift(by);
            }
            ExprKind::ModeRef(path) => path.shift(by),
            ExprKind::Ascription { expr, ty } => {
                expr.shift(by);
                ty.shift(by);
            }
            ExprKind::Any {
                choose: _,
                variable,
                ty,
                predicate,
            } => {
                variable.shift(by);
                ty.shift(by);
                predicate.shift(by);
            }
        }
        span.shift(by);
    }
}

impl Shift for Diagnostic {
    fn shift(&mut self, by: usize) {
        let Diagnostic {
            severity: _,
            code: _,
            message: _,
            primary,
            secondary,
            notes: _,
            help: _,
            suggestions,
        } = self;
        primary.shift(by);
        secondary.shift(by);
        suggestions.shift(by);
    }
}

impl Shift for Label {
    fn shift(&mut self, by: usize) {
        let Label { span, message: _ } = self;
        span.shift(by);
    }
}

impl Shift for Suggestion {
    fn shift(&mut self, by: usize) {
        let Suggestion { message: _, edits } = self;
        edits.shift(by);
    }
}

impl Shift for Edit {
    fn shift(&mut self, by: usize) {
        let Edit {
            span,
            replacement: _,
        } = self;
        span.shift(by);
    }
}

impl Expr {
    /// Moves every span of the expression by `by`: for a copy of it, placed
    /// in a file of its own in [`Sources`](crate::Sources).
    pub fn shift_spans(&mut self, by: usize) {
        Shift::shift(self, by);
    }
}

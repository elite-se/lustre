//! Warns about a `pre` that may be read in the first step, where it has no
//! value: one that no `->` guards. Kind 2 3.0.0 warns about the same ones.
//!
//! The right operand of `a -> b` is guarded, and so is everything in it, with
//! two exceptions. The operand of a `pre` is not: in `0 -> pre pre x` the
//! inner `pre` reads before the first step. Nor are the arguments of a call:
//! a called node keeps state from its first step on. Kind 2 treats the
//! arguments of a function the same, though a function keeps none. The clock
//! and the defaults of an activated call keep the guard.

use crate::{Diagnostic, Span, ast, codes};

pub(crate) fn check(program: &ast::Program, out: &mut Vec<Diagnostic>) {
    let mut check = Check { out };
    for declaration in &program.declarations {
        match declaration {
            ast::Declaration::Node(node) => {
                for bound in node.bounds() {
                    check.expr(bound, false);
                }
                // A function has no `pre` at all, which is an error of its
                // own (E0210). Its bounds may have one (`kind2-caveats.md`).
                if node.kind == ast::NodeKind::Function {
                    continue;
                }
                if let Some(contract) = &node.contract {
                    check.contract(contract);
                }
                for item in &node.body {
                    match item {
                        ast::Item::Equation(equation) => check.expr(&equation.rhs, false),
                        ast::Item::Assert(assert) => check.expr(&assert.expr, false),
                        ast::Item::Property(property) => check.expr(&property.expr, false),
                    }
                }
            }
            ast::Declaration::Contract(contract) => check.contract(&contract.contract),
            ast::Declaration::Include(_)
            | ast::Declaration::Const(_)
            | ast::Declaration::Type(_) => {}
        }
    }
}

struct Check<'a> {
    out: &'a mut Vec<Diagnostic>,
}

impl Check<'_> {
    fn contract(&mut self, contract: &ast::Contract) {
        for item in &contract.items {
            match item {
                ast::ContractItem::Ghost(ghost) => self.expr(&ghost.value, false),
                ast::ContractItem::Assume(condition) | ast::ContractItem::Guarantee(condition) => {
                    self.expr(&condition.expr, false);
                }
                ast::ContractItem::Mode(mode) => {
                    for condition in mode.requires.iter().chain(&mode.ensures) {
                        self.expr(&condition.expr, false);
                    }
                }
                ast::ContractItem::Import(import) => {
                    for argument in &import.arguments {
                        self.expr(argument, false);
                    }
                }
            }
        }
    }

    fn expr(&mut self, expr: &ast::Expr, guarded: bool) {
        use ast::ExprKind;
        match &expr.kind {
            ExprKind::Unary {
                op: ast::UnaryOp::Pre,
                operand,
                ..
            } => {
                if !guarded {
                    self.out.push(unguarded(expr.span));
                }
                self.expr(operand, false);
            }
            ExprKind::Binary {
                op: ast::BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => {
                self.expr(lhs, guarded);
                self.expr(rhs, true);
            }
            // `a fby b` is `a -> pre b`: `b` is the operand of a `pre`.
            ExprKind::Binary {
                op: ast::BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => {
                self.expr(lhs, guarded);
                self.expr(rhs, false);
            }
            // Their operands have no state at all, or error E0210 says so.
            ExprKind::Binary {
                op: ast::BinaryOp::AndThen | ast::BinaryOp::OrElse | ast::BinaryOp::LazyImplies,
                ..
            } => {}
            // So have the branches of `when c then a else b`.
            ExprKind::If {
                condition,
                lazy: true,
                ..
            } => self.expr(condition, guarded),
            ExprKind::Call { args, clock, .. } => {
                for part in clock.iter().flat_map(|clock| clock.exprs()) {
                    self.expr(part, guarded);
                }
                for arg in args {
                    self.expr(arg, false);
                }
            }
            _ => {
                for child in expr.children() {
                    self.expr(child, guarded);
                }
            }
        }
    }
}

fn unguarded(span: Span) -> Diagnostic {
    Diagnostic::warning(
        codes::UNGUARDED_PRE,
        "`pre` has no value in the first step",
        span,
    )
    .label("no `->` guards it")
    .note(
        "in the first step, a proof lets it take any value of its type, and a simulation shows `_`",
    )
    .help("give the first step a value of its own: `v -> pre e`")
}

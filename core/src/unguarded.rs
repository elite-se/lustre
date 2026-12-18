//! Warns about a `pre` that may be read in the first step, where it has no
//! value: one that no `->` guards. Kind 2 3.0.0 warns about the same ones;
//! [`ast::Expr::unguarded_pres`] has the rule.

use crate::{Diagnostic, Span, ast, codes};

pub(crate) fn check(program: &ast::Program, out: &mut Vec<Diagnostic>) {
    let mut check = Check { out };
    for declaration in &program.declarations {
        match declaration {
            ast::Declaration::Node(node) => {
                for bound in node.bounds() {
                    check.expr(bound);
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
                        ast::Item::Equation(equation) => check.expr(&equation.rhs),
                        ast::Item::Assert(assert) => check.expr(&assert.expr),
                        ast::Item::Property(property) => check.expr(&property.expr),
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
                ast::ContractItem::Ghost(ghost) => self.expr(&ghost.value),
                ast::ContractItem::Assume(condition) | ast::ContractItem::Guarantee(condition) => {
                    self.expr(&condition.expr);
                }
                ast::ContractItem::Mode(mode) => {
                    for condition in mode.requires.iter().chain(&mode.ensures) {
                        self.expr(&condition.expr);
                    }
                }
                ast::ContractItem::Import(import) => {
                    for argument in &import.arguments {
                        self.expr(argument);
                    }
                }
                ast::ContractItem::AssumptionVars(_) => {}
            }
        }
    }

    fn expr(&mut self, expr: &ast::Expr) {
        for pre in expr.unguarded_pres() {
            self.out.push(unguarded(pre.span));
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

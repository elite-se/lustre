//! The `kind2` dialect: its feature flags, the checks that apply them, and
//! the rules of Kind 2 that need more than the syntax of one declaration.
//!
//! The grammar accepts the permissive form of every feature. The checks here
//! run after parsing and name the flag, so the user never gets a generic
//! syntax error for something a flag controls.
//!
//! What "off" does is defined per feature: a warning if the program still has
//! a meaning without the feature, an error if it does not.

use std::collections::HashMap;

use lustre_parser::{Dialect, ast};

use crate::{Diagnostic, Span, codes};

/// A language rule of the `kind2` dialect that the user can switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feature {
    /// The `fby` operator, which Kind 2 gains after release 3.0.0. Off: an
    /// error.
    Fby,
}

impl Feature {
    pub const ALL: &[Feature] = &[Feature::Fby];

    /// The name used on the command line and in messages.
    pub fn name(self) -> &'static str {
        match self {
            Feature::Fby => "fby",
        }
    }

    /// What the feature allows, and why it can be switched, for people.
    pub fn description(self) -> &'static str {
        match self {
            Feature::Fby => {
                "The `fby` operator: `a fby b` is `a` in the first step and the previous value of `b` afterwards. Kind 2 3.0.0 does not have it; its development version does."
            }
        }
    }

    pub fn from_name(name: &str) -> Option<Feature> {
        Self::ALL.iter().copied().find(|f| f.name() == name)
    }
}

/// Which features of the `kind2` dialect are on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Features {
    fby: bool,
}

impl Default for Features {
    /// What Kind 2 3.0.0 accepts.
    fn default() -> Self {
        Self { fby: false }
    }
}

impl Features {
    pub fn is_enabled(&self, feature: Feature) -> bool {
        match feature {
            Feature::Fby => self.fby,
        }
    }

    pub fn set(&mut self, feature: Feature, enabled: bool) {
        match feature {
            Feature::Fby => self.fby = enabled,
        }
    }
}

pub(crate) fn check(program: &ast::Program, features: &Features, out: &mut Vec<Diagnostic>) {
    enum_aliases(program, out);
    if !features.is_enabled(Feature::Fby) {
        program.for_each_expr(&mut |expr| {
            if let ast::ExprKind::Binary {
                op: ast::BinaryOp::Fby,
                op_span,
                ..
            } = &expr.kind
            {
                out.push(fby(*op_span));
            }
        });
    }
}

/// The note that every diagnostic about a switched-off feature carries.
fn feature_is_off(feature: Feature) -> String {
    format!(
        "feature `{}` of dialect `{}` is off",
        feature.name(),
        Dialect::Kind2.name()
    )
}

fn fby(op_span: Span) -> Diagnostic {
    Diagnostic::error(codes::FBY, "the `fby` operator is not available", op_span)
        .label("not available")
        .note(feature_is_off(Feature::Fby))
        .note("Kind 2 3.0.0 has no `fby` operator")
        .help("`a fby b` means `a -> pre b`")
}

/// Kind 2 rejects `type e = color;` when `color` is an enumeration: the alias
/// would declare the values of `color` a second time.
fn enum_aliases(program: &ast::Program, out: &mut Vec<Diagnostic>) {
    let types: HashMap<&str, &ast::TypeDecl> = program
        .declarations
        .iter()
        .filter_map(|declaration| match declaration {
            ast::Declaration::Type(ty) => Some((ty.name.name.as_str(), ty)),
            _ => None,
        })
        .collect();
    let declared = program
        .declarations
        .iter()
        .filter_map(|declaration| match declaration {
            ast::Declaration::Type(ty) => Some(ty),
            _ => None,
        });
    for alias in declared {
        let mut current = alias;
        // Follows the chain of aliases; a circular one ends after as many steps
        // as there are types.
        for _ in 0..types.len() {
            let Some(ast::Type {
                kind: ast::TypeKind::Named(target),
                ..
            }) = &current.definition
            else {
                break;
            };
            let Some(next) = types.get(target.as_str()) else {
                break;
            };
            current = next;
        }
        let enumeration = matches!(
            current.definition,
            Some(ast::Type {
                kind: ast::TypeKind::Enum(_),
                ..
            })
        );
        if enumeration && !std::ptr::eq(current, alias) {
            let Some(definition) = &alias.definition else {
                continue;
            };
            out.push(
                Diagnostic::error(
                    codes::ENUM_ALIAS,
                    format!(
                        "`{}` cannot be another name for the enumeration `{}`",
                        alias.name.name, current.name.name
                    ),
                    definition.span,
                )
                .label("an enumeration")
                .secondary(current.name.span, "declared here")
                .note("Kind 2 3.0.0 rejects a second name for an enumeration")
                .help(format!(
                    "use `{}` in place of `{}`",
                    current.name.name, alias.name.name
                )),
            );
        }
    }
}

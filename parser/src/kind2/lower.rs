//! Lowers the ANTLR parse tree to the AST.
//!
//! The tree can be incomplete after a syntax error. Lowering then keeps what
//! it can and leaves out the rest; the parser has already reported the error.

use std::rc::Rc;

use antlr4rust::parser_rule_context::ParserRuleContext;
use antlr4rust::token::Token;
use antlr4rust::tree::TerminalNode;

use super::blocks::{self, BodyItem};
use super::{hex, span_from};
use crate::generated::kind2parser::*;
use crate::generated::kind2parser::{
    Kind2_BOOL as TOKEN_BOOL, Kind2_IDENT as TOKEN_IDENT, Kind2_INT as TOKEN_INT,
    Kind2_REAL as TOKEN_REAL,
};
use crate::{Diagnostic, Span, ast, codes};

pub(super) fn program(
    ctx: &ProgramContextAll<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> ast::Program {
    let mut lowerer = Lowerer { diagnostics };

    let mut declarations = Vec::new();
    for include in ctx.include_all() {
        declarations.extend(lowerer.include(&include).map(ast::Declaration::Include));
    }
    for declaration in ctx.declaration_all() {
        lowerer.declaration(&declaration, &mut declarations);
    }
    // The two loops above lose the order in which includes and other
    // declarations were written.
    declarations.sort_by_key(|declaration| match declaration {
        ast::Declaration::Include(include) => include.span.start,
        ast::Declaration::Const(constant) => constant.span.start,
        ast::Declaration::Type(ty) => ty.span.start,
        ast::Declaration::Node(node) => node.span.start,
        ast::Declaration::Contract(contract) => contract.span.start,
    });
    ast::Program {
        declarations,
        constraints: Vec::new(),
    }
}

type Terminal<'input> = TerminalNode<'input, Kind2ParserContextType>;
type ExprCtx<'input> = Option<Rc<ExprContextAll<'input>>>;

struct Lowerer<'a> {
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Lowerer<'_> {
    /// The decimal digits of a number token, which may be hexadecimal.
    fn number<'t>(&mut self, token: &(impl Token<Data = str> + ?Sized + 't)) -> Option<String> {
        let decimal = hex::decimal(token.get_text());
        if decimal.is_none() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::UNSUPPORTED,
                    "this exponent is too large",
                    token_span(token),
                )
                .label(format!(
                    "a power of 2 beyond {} either way is not supported",
                    hex::MAX_EXPONENT
                )),
            );
        }
        decimal
    }

    fn include(&mut self, ctx: &IncludeContextAll<'_>) -> Option<ast::Include> {
        // `include "file.lus"`, as one token.
        let token = real_token(ctx.directive.as_deref()?)?;
        let directive = token.get_text();
        let quoted = directive.trim_start_matches("include").trim_start();
        let start = token_span(token).end - quoted.len();
        if !(quoted.len() >= 2 && quoted.ends_with('"')) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::UNKNOWN_CHARACTER,
                    "unterminated string",
                    Span::new(start, start + 1),
                )
                .label("this string is not closed on its line"),
            );
            // Where the path ends is unknown, so no file is read.
            return None;
        }
        let path = quoted.trim_matches('"');
        Some(ast::Include {
            path: path.to_owned(),
            path_span: Span::new(start, token_span(token).end),
            span: ctx_span(ctx),
        })
    }

    fn declaration(&mut self, ctx: &DeclarationContextAll<'_>, out: &mut Vec<ast::Declaration>) {
        if let Some(constants) = ctx.constDecl() {
            for definition in constants.constDef_all() {
                out.extend(
                    self.constants(&definition)
                        .into_iter()
                        .map(ast::Declaration::Const),
                );
            }
        } else if let Some(params) = ctx.paramDecl() {
            // `param k: int;` is `const k: int;`. Kind 2 has no value here.
            for definition in params.constDef_all() {
                let constants = self.constants(&definition);
                if let Some(value) = constants
                    .iter()
                    .find_map(|constant| constant.value.as_ref())
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::SYNTAX_ERROR,
                            "a `param` has no value",
                            value.span,
                        )
                        .label("a value")
                        .note("the value of a `param` comes from outside the program")
                        .help("declare a constant with a value with `const`"),
                    );
                }
                out.extend(constants.into_iter().map(ast::Declaration::Const));
            }
        } else if let Some(types) = ctx.typeDecl() {
            for (index, definition) in types.typeDef_all().iter().enumerate() {
                if index > 0 {
                    self.type_without_keyword(definition);
                }
                out.extend(
                    self.types(definition)
                        .into_iter()
                        .map(ast::Declaration::Type),
                );
            }
        } else if let Some(node) = ctx.nodeDecl() {
            out.extend(self.node(&node).map(ast::Declaration::Node));
        } else if let Some(contract) = ctx.contractDecl() {
            out.extend(
                self.contract_decl(&contract)
                    .map(ast::Declaration::Contract),
            );
        }
    }

    fn params(&mut self, list: &Option<Rc<ParamListContextAll<'_>>>) -> Vec<ast::VarDecl> {
        list.as_ref()
            .map(|list| var_decls(&list.paramGroup_all(), self.diagnostics))
            .unwrap_or_default()
    }

    fn contract_decl(&mut self, ctx: &ContractDeclContextAll<'_>) -> Option<ast::ContractDecl> {
        let span = ctx_span(ctx);
        Some(ast::ContractDecl {
            name: ident(ctx.name.as_deref()?)?,
            inputs: self.params(&ctx.inputs),
            outputs: self.params(&ctx.outputs),
            contract: ast::Contract {
                items: self.contract_items(&ctx.contractItem_all()),
                span,
            },
            span,
        })
    }

    fn contract(&mut self, ctx: &ContractContextAll<'_>) -> ast::Contract {
        ast::Contract {
            items: self.contract_items(&ctx.contractItem_all()),
            span: ctx_span(ctx),
        }
    }

    fn contract_items(
        &mut self,
        items: &[Rc<ContractItemContextAll<'_>>],
    ) -> Vec<ast::ContractItem> {
        items
            .iter()
            .filter_map(|item| self.contract_item(item))
            .collect()
    }

    fn contract_item(&mut self, ctx: &ContractItemContextAll<'_>) -> Option<ast::ContractItem> {
        let span = contract_item_span(ctx);
        match ctx {
            ContractItemContextAll::GhostVarContext(ghost) => {
                Some(ast::ContractItem::Ghost(ast::Ghost {
                    name: ident(ghost.name.as_deref()?)?,
                    ty: ghost.typeName().and_then(|ty| type_name(&ty)),
                    value: self.operand(ghost.expr(), span),
                    constant: false,
                    span,
                }))
            }
            ContractItemContextAll::GhostConstContext(ghost) => {
                Some(ast::ContractItem::Ghost(ast::Ghost {
                    name: ident(ghost.name.as_deref()?)?,
                    ty: ghost.typeName().and_then(|ty| type_name(&ty)),
                    value: self.operand(ghost.expr(), span),
                    constant: true,
                    span,
                }))
            }
            ContractItemContextAll::ImportContractContext(import) => {
                let mut arguments: Vec<ast::Expr> =
                    import.expr_all().iter().map(|arg| self.expr(arg)).collect();
                let inputs = arguments.len();
                // The first name is the contract's.
                arguments.extend(idents(&import.IDENT_all()).into_iter().skip(1).map(|name| {
                    ast::Expr {
                        span: name.span,
                        kind: ast::ExprKind::Name(name.name),
                    }
                }));
                Some(ast::ContractItem::Import(ast::Import {
                    contract: ident(import.name.as_deref()?)?,
                    arguments,
                    inputs,
                    span,
                }))
            }
            ContractItemContextAll::ConditionContext(condition) => {
                let word = real_token(condition.word.as_deref()?)?;
                let made =
                    self.condition(condition.label.as_deref(), condition.expr(), span, false);
                self.condition_item(word, made)
            }
            ContractItemContextAll::WeakConditionContext(condition) => {
                let weak = real_token(condition.weak.as_deref()?)?;
                if weak.get_text() != "weakly" {
                    self.unknown_word(weak, "`weakly`");
                    return None;
                }
                let word = real_token(condition.word.as_deref()?)?;
                let made = self.condition(condition.label.as_deref(), condition.expr(), span, true);
                self.condition_item(word, made)
            }
            ContractItemContextAll::ModeDeclContext(mode) => {
                let word = real_token(mode.word.as_deref()?)?;
                if word.get_text() != "mode" {
                    self.unknown_word(word, CONTRACT_ITEMS);
                    return None;
                }
                let mut requires = Vec::new();
                let mut ensures: Vec<ast::Condition> = Vec::new();
                for item in mode.modeItem_all() {
                    let item_span = ctx_span(&*item);
                    let Some(word) = item.word.as_deref().and_then(real_token) else {
                        continue;
                    };
                    let condition =
                        self.condition(item.label.as_deref(), item.expr(), item_span, false);
                    match word.get_text() {
                        "require" if !ensures.is_empty() => self.diagnostics.push(
                            Diagnostic::error(
                                codes::SYNTAX_ERROR,
                                "a `require` comes after an `ensure`",
                                token_span(word),
                            )
                            .label("after an `ensure` of this mode")
                            .note(
                                "as in Kind 2, the `require`s of a mode come before its `ensure`s",
                            ),
                        ),
                        "require" => requires.push(condition),
                        "ensure" => ensures.push(condition),
                        _ => self.unknown_word(word, "`require` or `ensure`"),
                    }
                }
                Some(ast::ContractItem::Mode(ast::Mode {
                    name: ident(mode.name.as_deref()?)?,
                    requires,
                    ensures,
                    span,
                }))
            }
            ContractItemContextAll::AssumptionVarsContext(vars) => {
                let names = idents(&vars.IDENT_all());
                // The grammar lets the list be empty, to say so here.
                if names.is_empty() {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::SYNTAX_ERROR,
                            "`assumption_vars` names no variable",
                            span,
                        )
                        .label("expected an input or output after `assumption_vars`")
                        .help("name one, as in `assumption_vars x;`, or remove the item"),
                    );
                }
                Some(ast::ContractItem::AssumptionVars(ast::AssumptionVars {
                    names,
                    span,
                }))
            }
            ContractItemContextAll::Error(_) => None,
        }
    }

    fn condition(
        &mut self,
        label: Option<&(impl Token<Data = str> + ?Sized)>,
        expr: ExprCtx<'_>,
        span: Span,
        weakly: bool,
    ) -> ast::Condition {
        ast::Condition {
            name: label
                .and_then(real_token)
                .map(|name| name.get_text().trim_matches('"').to_owned()),
            weakly,
            expr: self.operand(expr, span),
            span,
        }
    }

    /// `assume` or `guarantee`, by the word that starts the item.
    fn condition_item<T: Token<Data = str> + ?Sized>(
        &mut self,
        word: &T,
        condition: ast::Condition,
    ) -> Option<ast::ContractItem> {
        match word.get_text() {
            "assume" => Some(ast::ContractItem::Assume(condition)),
            "guarantee" => Some(ast::ContractItem::Guarantee(condition)),
            _ => {
                self.unknown_word(word, CONTRACT_ITEMS);
                None
            }
        }
    }

    /// A word where a contract expects one of `expected`.
    fn unknown_word<T: Token<Data = str> + ?Sized>(&mut self, word: &T, expected: &str) {
        let text = word.get_text();
        self.diagnostics.push(
            Diagnostic::error(
                codes::SYNTAX_ERROR,
                format!("expected {expected}, found `{text}`"),
                token_span(word),
            )
            .label(format!("expected {expected}")),
        );
    }

    /// The grammar has one permissive rule for constants; the combinations
    /// that make no sense are rejected here.
    fn constants(&mut self, ctx: &ConstDefContextAll<'_>) -> Vec<ast::ConstDecl> {
        let span = ctx_span(ctx);
        let names = idents(&ctx.IDENT_all());
        let ty = ctx.typeName().and_then(|ty| type_name(&ty));
        let value = ctx.expr().map(|value| self.expr(&value));

        match (&value, names.as_slice()) {
            (Some(value), [first, .., last]) => self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    "several constants cannot share one value",
                    value.span,
                )
                .label("this value")
                .secondary(first.span.to(last.span), "is given to all of these")
                .help("declare each constant on its own, with its own value"),
            ),
            (None, [first, ..]) if ty.is_none() => self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("constant `{}` has neither a type nor a value", first.name),
                    span,
                )
                .label("expected `:` and a type, or `=` and a value"),
            ),
            _ => {}
        }

        if let ([name], None, Some(value)) = (names.as_slice(), &ty, &value) {
            self.untyped_constant(name, value);
        }

        names
            .into_iter()
            .map(|name| ast::ConstDecl {
                name,
                ty: ty.clone(),
                value: value.clone(),
                span,
            })
            .collect()
    }

    /// Lustre V4 lets one `type` keyword introduce a list of declarations.
    /// Kind 2 wants the keyword before each one.
    fn type_without_keyword(&mut self, ctx: &TypeDefContextAll<'_>) {
        let span = ctx_span(ctx);
        let start = Span::new(span.start, span.start);
        self.diagnostics.push(
            Diagnostic::error(
                codes::KEYWORD_PER_TYPE,
                "expected `type` before this declaration",
                span,
            )
            .label("continues the declaration above")
            .note("Kind 2 accepts one declaration per `type` keyword")
            .suggest("add `type`", start, "type "),
        );
    }

    /// Kind 2 rejects a constant that has a value and no type, so the dialect
    /// does too.
    fn untyped_constant(&mut self, name: &ast::Ident, value: &ast::Expr) {
        let diagnostic = Diagnostic::error(
            codes::UNTYPED_CONSTANT,
            format!("constant `{}` has no type", name.name),
            name.span,
        )
        .label("needs a type")
        .note("the `kind2` dialect requires a type on every constant, as Kind 2 does");

        // Only a literal shows its type without a typechecker.
        let ty = match value.kind {
            ast::ExprKind::Bool(_) => Some("bool"),
            ast::ExprKind::Int(_) => Some("int"),
            ast::ExprKind::Real(_) => Some("real"),
            _ => None,
        };
        let after_name = Span::new(name.span.end, name.span.end);
        self.diagnostics.push(match ty {
            Some(ty) => diagnostic.suggest(
                format!("add the type `{ty}`"),
                after_name,
                format!(": {ty}"),
            ),
            None => diagnostic.help("write the type after the name, for example `c: int = 1`"),
        });
    }

    fn types(&mut self, ctx: &TypeDefContextAll<'_>) -> Vec<ast::TypeDecl> {
        let span = ctx_span(ctx);
        let definition = match (ctx.typeName(), ctx.enumType(), ctx.recordType()) {
            (Some(ty), _, _) => type_name(&ty),
            (None, Some(enumeration), _) => Some(ast::Type {
                kind: ast::TypeKind::Enum(idents(&enumeration.IDENT_all())),
                span: ctx_span(&*enumeration),
            }),
            (None, None, Some(record)) => {
                let mut fields = Vec::new();
                for group in record.fieldGroup_all() {
                    let Some(ty) = group.typeName().and_then(|ty| type_name(&ty)) else {
                        continue;
                    };
                    for name in idents(&group.IDENT_all()) {
                        fields.push((name, ty.clone()));
                    }
                }
                Some(ast::Type {
                    kind: ast::TypeKind::Record(fields),
                    span: ctx_span(&*record),
                })
            }
            (None, None, None) => None,
        };
        let names = idents(&ctx.IDENT_all());
        // Each type would declare the same values again.
        if let (Some(ast::TypeKind::Enum(_)), [first, .., last]) =
            (definition.as_ref().map(|ty| &ty.kind), names.as_slice())
        {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    "several types cannot share one enumeration",
                    first.span.to(last.span),
                )
                .label("these types")
                .help("declare one type with the enumeration, and use its name"),
            );
        }
        names
            .into_iter()
            .map(|name| ast::TypeDecl {
                name,
                definition: definition.clone(),
                span,
            })
            .collect()
    }

    fn node(&mut self, ctx: &NodeDeclContextAll<'_>) -> Option<ast::Node> {
        let kind = match real_token(ctx.kind.as_deref()?)?.get_text() {
            "function" => ast::NodeKind::Function,
            _ => ast::NodeKind::Node,
        };
        for list in [&ctx.inputs, &ctx.outputs].into_iter().flatten() {
            self.check_clocked_declarations(&list.paramGroup_all(), "an input or output");
        }

        let mut locals = Vec::new();
        let mut constants = Vec::new();
        for local in ctx.localDecl_all() {
            match &*local {
                LocalDeclContextAll::LocalVarsContext(vars) => {
                    self.check_clocked_declarations(&vars.paramGroup_all(), "a local variable");
                    locals.extend(var_decls(&vars.paramGroup_all(), self.diagnostics));
                }
                LocalDeclContextAll::LocalConstsContext(consts) => {
                    for definition in consts.constDef_all() {
                        constants.extend(self.constants(&definition));
                    }
                }
                LocalDeclContextAll::Error(_) => {}
            }
        }

        let imported = ctx.imported.is_some();
        let name = ident(ctx.name.as_deref()?)?;
        let has_body = ctx.body.is_some() || !ctx.localDecl_all().is_empty();
        let span = ctx_span(ctx);
        if imported && has_body {
            let start = ctx
                .localDecl_all()
                .first()
                .map(|local| ctx_span(&**local).start)
                .or_else(|| {
                    ctx.body
                        .as_deref()
                        .and_then(real_token)
                        .map(|body| token_span(body).start)
                })
                .unwrap_or(span.start);
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("the imported node `{}` has a body", name.name),
                    Span::new(start, span.end),
                )
                .label("an imported node has no body")
                .secondary(name.span, "declared `imported` here")
                .help("remove the body, or `imported` to give the node this body"),
            );
        } else if !imported && !has_body && !self.has_error_in(span) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("node `{}` has no body", name.name),
                    Span::new(span.end, span.end),
                )
                .label("expected `var`, `const` or `let`")
                .secondary(name.span, "this node")
                .help("add `let ... tel`, or declare the node `imported` if its contract is all there is"),
            );
        }

        let opaque = self.opacity(ctx, &name, imported);
        let inputs = self.params(&ctx.inputs);
        let outputs = self.params(&ctx.outputs);
        let items: Vec<BodyItem> = ctx
            .bodyItem_all()
            .iter()
            .flat_map(|item| self.items(item))
            .collect();
        let declared = inputs
            .iter()
            .chain(&outputs)
            .chain(&locals)
            .map(|decl| (decl.name.name.clone(), decl.ty.clone()))
            .collect();
        let mut desugar =
            blocks::Desugar::new(self.diagnostics, declared, kind == ast::NodeKind::Function);
        let body = desugar.body(items);
        locals.extend(desugar.new_locals);

        Some(ast::Node {
            kind,
            name,
            inputs,
            outputs,
            locals,
            constants,
            body,
            // `--%MAIN;` marks the node; `--!MAIN : false;` does not.
            is_main: ctx.bodyItem_all().iter().any(|item| {
                item.mainAnnotation().is_some_and(|main| {
                    main.value
                        .as_deref()
                        .is_none_or(|value| value.get_text() == "true")
                })
            }),
            imported,
            opaque,
            contract: ctx.contract().map(|contract| self.contract(&contract)),
            constraints: Vec::new(),
            span,
        })
    }

    /// Whether the node is `opaque`. As in Kind 2, an opaque node has a
    /// contract to be known by, and a transparent one a body.
    fn opacity(&mut self, ctx: &NodeDeclContextAll<'_>, name: &ast::Ident, imported: bool) -> bool {
        let Some(keyword) = ctx.opacity.as_deref().and_then(real_token) else {
            return false;
        };
        let at = token_span(keyword);
        let what = match ctx.kind.as_deref().map(|kind| kind.get_text()) {
            Some("function") => "function",
            _ => "node",
        };
        let opaque = keyword.get_text() == "opaque";
        if opaque && ctx.contract().is_none() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("the opaque {what} `{}` has no contract", name.name),
                    at,
                )
                .label("a call knows it by its contract alone")
                .secondary(name.span, "declared without a contract")
                .help("add a contract, or remove `opaque`"),
            );
        }
        if !opaque && imported {
            let next = ctx
                .kind
                .as_deref()
                .map_or(at.end, |kind| token_span(kind).start);
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("the imported {what} `{}` cannot be transparent", name.name),
                    at,
                )
                .label("known by its body")
                .secondary(name.span, format!("an imported {what} has no body"))
                .suggest("remove `transparent`", Span::new(at.start, next), ""),
            );
        }
        opaque
    }

    /// Whether a syntax error has been reported inside `span` already.
    fn has_error_in(&self, span: Span) -> bool {
        self.diagnostics
            .iter()
            .map(|diagnostic| diagnostic.primary.span.start)
            .any(|start| (span.start..=span.end).contains(&start))
    }

    fn item(&mut self, ctx: &BodyItemContextAll<'_>) -> Option<BodyItem> {
        if let Some(equation) = ctx.equation() {
            return self
                .equation(&equation)
                .map(|e| BodyItem::Item(ast::Item::Equation(e)));
        }
        if let Some(main) = ctx.mainAnnotation() {
            return Some(BodyItem::Main(ctx_span(&*main)));
        }
        if let Some(block) = ctx.ifBlock() {
            return self.if_block(&block).map(BodyItem::Block);
        }
        if let Some(block) = ctx.whenBlock() {
            let otherwise = self.branch(block.otherwise.as_deref());
            return Some(BodyItem::Block(blocks::Block {
                condition: self.operand(block.expr(), ctx_span(&*block)),
                then_items: self.branch(block.branch(0).as_deref()),
                else_items: otherwise,
                lazy: true,
                span: ctx_span(&*block),
            }));
        }
        if let Some(block) = ctx.condBlock() {
            // `cond | a: ... | b: ... otherwise: ... end` is
            // `when a then ... else when b then ... else ... end end`.
            let span = ctx_span(&*block);
            let mut else_items = self.branch(block.otherwise.as_deref());
            for case in block.condCase_all().iter().rev() {
                let case_span = ctx_span(&**case);
                else_items = vec![BodyItem::Block(blocks::Block {
                    condition: self.operand(case.expr(), case_span),
                    then_items: self.branch(case.branch().as_deref()),
                    else_items,
                    lazy: true,
                    span: Span::new(case_span.start, span.end),
                })];
            }
            return else_items.pop();
        }
        if let Some(frame) = ctx.frameBlock() {
            let keyword = frame
                .keyword
                .as_deref()
                .map_or(ctx_span(&*frame), token_span);
            return Some(BodyItem::Frame(blocks::Frame {
                variables: idents(&frame.IDENT_all()),
                initial: frame
                    .equation_all()
                    .iter()
                    .filter_map(|equation| self.equation(equation))
                    .collect(),
                body: frame
                    .bodyItem_all()
                    .iter()
                    .flat_map(|item| self.items(item))
                    .collect(),
                keyword,
            }));
        }
        if let Some(assertion) = ctx.assertion() {
            let span = ctx_span(&*assertion);
            let expr = self.operand(assertion.expr(), span);
            return Some(BodyItem::Item(ast::Item::Assert(ast::Assert {
                expr,
                span,
            })));
        }
        None
    }

    /// The items of a body item: one, or two for `check p provided q`.
    fn items(&mut self, ctx: &BodyItemContextAll<'_>) -> Vec<BodyItem> {
        match ctx.property() {
            Some(property) => self.property(&property),
            None => self.item(ctx).into_iter().collect(),
        }
    }

    /// `check p;`, `check reachable p from 2;`, or, as in Kind 2, `check p
    /// provided q;` as `q => p` and the guard `q`, which is to be reachable.
    fn property(&mut self, ctx: &PropertyContextAll<'_>) -> Vec<BodyItem> {
        let span = ctx_span(ctx);
        let name = ctx
            .name
            .as_deref()
            .and_then(real_token)
            .map(|name| name.get_text().trim_matches('"').to_owned());
        let expr = self.operand(ctx.expr(0), span);
        let item = |name, kind, expr, span| {
            BodyItem::Item(ast::Item::Property(ast::Property {
                name,
                kind,
                expr,
                span,
            }))
        };
        if ctx.reachable.is_some() {
            let bound = ctx.bound().and_then(|bound| self.bound(&bound));
            if let (Some(provided), Some(guard)) = (ctx.provided.as_deref(), ctx.guard.as_deref()) {
                let at = Span::new(token_span(provided).start, expr_span(guard).end);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::SYNTAX_ERROR,
                        "a reachability property has no `provided`",
                        at,
                    )
                    .label("only an invariant has a guard")
                    .note("as in Kind 2, `check p provided q;` checks `p` where `q` holds, and that some run reaches `q`")
                    .help("look for both together: `check reachable p and q;`"),
                );
            }
            return vec![item(name, ast::PropertyKind::Reachable(bound), expr, span)];
        }
        if let Some(bound) = ctx.bound() {
            let mut diagnostic = Diagnostic::error(
                codes::SYNTAX_ERROR,
                "only a reachability property has a bound",
                ctx_span(&*bound),
            )
            .label("the steps in which `check reachable` looks")
            .note("as in Kind 2, an invariant holds in every step");
            diagnostic = match ctx.invariant.as_deref() {
                Some(invariant) => diagnostic.suggest(
                    "look for the expression",
                    token_span(invariant),
                    "reachable",
                ),
                None => {
                    let after = token_span(&*ctx.start()).end;
                    diagnostic.suggest(
                        "look for the expression",
                        Span::new(after, after),
                        " reachable",
                    )
                }
            };
            self.diagnostics.push(diagnostic);
        }
        let Some(guard) = ctx.guard.as_deref() else {
            return vec![item(name, ast::PropertyKind::Invariant, expr, span)];
        };
        let guard = self.expr(guard);
        let provided = ctx.provided.as_deref().map_or(guard.span, token_span);
        let implication = ast::Expr {
            span: Span::new(expr.span.start, guard.span.end),
            kind: ast::ExprKind::Binary {
                op: ast::BinaryOp::Implies,
                op_span: provided,
                lhs: Box::new(guard.clone()),
                rhs: Box::new(expr),
            },
        };
        let guard_span = guard.span;
        vec![
            item(
                name.clone(),
                ast::PropertyKind::Invariant,
                implication,
                span,
            ),
            item(name, ast::PropertyKind::Guard, guard, guard_span),
        ]
    }

    /// `from 2 within 8`, `within 8`, `at 3`.
    fn bound(&mut self, ctx: &BoundContextAll<'_>) -> Option<ast::Bound> {
        let first = self.step(ctx.first.as_deref())?;
        let last = self.step(ctx.last.as_deref())?;
        // `at 3` is from step 3 within step 3.
        let last = match ctx.at.is_some() {
            true => first,
            false => last,
        };
        Some(ast::Bound {
            first: first.unwrap_or(0),
            last,
            span: ctx_span(ctx),
        })
    }

    /// The step a bound names, if it names one; `None` if it is too large.
    fn step<T: Token<Data = str> + ?Sized>(&mut self, token: Option<&T>) -> Option<Option<usize>> {
        let Some(token) = token.and_then(real_token) else {
            return Some(None);
        };
        match token.get_text().parse() {
            Ok(step) => Some(Some(step)),
            Err(_) => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::UNSUPPORTED,
                        "this step is too large",
                        token_span(token),
                    )
                    .label(format!("at most {}", usize::MAX)),
                );
                None
            }
        }
    }

    /// `any { v: T | p }`, `choose { ... }`, or `any@<T>`, where a refinement
    /// type `T` gives the variable and the predicate, as in Kind 2.
    fn any(&mut self, ctx: &AnyContext<'_>) -> Option<ast::ExprKind> {
        let choose = ctx.kind.as_deref()?.get_text() == "choose";
        let written = ctx.typeName()?;
        let ty = type_name(&written)?;
        let (variable, ty, predicate) = match (ctx.variable.as_deref(), &ctx.predicate) {
            (Some(variable), Some(predicate)) => {
                (ident(variable)?, ty, Some(Box::new(self.expr(predicate))))
            }
            _ => match ty.kind {
                ast::TypeKind::Refinement {
                    variable,
                    base,
                    predicate,
                } => (variable, *base, Some(predicate)),
                _ => (
                    ast::Ident {
                        name: "_".to_owned(),
                        span: ty.span,
                    },
                    ty,
                    None,
                ),
            },
        };
        Some(ast::ExprKind::Any {
            choose,
            variable,
            ty: Box::new(ty),
            predicate,
        })
    }

    /// `if c then ... elsif d then ... else ... fi`: an `elsif` is an `if` in
    /// the `else` branch.
    fn if_block(&mut self, ctx: &IfBlockContextAll<'_>) -> Option<blocks::Block> {
        let span = ctx_span(ctx);
        let mut else_items = self.branch(ctx.otherwise.as_deref());
        for elsif in ctx.elsifBranch_all().iter().rev() {
            let elsif_span = ctx_span(&**elsif);
            else_items = vec![BodyItem::Block(blocks::Block {
                condition: self.operand(elsif.expr(), elsif_span),
                then_items: self.branch(elsif.branch().as_deref()),
                else_items,
                lazy: false,
                span: Span::new(elsif_span.start, span.end),
            })];
        }
        Some(blocks::Block {
            condition: self.operand(ctx.expr(), span),
            then_items: self.branch(ctx.branch(0).as_deref()),
            else_items,
            lazy: false,
            span,
        })
    }

    fn branch(&mut self, ctx: Option<&BranchContextAll<'_>>) -> Vec<BodyItem> {
        ctx.map(|branch| {
            branch
                .bodyItem_all()
                .iter()
                .flat_map(|item| self.items(item))
                .collect()
        })
        .unwrap_or_default()
    }

    fn equation(&mut self, equation: &EquationContextAll<'_>) -> Option<ast::Equation> {
        {
            let span = ctx_span(equation);
            let mut lhs = Vec::new();
            let mut indices = Vec::new();
            let targets = equation.lhs()?.target_all();
            for target in &targets {
                let mut names = idents(&target.IDENT_all()).into_iter();
                lhs.extend(names.next());
                let own: Vec<ast::Ident> = names.collect();
                // As in Kind 2, an indexed definition defines one array.
                if !own.is_empty() && targets.len() > 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::SYNTAX_ERROR,
                            "an indexed definition defines one array only",
                            ctx_span(&**target),
                        )
                        .label("indexed, next to other variables")
                        .help("give this array an equation of its own"),
                    );
                }
                indices.extend(own);
            }
            if let Some(op) = equation.op.as_deref().and_then(real_token) {
                self.check_operator(op, "=");
            }
            let rhs = self.operand(equation.expr(), span);
            Some(ast::Equation {
                lhs,
                indices,
                rhs,
                span,
            })
        }
    }

    /// Lowers a sub-expression that the grammar requires. If the parser could
    /// not produce it, the result is an error expression located at `parent`.
    fn operand(&mut self, ctx: ExprCtx<'_>, parent: Span) -> ast::Expr {
        match ctx {
            Some(ctx) => self.expr(&ctx),
            None => ast::Expr {
                kind: ast::ExprKind::Error,
                span: parent,
            },
        }
    }

    fn expr(&mut self, ctx: &ExprContextAll<'_>) -> ast::Expr {
        use ast::ExprKind;

        let span = expr_span(ctx);
        let kind = match ctx {
            // One element is a parenthesised expression, more are a tuple.
            ExprContextAll::ParenContext(paren) => {
                match (paren.expr_all().as_slice(), paren.typeName()) {
                    ([], _) => ExprKind::Error,
                    ([only], Some(written)) => match type_name(&written) {
                        Some(ty) => ExprKind::Ascription {
                            expr: Box::new(self.expr(only)),
                            ty: Box::new(ty),
                        },
                        None => ExprKind::Error,
                    },
                    ([only], None) => return self.expr(only),
                    (elements, _) => {
                        ExprKind::Tuple(elements.iter().map(|e| self.expr(e)).collect())
                    }
                }
            }
            ExprContextAll::LiteralContext(literal) => {
                match literal.value.as_deref().and_then(real_token) {
                    Some(token) => match token.get_token_type() {
                        TOKEN_BOOL => ExprKind::Bool(token.get_text() == "true"),
                        TOKEN_INT => self.number(token).map_or(ExprKind::Error, ExprKind::Int),
                        TOKEN_REAL => self.number(token).map_or(ExprKind::Error, ExprKind::Real),
                        _ => ExprKind::Error,
                    },
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::NameContext(name) => {
                match name.IDENT().and_then(|name| ident(&*name.symbol)) {
                    Some(name) => ExprKind::Name(name.name),
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::UnaryContext(unary) => {
                let token = unary.op.as_deref().and_then(real_token);
                if let Some(token) = token.filter(|token| token.get_text() == "current") {
                    self.unsupported(
                        "`current` is not supported",
                        token_span(token),
                        "Kind 2 3.0.0 has no `current`",
                        "`merge(c; e when c; d when not c)` is `e` where `c` holds and `d` \
                         elsewhere; an activated node keeps its last outputs between its steps",
                    );
                    return ast::Expr {
                        kind: ExprKind::Error,
                        span,
                    };
                }
                match token.and_then(|token| Some((token, unary_op(token.get_text())?))) {
                    Some((token, (op, lustre))) => {
                        self.check_operator(token, lustre);
                        ExprKind::Unary {
                            op,
                            op_span: token_span(token),
                            operand: Box::new(self.operand(unary.expr(), span)),
                        }
                    }
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::BinaryContext(binary) => {
                let token = binary.op.as_deref().and_then(real_token);
                match token.and_then(|token| Some((token, binary_op(token.get_text())?))) {
                    Some((token, (op, lustre))) => {
                        self.check_operator(token, lustre);
                        self.check_shift_chain(binary, op);
                        ExprKind::Binary {
                            op,
                            op_span: token_span(token),
                            lhs: Box::new(self.operand(binary.expr(0), span)),
                            rhs: Box::new(self.operand(binary.expr(1), span)),
                        }
                    }
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::IndexContext(index) => {
                let array = Box::new(self.operand(index.expr(0), span));
                let at = self.operand(index.index.clone(), span);
                match index.value.clone() {
                    None => ExprKind::Index {
                        array,
                        index: Box::new(at),
                    },
                    Some(value) => {
                        let mut assignments = vec![ast::Assignment {
                            target: ast::Target::Index(at),
                            value: self.expr(&value),
                        }];
                        for assignment in index.assignment_all() {
                            let at = ctx_span(&*assignment);
                            assignments.push(ast::Assignment {
                                target: ast::Target::Index(self.operand(assignment.at.clone(), at)),
                                value: self.operand(assignment.value.clone(), at),
                            });
                        }
                        ExprKind::Update {
                            value: array,
                            assignments,
                        }
                    }
                }
            }
            ExprContextAll::ArrayContext(array) => {
                ExprKind::Array(array.expr_all().iter().map(|e| self.expr(e)).collect())
            }
            ExprContextAll::TupleContext(tuple) => {
                ExprKind::TupleValue(tuple.expr_all().iter().map(|e| self.expr(e)).collect())
            }
            ExprContextAll::RepeatContext(repeat) => ExprKind::Repeat {
                value: Box::new(self.operand(repeat.expr(0), span)),
                count: Box::new(self.operand(repeat.expr(1), span)),
            },
            ExprContextAll::UpdateContext(update) => {
                let keyword = update.keyword.as_deref().map_or(span, token_span);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::SYNTAX_ERROR,
                        "a value cannot be updated with `with`",
                        keyword,
                    )
                    .label("Kind 2 reserves `with` but writes an update otherwise")
                    .help("write `r[x := e]` to change field `x` of `r`, `a[i := e]` for an element of `a`"),
                );
                ExprKind::Error
            }
            ExprContextAll::ModeRefContext(mode) => ExprKind::ModeRef(idents(&mode.IDENT_all())),
            ExprContextAll::AnyContext(any) => self.any(any).unwrap_or(ExprKind::Error),
            ExprContextAll::FieldContext(field) => match field.field.as_deref().and_then(ident) {
                Some(name) => ExprKind::Field {
                    record: Box::new(self.operand(field.expr(), span)),
                    field: name,
                },
                None => ExprKind::Error,
            },
            ExprContextAll::RecordContext(record) => match record.kind.as_deref().and_then(ident) {
                None if record.kind.is_none() => {
                    let brace = span.start;
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::SYNTAX_ERROR,
                            "a record value needs the name of its type",
                            Span::new(brace, brace + 1),
                        )
                        .label("the name of the record type goes before `{`")
                        .help("write `name { x = e; y = e }`, as in Kind 2"),
                    );
                    ExprKind::Error
                }
                Some(name) => ExprKind::Record {
                    name,
                    fields: record
                        .fieldValue_all()
                        .iter()
                        .filter_map(|field| {
                            let name = field.IDENT().and_then(|name| ident(&*name.symbol))?;
                            Some((name, self.operand(field.expr(), span)))
                        })
                        .collect(),
                },
                None => ExprKind::Error,
            },
            ExprContextAll::IteContext(ite) => ExprKind::If {
                condition: Box::new(self.operand(ite.expr(0), span)),
                then_branch: Box::new(self.operand(ite.expr(1), span)),
                else_branch: Box::new(self.operand(ite.expr(2), span)),
                lazy: ite
                    .kind
                    .as_deref()
                    .is_some_and(|kind| kind.get_text() == "when"),
            },
            ExprContextAll::CallContext(call) => match call.callee.as_deref().and_then(ident) {
                Some(callee) => ExprKind::Call {
                    callee,
                    args: call.expr_all().iter().map(|arg| self.expr(arg)).collect(),
                    clock: None,
                },
                None => ExprKind::Error,
            },
            ExprContextAll::ClockedContext(clocked) => {
                match clocked
                    .clockedCall()
                    .and_then(|call| self.clocked_call(&call))
                {
                    Some((callee, clock)) => ExprKind::Call {
                        callee,
                        args: self.call_args(clocked.callArgs()),
                        clock: Some(Box::new(clock)),
                    },
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::CondactContext(condact) => {
                // `condact(c, f(x), d)` or `condact(c, (restart f every r)(x), d)`.
                let activated = condact.activated();
                match activated
                    .as_ref()
                    .and_then(|activated| activated.callee.as_deref().and_then(ident))
                {
                    Some(callee) => {
                        let mut exprs = condact.expr_all().into_iter();
                        let every = exprs.next().map(|every| self.expr(&every));
                        let defaults = exprs.map(|default| self.expr(&default)).collect();
                        let restart = activated
                            .and_then(|activated| activated.expr())
                            .map(|restart| self.expr(&restart));
                        let keyword = token_span(&*condact.start());
                        ExprKind::Call {
                            callee,
                            args: self.call_args(condact.callArgs()),
                            clock: Some(Box::new(ast::CallClock {
                                form: ast::CallForm::Condact,
                                every,
                                restart,
                                defaults: Some(defaults),
                                span: keyword,
                            })),
                        }
                    }
                    None => ExprKind::Error,
                }
            }
            ExprContextAll::MergeContext(merge) => match merge.on.as_deref().and_then(ident) {
                Some(on) => {
                    let cases = merge.mergeCase_all();
                    let cases = if cases.is_empty() {
                        // `merge(c; a; b)`: the case for `true`, then for `false`.
                        merge
                            .expr_all()
                            .iter()
                            .zip([ast::ClockValue::True, ast::ClockValue::False])
                            .map(|(expr, label)| {
                                let expr = self.expr(expr);
                                ast::MergeCase {
                                    label,
                                    label_span: expr.span,
                                    expr,
                                }
                            })
                            .collect()
                    } else {
                        cases
                            .iter()
                            .filter_map(|case| {
                                if let Some(unlabelled) = &case.unlabelled {
                                    let span = ctx_span(&**unlabelled);
                                    self.diagnostics.push(
                                        Diagnostic::error(
                                            codes::SYNTAX_ERROR,
                                            "a case of `merge` needs a label",
                                            Span::new(span.start, span.start),
                                        )
                                        .label("expected a value of the clock and `->`")
                                        .note(
                                            "a case of `merge c (...) (...)` is a value of `c`, \
                                             `->` and an expression",
                                        )
                                        .help(
                                            "write `merge c (true -> a) (false -> b)`, or \
                                             `merge(c; a; b)`",
                                        ),
                                    );
                                    return None;
                                }
                                let token = real_token(case.label.as_deref()?)?;
                                let label = match token.get_text() {
                                    "true" => ast::ClockValue::True,
                                    "false" => ast::ClockValue::False,
                                    _ => ast::ClockValue::Variant(ident(token)?),
                                };
                                Some(ast::MergeCase {
                                    label,
                                    label_span: token_span(token),
                                    expr: self.operand(case.expr(), ctx_span(&**case)),
                                })
                            })
                            .collect()
                    };
                    ExprKind::Merge { on, cases }
                }
                None => ExprKind::Error,
            },
            ExprContextAll::WhenContext(when) => match when.clock().and_then(|c| clock(&c)) {
                Some(clock) => ExprKind::When {
                    expr: Box::new(self.operand(when.expr(), span)),
                    clock,
                },
                None => ExprKind::Error,
            },
            ExprContextAll::Error(_) => ExprKind::Error,
        };
        ast::Expr { kind, span }
    }

    /// `activate f every c initial default d`, or `restart f every r`, with
    /// the callee.
    fn clocked_call(
        &mut self,
        ctx: &ClockedCallContextAll<'_>,
    ) -> Option<(ast::Ident, ast::CallClock)> {
        let span = ctx_span(ctx);
        let every = ctx.every.as_ref().map(|every| self.expr(every));
        let Some(activated) = ctx.activated() else {
            let callee = ident(ctx.callee.as_deref()?)?;
            let clock = ast::CallClock {
                form: ast::CallForm::Restart,
                every: None,
                restart: every,
                defaults: None,
                span,
            };
            return Some((callee, clock));
        };
        let callee = ident(activated.callee.as_deref()?)?;
        // `activate (restart f every r) every c`, or `... restart every r` at
        // the end; Kind 2 has no form with both.
        let inner = activated.expr().map(|restart| self.expr(&restart));
        let outer = ctx.restart.as_ref().map(|restart| self.expr(restart));
        if let (Some(_), Some(outer)) = (&inner, &outer) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    "the node is restarted twice",
                    outer.span,
                )
                .label("a second `restart every`")
                .help("restart the node once, inside the parentheses or at the end"),
            );
        }
        let restart = inner.or(outer);
        // `initial default a, b`, or `initial default (a, b)`, gives one value
        // per output.
        let defaults = ctx.initial.is_some().then(|| {
            let defaults: Vec<ast::Expr> = ctx
                .expr_all()
                .iter()
                .filter(|expr| {
                    !ctx.every
                        .as_ref()
                        .is_some_and(|every| Rc::ptr_eq(every, expr))
                })
                .filter(|expr| {
                    !ctx.restart
                        .as_ref()
                        .is_some_and(|restart| Rc::ptr_eq(restart, expr))
                })
                .map(|expr| self.expr(expr))
                .collect();
            match <[ast::Expr; 1]>::try_from(defaults) {
                Ok(
                    [
                        ast::Expr {
                            kind: ast::ExprKind::Tuple(elements),
                            ..
                        },
                    ],
                ) => elements,
                Ok([single]) => vec![single],
                Err(defaults) => defaults,
            }
        });
        let clock = ast::CallClock {
            form: ast::CallForm::Activate,
            every,
            restart,
            defaults,
            span,
        };
        Some((callee, clock))
    }

    fn call_args(&mut self, ctx: Option<Rc<CallArgsContextAll<'_>>>) -> Vec<ast::Expr> {
        ctx.map(|args| args.expr_all().iter().map(|arg| self.expr(arg)).collect())
            .unwrap_or_default()
    }

    fn unsupported(&mut self, message: &str, span: Span, label: &str, help: &str) {
        self.diagnostics.push(
            Diagnostic::error(codes::UNSUPPORTED, message, span)
                .label(label)
                .help(help),
        );
    }

    /// Kind 2 has no variables on a clock: `x: int when c`.
    fn check_clocked_declarations(&mut self, groups: &[Rc<ParamGroupContextAll<'_>>], what: &str) {
        for group in groups {
            if let Some(clock) = group.clock() {
                self.unsupported(
                    &format!("{what} cannot be on a clock"),
                    ctx_span(&*clock),
                    "Kind 2 3.0.0 does not support clocked variables",
                    "declare the variable on the base clock; `merge` and activated nodes \
                     give values that depend on a clock",
                );
            }
        }
    }

    /// Kind 2 does not chain shifts: `a lsh b lsh c` needs parentheses.
    fn check_shift_chain(&mut self, binary: &BinaryContext<'_>, op: ast::BinaryOp) {
        use ast::BinaryOp::{Lsh, Rsh};
        if !matches!(op, Lsh | Rsh) {
            return;
        }
        for operand in [binary.expr(0), binary.expr(1)].into_iter().flatten() {
            let ExprContextAll::BinaryContext(inner) = &*operand else {
                continue;
            };
            let inner_op = inner.op.as_deref().and_then(real_token);
            if inner_op.is_some_and(|token| matches!(token.get_text(), "lsh" | "rsh")) {
                self.diagnostics.push(
                    Diagnostic::error(codes::SYNTAX_ERROR, "shifts do not chain", ctx_span(inner))
                        .label("a shift inside a shift")
                        .help("add parentheses to say which shift comes first"),
                );
            }
        }
    }

    /// Reports `written` if it is an operator from another language. `lustre`
    /// is how Lustre spells it.
    fn check_operator<T: Token<Data = str> + ?Sized>(&mut self, written: &T, lustre: &str) {
        let text = written.get_text();
        // After a syntax error the operator slot can hold any token, so only
        // the known foreign operators count.
        if !FOREIGN_OPERATORS.contains(&text) {
            return;
        }
        let span = token_span(written);
        // `!x` needs a space after the keyword that replaces `!`.
        let replacement = if lustre == "not" { "not " } else { lustre };
        self.diagnostics.push(
            Diagnostic::error(
                codes::FOREIGN_OPERATOR,
                format!("`{text}` is not a Lustre operator"),
                span,
            )
            .label(format!("Lustre writes `{lustre}`"))
            .suggest(format!("use `{lustre}`"), span, replacement),
        );
    }
}

/// Operators that the grammar accepts only so that they can be reported.
const FOREIGN_OPERATORS: &[&str] = &["==", "!=", ":="];

fn token_span<T: Token + ?Sized>(token: &T) -> Span {
    span_from(token.get_start(), token.get_stop())
}

fn ctx_span<'input, C: ParserRuleContext<'input>>(ctx: &C) -> Span {
    span_from(ctx.start().get_start(), ctx.stop().get_stop())
}

/// `None` for a token the parser made up while recovering from an error.
fn real_token<T: Token + ?Sized>(token: &T) -> Option<&T> {
    (token.get_token_index() >= 0).then_some(token)
}

fn ident<T: Token<Data = str> + ?Sized>(token: &T) -> Option<ast::Ident> {
    let token = real_token(token)?;
    Some(ast::Ident {
        name: token.get_text().to_owned(),
        span: token_span(token),
    })
}

/// The identifiers among `terminals`.
///
/// The generated `IDENT_all()` accessors return every terminal child of a
/// rule, punctuation included, so the token type has to be checked here.
fn idents(terminals: &[Rc<Terminal<'_>>]) -> Vec<ast::Ident> {
    terminals
        .iter()
        .filter(|terminal| terminal.symbol.get_token_type() == TOKEN_IDENT)
        .filter_map(|terminal| ident(&*terminal.symbol))
        .collect()
}

/// The clock of `e when c`.
fn clock(ctx: &ClockContextAll<'_>) -> Option<ast::Clock> {
    let name = ident(ctx.name.as_deref()?)?;
    let value = match (ctx.variant.as_deref(), ctx.negated.as_deref()) {
        (Some(variant), _) => ast::ClockValue::Variant(ident(variant)?),
        (None, Some(_)) => ast::ClockValue::False,
        (None, None) => ast::ClockValue::True,
    };
    Some(ast::Clock {
        name,
        value,
        span: ctx_span(ctx),
    })
}

fn var_decls(
    groups: &[Rc<ParamGroupContextAll<'_>>],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<ast::VarDecl> {
    let mut decls = Vec::new();
    for group in groups {
        // Without a type there is nothing to declare.
        let Some(mut ty) = group.typeName().and_then(|ty| type_name(&ty)) else {
            continue;
        };
        let constant = group.constant.as_deref().and_then(real_token).is_some();
        let names = idents(&group.IDENT_all());
        // `x: int | x > 0`: a refinement type, whose variable is `x`.
        if let Some(predicate) = &group.refinement {
            let predicate = Lowerer { diagnostics }.expr(predicate);
            match names.as_slice() {
                [name] => {
                    let span = ty.span.to(predicate.span);
                    ty = ast::Type {
                        kind: ast::TypeKind::Refinement {
                            variable: name.clone(),
                            base: Box::new(ty),
                            predicate: Box::new(predicate),
                        },
                        span,
                    };
                }
                [first, .., last] => {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::SYNTAX_ERROR,
                            "`x: T | p` refines the type of one variable",
                            first.span.to(last.span),
                        )
                        .label("several variables")
                        .help(
                            "write `subtype { v: T | p }` for a type that several variables share",
                        ),
                    );
                }
                [] => {}
            }
        }
        for name in names {
            decls.push(ast::VarDecl {
                name,
                ty: ty.clone(),
                constant,
            });
        }
    }
    decls
}

fn type_name(ctx: &TypeNameContextAll<'_>) -> Option<ast::Type> {
    // `[int, bool]`: a tuple.
    if real_token(&*ctx.start()).is_some_and(|start| start.get_text() == "[") {
        let elements = ctx
            .typeName_all()
            .iter()
            .map(|element| type_name(element))
            .collect::<Option<Vec<_>>>()?;
        return Some(ast::Type {
            kind: ast::TypeKind::Tuple(elements),
            span: ctx_span(ctx),
        });
    }
    // `T^n`: the element type, and the size.
    if let (Some(element), Some(size)) = (ctx.typeName(0), ctx.arraySize()) {
        let element = type_name(&element)?;
        let size = match (size.INT(), size.IDENT(), size.expr()) {
            (Some(int), _, _) => ast::Expr {
                kind: ast::ExprKind::Int(
                    hex::decimal(real_token(&*int.symbol)?.get_text())
                        .expect("an integer has no exponent"),
                ),
                span: token_span(&*int.symbol),
            },
            (_, Some(name), _) => ast::Expr {
                kind: ast::ExprKind::Name(real_token(&*name.symbol)?.get_text().to_owned()),
                span: token_span(&*name.symbol),
            },
            (_, _, Some(expr)) => {
                // Lowering needs no diagnostics here: the parser reported any.
                let mut ignored = Vec::new();
                Lowerer {
                    diagnostics: &mut ignored,
                }
                .expr(&expr)
            }
            _ => return None,
        };
        return Some(ast::Type {
            kind: ast::TypeKind::Array(Box::new(element), Box::new(size)),
            span: ctx_span(ctx),
        });
    }
    // `subtype { v: T | p }`.
    if let (Some(variable), Some(predicate)) = (ctx.variable.as_deref(), ctx.predicate.as_ref()) {
        let base = ctx.typeName(0)?;
        let base = type_name(&base)?;
        // The parser has reported any syntax error inside.
        let mut ignored = Vec::new();
        let predicate = Lowerer {
            diagnostics: &mut ignored,
        }
        .expr(predicate);
        return Some(ast::Type {
            kind: ast::TypeKind::Refinement {
                variable: ident(variable)?,
                base: Box::new(base),
                predicate: Box::new(predicate),
            },
            span: ctx_span(ctx),
        });
    }
    // `subrange [low, high] of int`.
    if let (Some(low), Some(high)) = (ctx.low.as_ref(), ctx.high.as_ref()) {
        let bound = |bound: &Rc<RangeBoundContextAll<'_>>| {
            let expr = bound.expr()?;
            // The parser has reported any syntax error inside.
            let mut ignored = Vec::new();
            Some(Box::new(
                Lowerer {
                    diagnostics: &mut ignored,
                }
                .expr(&expr),
            ))
        };
        return Some(ast::Type {
            kind: ast::TypeKind::Subrange(bound(low), bound(high)),
            span: ctx_span(ctx),
        });
    }
    let start = ctx.start();
    let token = real_token(&*start)?;
    let kind = match token.get_text() {
        "bool" => ast::TypeKind::Bool,
        "int" => ast::TypeKind::Int,
        "real" => ast::TypeKind::Real,
        name if token.get_token_type() == TOKEN_IDENT => ast::TypeKind::Named(name.to_owned()),
        name => ast::TypeKind::Machine(ast::MachineType::from_name(name)?),
    };
    Some(ast::Type {
        kind,
        span: ctx_span(ctx),
    })
}

/// What may start an item of a contract.
const CONTRACT_ITEMS: &str = "`assume`, `guarantee`, `mode`, `var`, `const` or `import`";

fn contract_item_span(ctx: &ContractItemContextAll<'_>) -> Span {
    match ctx {
        ContractItemContextAll::WeakConditionContext(c) => ctx_span(c),
        ContractItemContextAll::ConditionContext(c) => ctx_span(c),
        ContractItemContextAll::ModeDeclContext(c) => ctx_span(c),
        ContractItemContextAll::GhostConstContext(c) => ctx_span(c),
        ContractItemContextAll::GhostVarContext(c) => ctx_span(c),
        ContractItemContextAll::ImportContractContext(c) => ctx_span(c),
        ContractItemContextAll::AssumptionVarsContext(c) => ctx_span(c),
        ContractItemContextAll::Error(c) => ctx_span(c),
    }
}

fn expr_span(ctx: &ExprContextAll<'_>) -> Span {
    match ctx {
        ExprContextAll::CallContext(c) => ctx_span(c),
        ExprContextAll::ParenContext(c) => ctx_span(c),
        ExprContextAll::BinaryContext(c) => ctx_span(c),
        ExprContextAll::NameContext(c) => ctx_span(c),
        ExprContextAll::UnaryContext(c) => ctx_span(c),
        ExprContextAll::IteContext(c) => ctx_span(c),
        ExprContextAll::IndexContext(c) => ctx_span(c),
        ExprContextAll::FieldContext(c) => ctx_span(c),
        ExprContextAll::RecordContext(c) => ctx_span(c),
        ExprContextAll::ModeRefContext(c) => ctx_span(c),
        ExprContextAll::AnyContext(c) => ctx_span(c),
        ExprContextAll::ArrayContext(c) => ctx_span(c),
        ExprContextAll::TupleContext(c) => ctx_span(c),
        ExprContextAll::RepeatContext(c) => ctx_span(c),
        ExprContextAll::UpdateContext(c) => ctx_span(c),
        ExprContextAll::LiteralContext(c) => ctx_span(c),
        ExprContextAll::ClockedContext(c) => ctx_span(c),
        ExprContextAll::CondactContext(c) => ctx_span(c),
        ExprContextAll::MergeContext(c) => ctx_span(c),
        ExprContextAll::WhenContext(c) => ctx_span(c),
        ExprContextAll::Error(c) => ctx_span(c),
    }
}

/// The operator a token stands for, and how Lustre spells it.
fn unary_op(text: &str) -> Option<(ast::UnaryOp, &'static str)> {
    use ast::UnaryOp::*;
    Some(match text {
        "-" => (Neg, "-"),
        "not" => (Not, "not"),
        // Whether `!` is right depends on the type of its operand; the
        // typechecker tells.
        "!" => (BitNot, "!"),
        "pre" => (Pre, "pre"),
        "int" => (ToInt, "int"),
        "real" => (ToReal, "real"),
        name => (ToMachine(ast::MachineType::from_name(name)?), "conversion"),
    })
}

/// The operator a token stands for, and how Lustre spells it.
fn binary_op(text: &str) -> Option<(ast::BinaryOp, &'static str)> {
    use ast::BinaryOp::*;
    Some(match text {
        "*" => (Mul, "*"),
        "/" => (Div, "/"),
        "div" => (IntDiv, "div"),
        "mod" => (Mod, "mod"),
        "+" => (Add, "+"),
        "-" => (Sub, "-"),
        "=" | "==" => (Eq, "="),
        "<>" | "!=" => (Ne, "<>"),
        "<" => (Lt, "<"),
        "<=" => (Le, "<="),
        ">" => (Gt, ">"),
        ">=" => (Ge, ">="),
        "and" => (And, "and"),
        "or" => (Or, "or"),
        // Whether they are right depends on the type of their operands; the
        // typechecker tells.
        "&&" => (BitAnd, "&&"),
        "||" => (BitOr, "||"),
        // With any space between the two words.
        text if text.starts_with("and") && text.ends_with("then") => (AndThen, "and then"),
        text if text.starts_with("or") && text.ends_with("else") => (OrElse, "or else"),
        "xor" => (Xor, "xor"),
        "=>" => (Implies, "=>"),
        "==>" => (LazyImplies, "==>"),
        "->" => (Arrow, "->"),
        "fby" => (Fby, "fby"),
        "lsh" => (Lsh, "lsh"),
        "rsh" => (Rsh, "rsh"),
        _ => return None,
    })
}

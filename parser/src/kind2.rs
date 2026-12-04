//! The `kind2` dialect: runs the generated parser and lowers its parse tree to
//! the AST. All contact with ANTLR types stays inside this module.

use std::cell::RefCell;
use std::rc::Rc;

use antlr4rust::InputStream;
use antlr4rust::common_token_stream::CommonTokenStream;
use antlr4rust::error_listener::ErrorListener;
use antlr4rust::errors::ANTLRError;
use antlr4rust::parser::Parser as _;
use antlr4rust::parser_rule_context::ParserRuleContext;
use antlr4rust::recognizer::Recognizer;
use antlr4rust::token::Token;
use antlr4rust::token_factory::TokenFactory;

use crate::ast;
use crate::generated::kind2lexer::Kind2Lexer;
use crate::generated::kind2parser::*;
use crate::generated::kind2parser::{
    Kind2_BOOL as TOKEN_BOOL, Kind2_IDENT as TOKEN_IDENT, Kind2_INT as TOKEN_INT,
    Kind2_REAL as TOKEN_REAL,
};
use crate::{Diagnostic, Parsed, Span};

pub(crate) fn parse(source: &str) -> Parsed {
    let errors = Collector::default();

    let mut lexer = Kind2Lexer::new(InputStream::new(source));
    lexer.remove_error_listeners();
    lexer.add_error_listener(Box::new(errors.clone()));

    let mut parser = Kind2Parser::new(CommonTokenStream::new(lexer));
    parser.remove_error_listeners();
    parser.add_error_listener(Box::new(errors.clone()));

    let tree = parser.program();
    let mut diagnostics: Vec<Diagnostic> = errors
        .0
        .borrow()
        .iter()
        .map(|raw| raw.resolve(source))
        .collect();
    diagnostics.sort_by_key(|d| d.span.start);

    let program = match tree {
        Ok(tree) => lower_program(&tree),
        Err(error) => {
            // The default error strategy recovers, so this is not expected.
            // Never return an empty program without saying why.
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::error(
                    format!("the parser gave up: {error:?}"),
                    Span::new(0, 0),
                ));
            }
            ast::Program { nodes: Vec::new() }
        }
    };

    Parsed {
        program,
        diagnostics,
    }
}

/// A syntax error as ANTLR reports it, before it is mapped onto the source.
struct RawError {
    /// Inclusive byte range of the offending token. Lexer errors have none.
    token: Option<(isize, isize)>,
    /// One-based.
    line: isize,
    /// Zero-based, in characters.
    column: isize,
    message: String,
}

impl RawError {
    fn resolve(&self, source: &str) -> Diagnostic {
        let span = match self.token {
            Some((start, stop)) if start >= 0 => clamp(span_from(start, stop), source),
            _ => {
                let start = offset_of(source, self.line, self.column);
                let width = source[start..].chars().next().map_or(0, char::len_utf8);
                Span::new(start, start + width)
            }
        };
        Diagnostic::error(self.message.clone(), span)
    }
}

/// Collects syntax errors from the lexer and the parser.
#[derive(Clone, Default)]
struct Collector(Rc<RefCell<Vec<RawError>>>);

impl<'a, T: Recognizer<'a>> ErrorListener<'a, T> for Collector {
    fn syntax_error(
        &self,
        _recognizer: &T,
        offending_symbol: Option<&<T::TF as TokenFactory<'a>>::Inner>,
        line: isize,
        column: isize,
        msg: &str,
        _error: Option<&ANTLRError>,
    ) {
        self.0.borrow_mut().push(RawError {
            token: offending_symbol.map(|t| (t.get_start(), t.get_stop())),
            line,
            column,
            message: msg.to_owned(),
        });
    }
}

/// Byte offset of a one-based line and a zero-based character column.
fn offset_of(source: &str, line: isize, column: isize) -> usize {
    let line_start = source
        .split_inclusive('\n')
        .take(usize::try_from(line - 1).unwrap_or(0))
        .map(str::len)
        .sum::<usize>()
        .min(source.len());
    let in_line = source[line_start..]
        .char_indices()
        .nth(usize::try_from(column).unwrap_or(0))
        .map_or(source.len() - line_start, |(i, _)| i);
    line_start + in_line
}

/// Span of an inclusive ANTLR byte range. A stop before the start (the EOF
/// token, or a rule that matched nothing) gives an empty span.
fn span_from(start: isize, stop: isize) -> Span {
    let start = usize::try_from(start).unwrap_or(0);
    let end = usize::try_from(stop + 1).unwrap_or(0).max(start);
    Span::new(start, end)
}

fn clamp(span: Span, source: &str) -> Span {
    let end = span.end.min(source.len());
    Span::new(span.start.min(end), end)
}

fn token_span<T: Token + ?Sized>(token: &T) -> Span {
    span_from(token.get_start(), token.get_stop())
}

fn ctx_span<'input, C: ParserRuleContext<'input>>(ctx: &C) -> Span {
    span_from(ctx.start().get_start(), ctx.stop().get_stop())
}

/// `None` for a token the parser made up while recovering from an error.
fn ident<T: Token<Data = str> + ?Sized>(token: &T) -> Option<ast::Ident> {
    if token.get_token_index() < 0 {
        return None;
    }
    Some(ast::Ident {
        name: token.get_text().to_owned(),
        span: token_span(token),
    })
}

type Terminal<'input> = antlr4rust::tree::TerminalNode<'input, Kind2ParserContextType>;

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

fn lower_program(ctx: &ProgramContextAll<'_>) -> ast::Program {
    let nodes = ctx
        .declaration_all()
        .iter()
        .filter_map(|declaration| declaration.nodeDecl())
        .filter_map(|node| lower_node(&node))
        .collect();
    ast::Program { nodes }
}

fn lower_node(ctx: &NodeDeclContextAll<'_>) -> Option<ast::Node> {
    let params = |list: &Option<Rc<ParamListContextAll<'_>>>| {
        list.as_ref()
            .map(|list| lower_groups(&list.paramGroup_all()))
            .unwrap_or_default()
    };
    Some(ast::Node {
        name: ident(ctx.name.as_deref()?)?,
        inputs: params(&ctx.inputs),
        outputs: params(&ctx.outputs),
        locals: ctx
            .localDecls()
            .map(|locals| lower_groups(&locals.paramGroup_all()))
            .unwrap_or_default(),
        body: ctx
            .bodyItem_all()
            .iter()
            .filter_map(|item| lower_item(item))
            .collect(),
        span: ctx_span(ctx),
    })
}

fn lower_groups(groups: &[Rc<ParamGroupContextAll<'_>>]) -> Vec<ast::VarDecl> {
    let mut decls = Vec::new();
    for group in groups {
        // Without a type there is nothing to declare; the parser has already
        // reported the error.
        let Some(ty) = group.typeName().and_then(|ty| lower_type(&ty)) else {
            continue;
        };
        for name in idents(&group.IDENT_all()) {
            decls.push(ast::VarDecl {
                name,
                ty: ty.clone(),
            });
        }
    }
    decls
}

fn lower_type(ctx: &TypeNameContextAll<'_>) -> Option<ast::Type> {
    let kind = match ctx.start().get_text() {
        "bool" => ast::TypeKind::Bool,
        "int" => ast::TypeKind::Int,
        "real" => ast::TypeKind::Real,
        _ => return None,
    };
    Some(ast::Type {
        kind,
        span: ctx_span(ctx),
    })
}

fn lower_item(ctx: &BodyItemContextAll<'_>) -> Option<ast::Item> {
    if let Some(equation) = ctx.equation() {
        let span = ctx_span(&*equation);
        let lhs = idents(&equation.lhs()?.IDENT_all());
        let rhs = lower_operand(equation.expr(), span);
        return Some(ast::Item::Equation(ast::Equation { lhs, rhs, span }));
    }
    let property = ctx.property()?;
    let span = ctx_span(&*property);
    let expr = lower_operand(property.expr(), span);
    Some(ast::Item::Property(ast::Property { expr, span }))
}

/// Lowers a sub-expression that the grammar requires. If the parser could not
/// produce it, the result is an error expression located at `parent`.
fn lower_operand(ctx: Option<Rc<ExprContextAll<'_>>>, parent: Span) -> ast::Expr {
    match ctx {
        Some(ctx) => lower_expr(&ctx),
        None => ast::Expr {
            kind: ast::ExprKind::Error,
            span: parent,
        },
    }
}

fn lower_expr(ctx: &ExprContextAll<'_>) -> ast::Expr {
    use ast::ExprKind;

    let span = expr_span(ctx);
    let boxed = |operand: Option<Rc<ExprContextAll<'_>>>| Box::new(lower_operand(operand, span));

    let kind = match ctx {
        ExprContextAll::ParenContext(paren) => return lower_operand(paren.expr(), span),
        ExprContextAll::LiteralContext(literal) => match literal.value.as_deref() {
            Some(token) => match token.get_token_type() {
                TOKEN_BOOL => ExprKind::Bool(token.get_text() == "true"),
                TOKEN_INT => ExprKind::Int(token.get_text().to_owned()),
                TOKEN_REAL => ExprKind::Real(token.get_text().to_owned()),
                _ => ExprKind::Error,
            },
            None => ExprKind::Error,
        },
        ExprContextAll::NameContext(name) => match name.IDENT() {
            Some(token) => ExprKind::Name(token.symbol.get_text().to_owned()),
            None => ExprKind::Error,
        },
        ExprContextAll::UnaryContext(unary) => {
            match unary.op.as_deref().and_then(|t| unary_op(t.get_text())) {
                Some(op) => ExprKind::Unary {
                    op,
                    operand: boxed(unary.expr()),
                },
                None => ExprKind::Error,
            }
        }
        ExprContextAll::BinaryContext(binary) => {
            match binary.op.as_deref().and_then(|t| binary_op(t.get_text())) {
                Some(op) => ExprKind::Binary {
                    op,
                    lhs: boxed(binary.expr(0)),
                    rhs: boxed(binary.expr(1)),
                },
                None => ExprKind::Error,
            }
        }
        ExprContextAll::IteContext(ite) => ExprKind::If {
            condition: boxed(ite.expr(0)),
            then_branch: boxed(ite.expr(1)),
            else_branch: boxed(ite.expr(2)),
        },
        ExprContextAll::CallContext(call) => match call.callee.as_deref().and_then(ident) {
            Some(callee) => ExprKind::Call {
                callee,
                args: call.expr_all().iter().map(|arg| lower_expr(arg)).collect(),
            },
            None => ExprKind::Error,
        },
        ExprContextAll::Error(_) => ExprKind::Error,
    };
    ast::Expr { kind, span }
}

fn expr_span(ctx: &ExprContextAll<'_>) -> Span {
    match ctx {
        ExprContextAll::CallContext(c) => ctx_span(c),
        ExprContextAll::ParenContext(c) => ctx_span(c),
        ExprContextAll::BinaryContext(c) => ctx_span(c),
        ExprContextAll::NameContext(c) => ctx_span(c),
        ExprContextAll::UnaryContext(c) => ctx_span(c),
        ExprContextAll::IteContext(c) => ctx_span(c),
        ExprContextAll::LiteralContext(c) => ctx_span(c),
        ExprContextAll::Error(c) => ctx_span(c),
    }
}

fn unary_op(text: &str) -> Option<ast::UnaryOp> {
    Some(match text {
        "-" => ast::UnaryOp::Neg,
        "not" => ast::UnaryOp::Not,
        "pre" => ast::UnaryOp::Pre,
        _ => return None,
    })
}

fn binary_op(text: &str) -> Option<ast::BinaryOp> {
    use ast::BinaryOp::*;
    Some(match text {
        "*" => Mul,
        "/" => Div,
        "div" => IntDiv,
        "mod" => Mod,
        "+" => Add,
        "-" => Sub,
        "=" => Eq,
        "<>" => Ne,
        "<" => Lt,
        "<=" => Le,
        ">" => Gt,
        ">=" => Ge,
        "and" => And,
        "or" => Or,
        "xor" => Xor,
        "=>" => Implies,
        "->" => Arrow,
        _ => return None,
    })
}

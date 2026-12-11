//! The `kind2` dialect: runs the generated parser and lowers its parse tree to
//! the AST. All contact with ANTLR types stays inside this module.

mod blocks;
mod errors;
mod hex;
mod lower;
mod strategy;

use antlr4rust::InputStream;
use antlr4rust::common_token_stream::CommonTokenStream;
use antlr4rust::parser::Parser as _;

use crate::generated::kind2lexer::Kind2Lexer;
use crate::generated::kind2parser::Kind2Parser;
use crate::{Diagnostic, Parsed, Span, ast, codes};

pub(crate) fn parse(source: &str) -> Parsed {
    let collector = errors::Collector::default();

    let mut lexer = Kind2Lexer::new(InputStream::new(source));
    lexer.remove_error_listeners();
    lexer.add_error_listener(Box::new(collector.for_lexer()));

    let strategy = strategy::Strategy::new(collector.clone());
    let mut parser = Kind2Parser::with_strategy(CommonTokenStream::new(lexer), Box::new(strategy));
    // The strategy records the errors itself, so no listener is needed.
    parser.remove_error_listeners();

    let tree = parser.program();
    let mut diagnostics = collector.into_diagnostics(source);
    diagnostics.extend(errors::ignored_contracts(source));

    let program = match tree {
        Ok(tree) => lower::program(&tree, &mut diagnostics),
        Err(error) => {
            // The default error strategy recovers, so this is not expected.
            // Never return an empty program without saying why.
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("the parser gave up: {error:?}"),
                    Span::new(0, 0),
                ));
            }
            ast::Program {
                declarations: Vec::new(),
                constraints: Vec::new(),
            }
        }
    };

    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    Parsed {
        program,
        diagnostics,
    }
}

/// Span of an inclusive ANTLR byte range. A stop before the start (the EOF
/// token, or a rule that matched nothing) gives an empty span.
fn span_from(start: isize, stop: isize) -> Span {
    let start = usize::try_from(start).unwrap_or(0);
    let end = usize::try_from(stop + 1).unwrap_or(0).max(start);
    Span::new(start, end)
}

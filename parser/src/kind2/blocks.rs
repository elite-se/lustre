//! Kind 2's blocks of equations, turned into one equation per variable, as
//! Kind 2 does it (`lustreDesugarIfBlocks.ml`, `lustreDesugarFrameBlocks.ml`).
//!
//! `if c then y = a; else y = b; fi` becomes `y = if c then a else b`, and a
//! `when` block a lazy `if`. Outside a frame, every variable that a block
//! defines must be defined in every branch. Inside `frame (y) y = i; let ...
//! tel`, a branch that leaves `y` undefined gives `i -> pre y`, or `pre y`
//! without an initialization, so that `y` keeps its value; a variable of the
//! header that the body does not define is `i -> pre y`, or `pre y`.

use std::collections::HashMap;

use crate::{Diagnostic, Span, ast, codes};

/// A body item as the lowering code finds it, before the blocks are turned
/// into equations.
pub(super) enum BodyItem {
    Item(ast::Item),
    /// `--%MAIN;`, which the node records; only its place is checked here.
    Main(Span),
    Block(Block),
    Frame(Frame),
}

/// `if` (with `elsif`, an `if` in the `else` branch), `when`, or `cond` (a
/// `when` in the `else` branch of another).
pub(super) struct Block {
    pub condition: ast::Expr,
    pub then_items: Vec<BodyItem>,
    pub else_items: Vec<BodyItem>,
    /// `when` and `cond`: a lazy `if`.
    pub lazy: bool,
    pub span: Span,
}

pub(super) struct Frame {
    pub variables: Vec<ast::Ident>,
    pub initial: Vec<ast::Equation>,
    pub body: Vec<BodyItem>,
    /// The word `frame`, where Kind 2 reports what the frame generates.
    pub keyword: Span,
}

/// Where a body item stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    If,
    When,
    Frame,
}

impl Place {
    fn name(self) -> &'static str {
        match self {
            Place::If => "an `if` block",
            Place::When => "a `when` block",
            Place::Frame => "a frame block",
        }
    }
}

/// How a variable is defined in a block: by the value of each branch.
#[derive(Clone)]
enum Tree {
    /// `None`: the branch leaves the variable undefined.
    Leaf(Option<ast::Expr>),
    Node {
        condition: ast::Expr,
        then_tree: Box<Tree>,
        else_tree: Box<Tree>,
        lazy: bool,
        span: Span,
    },
}

impl Tree {
    /// Whether a branch of an `if` leaves the variable undefined; those of a
    /// `when` are reported where the block is read.
    fn has_undefined(&self) -> bool {
        match self {
            Tree::Leaf(_) => false,
            Tree::Node {
                then_tree,
                else_tree,
                lazy,
                ..
            } => [then_tree, else_tree]
                .into_iter()
                .any(|tree| match &**tree {
                    Tree::Leaf(value) => value.is_none() && !lazy,
                    tree => tree.has_undefined(),
                }),
        }
    }

    /// The expression, with `fill` for each undefined branch.
    fn to_expr(&self, fill: &ast::Expr) -> ast::Expr {
        match self {
            Tree::Leaf(Some(value)) => value.clone(),
            Tree::Leaf(None) => fill.clone(),
            Tree::Node {
                condition,
                then_tree,
                else_tree,
                lazy,
                span,
            } => ast::Expr {
                kind: ast::ExprKind::If {
                    condition: Box::new(condition.clone()),
                    then_branch: Box::new(then_tree.to_expr(fill)),
                    else_branch: Box::new(else_tree.to_expr(fill)),
                    lazy: *lazy,
                },
                span: *span,
            },
        }
    }

    /// Every value, to change.
    fn values_mut(&mut self, visit: &mut impl FnMut(&mut ast::Expr)) {
        match self {
            Tree::Leaf(Some(value)) => visit(value),
            Tree::Leaf(None) => {}
            Tree::Node {
                then_tree,
                else_tree,
                ..
            } => {
                then_tree.values_mut(visit);
                else_tree.values_mut(visit);
            }
        }
    }
}

/// One variable's definition in a list of items.
struct Definition {
    /// The variable where it is first defined.
    name: ast::Ident,
    /// `a[i][j] = ...`: the index variables.
    indices: Vec<ast::Ident>,
    tree: Tree,
    /// The equation that first defines it.
    span: Span,
}

pub(super) struct Desugar<'a> {
    pub diagnostics: &'a mut Vec<Diagnostic>,
    /// The type of each input, output and local variable of the node.
    pub declared: HashMap<String, ast::Type>,
    pub function: bool,
    /// The local variables made for calls with several outputs.
    pub new_locals: Vec<ast::VarDecl>,
    /// Equations that a block needs outside itself.
    hoisted: Vec<ast::Item>,
    fresh: usize,
}

impl<'a> Desugar<'a> {
    pub fn new(
        diagnostics: &'a mut Vec<Diagnostic>,
        declared: HashMap<String, ast::Type>,
        function: bool,
    ) -> Self {
        Desugar {
            diagnostics,
            declared,
            function,
            new_locals: Vec::new(),
            hoisted: Vec::new(),
            fresh: 0,
        }
    }

    /// The body of a node, each block turned into equations.
    pub fn body(&mut self, items: Vec<BodyItem>) -> Vec<ast::Item> {
        let mut out = Vec::new();
        for item in items {
            match item {
                BodyItem::Item(item) => out.push(item),
                BodyItem::Main(_) => {}
                BodyItem::Block(block) => {
                    let place = if block.lazy { Place::When } else { Place::If };
                    let span = block.span;
                    let mut definitions = Vec::new();
                    self.define_block(block, place, &mut definitions, &mut out);
                    for definition in definitions {
                        out.push(self.equation(definition, None, span));
                    }
                }
                BodyItem::Frame(frame) => {
                    if self.function {
                        self.push(
                            block_error(
                                "a function has no frame block",
                                frame.keyword,
                                "in a function",
                            )
                            .help("make it a node, which may keep values from step to step"),
                        );
                    }
                    // Still read, so that its variables are defined.
                    let failed = self.function;
                    self.frame(frame, &mut out, failed);
                }
            }
            out.append(&mut self.hoisted);
        }
        out
    }

    /// The equations of a frame. After an error, `failed`, no warnings.
    fn frame(&mut self, frame: Frame, out: &mut Vec<ast::Item>, failed: bool) {
        let Frame {
            variables,
            initial,
            body,
            keyword,
        } = frame;
        let errors = self.errors();
        let in_header = |name: &ast::Ident| variables.iter().any(|v| v.name == name.name);
        // What the frame generates for a variable stands at its name in the
        // header: each expression has a place of its own, which the later
        // passes key their facts by.
        let at = |name: &ast::Ident| {
            variables
                .iter()
                .find(|v| v.name == name.name)
                .map_or(name.span, |v| v.span)
        };
        // `y = 0; z = 1;`: one value each, with no state.
        let mut initial_values: Vec<(ast::Ident, Vec<ast::Ident>, ast::Expr)> = Vec::new();
        for equation in initial {
            if let Some(stateful) = state_in(&equation.rhs) {
                self.push(
                    block_error(
                        "the initialization of a frame has no state",
                        stateful.0,
                        &format!("{} in an initialization", stateful.1),
                    )
                    .note("as in Kind 2, it gives the value before the first step"),
                );
            }
            for definition in self.definitions_of(equation) {
                if !in_header(&definition.name) {
                    self.not_in_header(&definition.name, keyword, "initialized");
                }
                if let Tree::Leaf(Some(value)) = definition.tree {
                    initial_values.push((definition.name, definition.indices, value));
                }
            }
        }

        let mut definitions = Vec::new();
        self.define(body, Place::Frame, &mut definitions, out);
        for definition in &definitions {
            if !in_header(&definition.name) {
                self.not_in_header(&definition.name, keyword, "defined");
            }
        }

        let initial_of = |name: &str| {
            initial_values
                .iter()
                .find(|(initial, _, _)| initial.name == name)
        };
        let mut generated: Vec<(ast::Ident, ast::Equation)> = Vec::new();
        // The variables that the body defines: what an undefined branch is.
        for mut definition in definitions {
            let name = definition.name.clone();
            // An array defined whole and initialized by element is defined by
            // element too.
            if let Some((_, initial_indices, _)) = initial_of(&name.name)
                && definition.indices.is_empty()
                && !initial_indices.is_empty()
            {
                let to = initial_indices.clone();
                definition
                    .tree
                    .values_mut(&mut |value| *value = reindexed(value, &[], &to));
                definition.indices = to;
            }
            let place = at(&name);
            // Not in the header: reported, and no value to keep.
            let fill = match initial_of(&name.name) {
                _ if !in_header(&name) => ast::Expr {
                    kind: ast::ExprKind::Error,
                    span: place,
                },
                Some((_, initial_indices, value)) => {
                    let value = reindexed(value, initial_indices, &definition.indices);
                    arrow(value, pre_of(&name, &definition.indices, place), place)
                }
                None => pre_of(&name, &definition.indices, place),
            };
            let equation = self.equation(definition, Some(&fill), keyword);
            if let ast::Item::Equation(equation) = equation {
                generated.push((name, equation));
            }
        }
        // An initialized variable that the body does not define keeps it.
        for (name, indices, value) in &initial_values {
            if generated
                .iter()
                .any(|(defined, _)| defined.name == name.name)
            {
                continue;
            }
            let place = at(name);
            let rhs = arrow(value.clone(), pre_of(name, indices, place), place);
            generated.push((
                name.clone(),
                ast::Equation {
                    lhs: vec![name.clone()],
                    indices: indices.clone(),
                    rhs,
                    span: place,
                },
            ));
        }
        // A variable with neither keeps whatever it had: nothing, at first.
        for variable in &variables {
            if generated
                .iter()
                .any(|(defined, _)| defined.name == variable.name)
            {
                continue;
            }
            generated.push((
                variable.clone(),
                ast::Equation {
                    lhs: vec![variable.clone()],
                    indices: Vec::new(),
                    rhs: pre_of(variable, &[], variable.span),
                    span: variable.span,
                },
            ));
        }

        let failed = failed || self.errors() > errors;
        for (name, equation) in generated {
            if !failed && !equation.rhs.unguarded_pres().is_empty() {
                self.diagnostics.push(
                    Diagnostic::warning(
                        codes::UNINITIALIZED_FRAME_VARIABLE,
                        format!(
                            "frame variable `{}` may have no value in the first step",
                            name.name
                        ),
                        keyword,
                    )
                    .label(format!("`{}` reads a `pre` that no `->` guards", name.name))
                    .help(format!(
                        "give `{}` an initialization after `frame (...)`, such as `{} = 0;`, \
                         and guard its `pre`s with `->`",
                        name.name, name.name
                    )),
                );
            }
            out.push(ast::Item::Equation(equation));
        }
    }

    /// The equation of a defined variable; `fill` for its undefined branches,
    /// which are an error outside a frame.
    fn equation(
        &mut self,
        definition: Definition,
        fill: Option<&ast::Expr>,
        block: Span,
    ) -> ast::Item {
        let error = ast::Expr {
            kind: ast::ExprKind::Error,
            span: block,
        };
        if fill.is_none() && definition.tree.has_undefined() {
            self.push(
                block_error(
                    &format!(
                        "`{}` must be defined in every branch, also an implicit `else`",
                        definition.name.name
                    ),
                    definition.name.span,
                    "defined in some branches only",
                )
                .secondary(block, "in this block")
                .note("as in Kind 2, outside a frame block a variable has no value to keep")
                .help(format!(
                    "define `{}` in every branch, or put the block in `frame ({}) ... let ... tel`",
                    definition.name.name, definition.name.name
                )),
            );
        }
        ast::Item::Equation(ast::Equation {
            lhs: vec![definition.name],
            indices: definition.indices,
            rhs: definition.tree.to_expr(fill.unwrap_or(&error)),
            span: definition.span,
        })
    }

    /// The definitions that `items` make, in the order of first definition.
    /// Items that are no definitions are reported, or kept in `out`.
    fn define(
        &mut self,
        items: Vec<BodyItem>,
        place: Place,
        definitions: &mut Vec<Definition>,
        out: &mut Vec<ast::Item>,
    ) {
        for item in items {
            match item {
                BodyItem::Item(ast::Item::Equation(equation)) => {
                    for definition in self.definitions_of(equation) {
                        self.add(definition, definitions, out);
                    }
                }
                BodyItem::Item(ast::Item::Assert(assert)) => {
                    self.misplaced("an assertion", assert.span, place);
                }
                BodyItem::Item(ast::Item::Property(property)) => {
                    self.misplaced("a property", property.span, place);
                }
                BodyItem::Main(span) => self.misplaced("`--%MAIN`", span, place),
                // Reported; its body is still read as part of the branch, so
                // that its variables are defined.
                BodyItem::Frame(frame) => {
                    self.misplaced("a frame block", frame.keyword, place);
                    self.define(frame.body, place, definitions, out);
                }
                BodyItem::Block(block) => {
                    let inner = if block.lazy { Place::When } else { Place::If };
                    match (place, inner) {
                        (Place::If, Place::When) => {
                            self.misplaced("a `when` block", block.span, place);
                        }
                        (Place::When, Place::If) => {
                            self.misplaced("an `if` block", block.span, place);
                        }
                        _ => {}
                    }
                    let mut inside = Vec::new();
                    self.define_block(block, inner, &mut inside, out);
                    for definition in inside {
                        self.add(definition, definitions, out);
                    }
                }
            }
        }
    }

    /// The definitions of one block: each variable's tree of branches.
    fn define_block(
        &mut self,
        block: Block,
        place: Place,
        definitions: &mut Vec<Definition>,
        out: &mut Vec<ast::Item>,
    ) {
        let Block {
            condition,
            then_items,
            else_items,
            lazy,
            span,
        } = block;
        let mut then_definitions = Vec::new();
        self.define(then_items, place, &mut then_definitions, out);
        let mut else_definitions = Vec::new();
        self.define(else_items, place, &mut else_definitions, out);

        let mut names: Vec<String> = then_definitions
            .iter()
            .chain(&else_definitions)
            .map(|definition| definition.name.name.clone())
            .collect();
        names.dedup();
        let mut seen = Vec::new();
        for name in names {
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let take = |definitions: &mut Vec<Definition>| {
                definitions
                    .iter()
                    .position(|definition| definition.name.name == name)
                    .map(|index| definitions.remove(index))
            };
            let then_definition = take(&mut then_definitions);
            let else_definition = take(&mut else_definitions);
            if lazy {
                for (branch, definition) in [("then", &then_definition), ("else", &else_definition)]
                {
                    if definition.is_none() {
                        let defined = then_definition
                            .as_ref()
                            .or(else_definition.as_ref())
                            .expect("one of them");
                        let span = defined.name.span;
                        self.push(block_error(
                            &format!("`{name}` must be defined in every branch of a `when` block"),
                            span,
                            &format!("not defined in the `{branch}` branch"),
                        )
                        .secondary(block_span(span, condition.span), "this block")
                        .note("as in Kind 2, a `when` block defines its variables in every branch, also in a frame"));
                    }
                }
            }
            let first = then_definition
                .as_ref()
                .or(else_definition.as_ref())
                .expect("a name of one of them");
            let (first_name, first_span) = (first.name.clone(), first.span);
            // Element by element where a branch defines it so.
            let indices = [&then_definition, &else_definition]
                .into_iter()
                .flatten()
                .map(|definition| definition.indices.clone())
                .find(|indices| !indices.is_empty())
                .unwrap_or_default();
            // The branches of an array may name their indices differently, or
            // define it whole: bring each to the indices of the first.
            let branch = |definition: Option<Definition>| match definition {
                None => Tree::Leaf(None),
                Some(mut definition) => {
                    let from = definition.indices.clone();
                    definition.tree.values_mut(&mut |value| {
                        *value = reindexed(value, &from, &indices);
                    });
                    definition.tree
                }
            };
            // From the block to the variable: a place of its own for each
            // variable's `if`.
            let tree = Tree::Node {
                condition: condition.clone(),
                then_tree: Box::new(branch(then_definition)),
                else_tree: Box::new(branch(else_definition)),
                lazy,
                span: Span::new(span.start, first_name.span.end.max(span.start)),
            };
            definitions.push(Definition {
                name: first_name,
                indices,
                tree,
                span: first_span,
            });
        }
    }

    /// Adds a definition; a second one of a variable stays an equation of its
    /// own, which the typechecker reports.
    fn add(
        &mut self,
        definition: Definition,
        definitions: &mut Vec<Definition>,
        out: &mut Vec<ast::Item>,
    ) {
        if definitions
            .iter()
            .any(|existing| existing.name.name == definition.name.name)
        {
            let span = definition.span;
            let item = self.equation(definition, None, span);
            out.push(item);
        } else {
            definitions.push(definition);
        }
    }

    /// One definition per variable of an equation. `y, z = (a, b)` is two;
    /// `y, z = f(x)` takes the outputs of the call from new local variables,
    /// whose equation stands outside the block.
    fn definitions_of(&mut self, equation: ast::Equation) -> Vec<Definition> {
        let ast::Equation {
            lhs,
            indices,
            rhs,
            span,
        } = equation;
        if let [name] = lhs.as_slice() {
            return vec![Definition {
                name: name.clone(),
                indices,
                tree: Tree::Leaf(Some(rhs)),
                span,
            }];
        }
        if let ast::ExprKind::Tuple(elements) = &rhs.kind
            && elements.len() == lhs.len()
        {
            return lhs
                .into_iter()
                .zip(elements.clone())
                .map(|(name, value)| Definition {
                    name,
                    indices: Vec::new(),
                    tree: Tree::Leaf(Some(value)),
                    span,
                })
                .collect();
        }
        self.fresh += 1;
        let mut fresh = Vec::new();
        for name in &lhs {
            let local = ast::Ident {
                name: format!("{}~{}", name.name, self.fresh),
                span: name.span,
            };
            if let Some(ty) = self.declared.get(&name.name) {
                self.new_locals.push(ast::VarDecl {
                    name: local.clone(),
                    ty: ty.clone(),
                    constant: false,
                });
            }
            fresh.push(local);
        }
        self.hoisted.push(ast::Item::Equation(ast::Equation {
            lhs: fresh.clone(),
            indices: Vec::new(),
            rhs,
            span,
        }));
        lhs.into_iter()
            .zip(fresh)
            .map(|(name, local)| Definition {
                name,
                indices: Vec::new(),
                tree: Tree::Leaf(Some(ast::Expr {
                    kind: ast::ExprKind::Name(local.name),
                    span: local.span,
                })),
                span,
            })
            .collect()
    }

    fn misplaced(&mut self, what: &str, span: Span, place: Place) {
        self.push(
            block_error(
                &format!("{what} cannot be in {}", place.name()),
                span,
                &format!("in {}", place.name()),
            )
            .help(if place == Place::Frame {
                "move it after the frame block's `tel`"
            } else {
                "move it out of the block"
            }),
        );
    }

    fn not_in_header(&mut self, name: &ast::Ident, keyword: Span, how: &str) {
        self.push(
            block_error(
                &format!(
                    "`{}` is {how} in the frame, but not in its header",
                    name.name
                ),
                name.span,
                &format!("{how} here"),
            )
            .secondary(keyword, "this frame")
            .help(format!(
                "add `{}` to `frame (...)`, or define it outside the frame",
                name.name
            )),
        );
    }

    fn errors(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == crate::Severity::Error)
            .count()
    }

    fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }
}

fn block_error(message: &str, span: Span, label: &str) -> Diagnostic {
    Diagnostic::error(codes::BLOCK, message, span).label(label)
}

/// A span for a block in a message: from its condition to a definition.
fn block_span(a: Span, b: Span) -> Span {
    a.to(b)
}

/// The first `pre`, `->` or `fby` in `expr`, with its name.
fn state_in(expr: &ast::Expr) -> Option<(Span, &'static str)> {
    let mut found = None;
    expr.walk(&mut |expr| {
        if found.is_some() {
            return;
        }
        found = match &expr.kind {
            ast::ExprKind::Unary {
                op: ast::UnaryOp::Pre,
                op_span,
                ..
            } => Some((*op_span, "`pre`")),
            ast::ExprKind::Binary {
                op: ast::BinaryOp::Arrow,
                op_span,
                ..
            } => Some((*op_span, "`->`")),
            ast::ExprKind::Binary {
                op: ast::BinaryOp::Fby,
                op_span,
                ..
            } => Some((*op_span, "`fby`")),
            _ => None,
        };
    });
    found
}

/// `pre y`, or `(pre a)[i][j]` for an array defined by element.
fn pre_of(name: &ast::Ident, indices: &[ast::Ident], span: Span) -> ast::Expr {
    let pre = ast::Expr {
        kind: ast::ExprKind::Unary {
            op: ast::UnaryOp::Pre,
            op_span: span,
            operand: Box::new(ast::Expr {
                kind: ast::ExprKind::Name(name.name.clone()),
                span,
            }),
        },
        span,
    };
    indexed(pre, indices, span)
}

fn arrow(first: ast::Expr, then: ast::Expr, span: Span) -> ast::Expr {
    ast::Expr {
        kind: ast::ExprKind::Binary {
            op: ast::BinaryOp::Arrow,
            op_span: span,
            lhs: Box::new(first),
            rhs: Box::new(then),
        },
        span,
    }
}

fn indexed(mut expr: ast::Expr, indices: &[ast::Ident], span: Span) -> ast::Expr {
    for index in indices {
        expr = ast::Expr {
            kind: ast::ExprKind::Index {
                array: Box::new(expr),
                index: Box::new(ast::Expr {
                    kind: ast::ExprKind::Name(index.name.clone()),
                    span: index.span,
                }),
            },
            span,
        };
    }
    expr
}

/// `value`, written for the indices `to` where it was written for `from`:
/// its index variables renamed, or, for a whole array, indexed.
fn reindexed(value: &ast::Expr, from: &[ast::Ident], to: &[ast::Ident]) -> ast::Expr {
    let mut value = value.clone();
    if from.is_empty() {
        let span = value.span;
        return indexed(value, to, span);
    }
    for (from, to) in from.iter().zip(to) {
        if from.name != to.name {
            value.rename(&from.name, &to.name);
        }
    }
    value
}

# Lustre toolchain: plan

Status: M0 to M7 done; M8 (the rest of Kind 2's language, clocks first) is next.
Last updated 2026-12-07.

## 1. Goal

A modern replacement for [Kind 2](https://github.com/kind2-mc/kind2): parse Lustre
programs, run them, and prove safety properties about them with an SMT solver. It
ships as a CLI and as a web app that does everything in the browser. Its errors and
warnings should be as helpful as the Rust compiler's.

## 2. Decisions

| Topic | Decision | Reason |
|---|---|---|
| Implementation language | Rust | Sum types and pattern matching suit ASTs and term rewriting; small WASM output with no GC runtime. |
| Monorepo tool | [moon](https://moonrepo.dev) v2 | One task graph across Rust, TypeScript and the grammar. Packages need not be Cargo crates. |
| Tool versions | [mise](https://mise.jdx.dev), in `mise.toml` | One file pins Rust, Node, pnpm, moon and Java, locally and in CI. |
| Parser | ANTLR 4 grammar, Rust target via `antlr4rust` | The grammar is the canonical language definition. See risk R1. |
| Language | A subset of Kind 2's Lustre dialect, built on a shared V4 core | Kind 2 can serve as a test oracle. See section 4. |
| Dialects | Several dialects can exist; each defines its own feature flags | Luke, Kind 2 and Lustre V6 differ in details that users care about. |
| Integers | `int` is mathematical (unbounded); `int8` … `uint64` are separate machine types | Same as Kind 2. Overflow is only possible where the program asks for a machine type. |
| Solver access | An abstract, async solver session; `core` contains no solver | Works with any SMT-LIB solver, natively and in the browser. A linked Z3 can be added later. |
| Web app | Verification runs in the browser only, for now | No backend to host. |
| TypeScript lint and format | oxlint and oxfmt | Fast, and one toolchain for both. `tsc` still does the typecheck. |
| Diagnostics | Rust-compiler style: stable codes, labelled source spans, notes, concrete fixes | Much better errors and warnings than Kind 2 is a goal in itself. See section 5.3. |

## 3. Repository layout

Five top-level packages. Each is a moon project with its own `moon.yml`.

```
lustre/
├── .moon/                  # workspace.yml, toolchains.yml, inherited Rust tasks
├── mise.toml               # pinned versions of every tool
├── Cargo.toml              # Cargo workspace: parser, core, cli, wasm
├── pnpm-workspace.yaml     # pnpm workspace: wasm, web
├── PLAN.md
│
├── parser/   # ANTLR grammars, generated parser, AST, syntax diagnostics
├── core/     # dialects, typecheck, normalize, interpreter, SMT layer, engines
├── cli/      # check / sim / prove, and the subprocess solver session
├── wasm/     # wasm-bindgen facade over core, plus its TS wrapper (one npm package)
└── web/      # React + Vite app, and the in-browser solver session
```

Dependencies point one way: `parser` ← `core` ← `cli`, and `core` ← `wasm` ← `web`.

Notes:

- moon does not replace the Cargo and pnpm workspaces. Those stay at the root so
  that each language has one lockfile and one build directory.
- Boundaries that are not needed yet are modules, not packages. The SMT layer is a
  module in `core`; the subprocess solver is a module in `cli`. Either can become a
  package when a second consumer appears.
- The test corpus lives in `core/tests/corpus/`.
- Until M4 the pnpm workspace holds only `web`. `wasm` joins it when it gets its
  TypeScript wrapper.
- Tool versions are pinned only in `mise.toml`. moon's own toolchain config pins
  nothing and uses what mise puts on `PATH`.

## 4. Language

### 4.1 Dialects and feature flags

A **dialect** is a named variant of Lustre, for example `kind2`. The first dialect is
`kind2`; it is the default.

**Feature flags belong to a dialect.** Each dialect defines its own flags, and a flag
of one dialect does not exist in another. In the code, the options of a run are the
dialect together with that dialect's flag settings, so a flag cannot be set for the
wrong dialect.

**A flag is not a way to accept what the dialect's language does not have.** If Kind 2
does not support a construct at all, the `kind2` dialect rejects it, always. A flag
exists only where a choice is real: where versions of Kind 2 differ, or where we
decided that something Kind 2 accepts should be switchable.

All dialects share one **V4 core** and extend it. Sharing happens at three levels:

1. **Grammar.** `LustreCore.g4` defines the core. Each dialect grammar imports it and
   adds or overrides rules (ANTLR grammar import).
2. **AST.** There is one AST. Dialect-specific constructs are extra variants.
3. **Semantics.** Each dialect lowers its constructs to one normalized IR. Everything
   after that point (interpreter, transition system, engines) knows nothing about
   dialects.

Feature flags do not change the grammar. The grammar accepts the permissive form, and
a check after parsing reports what the active flags rule out. The user gets a precise
diagnostic that names the flag, not a generic syntax error.

What "off" means is defined per flag: a warning if the program still has a meaning
without the feature, an error if it does not.

Flags of the `kind2` dialect:

| Flag | Default | Effect when off | Why it is a flag |
|---|---|---|---|
| `fby` | off | Error `E0102` on `a fby b`. | Kind 2 3.0.0 has no `fby`; its development branch adds it. |
| `slicing` | on | Every call is checked: its properties, and its assertions assumed. | Kind 2 leaves out a call that nothing checked reads (`--slice_nodes`), with its properties and assertions; checking every call finds more. |
| `duplicate-fields` | on | Error `E0203` on a field declared twice. | Kind 2 accepts the type; one declaration can never be read. On: warning `W0204`. |
| `state-in-function-bounds` | on | Error `E0210` on `pre`, `->` or `fby` in a subrange bound of a function. | Kind 2 accepts it, though a function has no state elsewhere. |
| `subrange-candidates` | on | Every subrange of an output is checked. | Kind 2 leaves the subrange of an output of the node analysed unchecked where its interval analysis narrows it, and so misses violations such as `y = 5` for `y: subrange [0, 3] of int`. |

**Every flag defaults to what Kind 2 3.0.0 does with its default options.**

How a later dialect would fit, as a check on the design (not planned work): Luke
treats `int` as a fixed bit width. A `luke` dialect would lower `int` to the machine
type of that width, and nothing after lowering would change.

### 4.2 The V4 core

Shared by every dialect:

- Declarations: `node`, `function`, `const`, `type` aliases, `include`
- Types: `bool`, `int`, `real`
- Temporal operators: `pre`, `->`, and `fby` behind a feature flag
- Boolean operators: `and`, `or`, `xor`, `not`, `=>`
- Comparison: `=`, `<>`, `<`, `<=`, `>`, `>=`
- Arithmetic: `+`, `-`, `*`, `div`, `mod` on `int`; `+`, `-`, `*`, `/` on `real`
- `if then else`, node calls, equations with several left-hand sides
- `assert`

Not in the core for now: clocks (`when`, `current`, `merge`), arrays, static recursion.

### 4.3 The `kind2` dialect

Compatibility rule: the `kind2` dialect with default flags behaves like Kind 2 3.0.0.
For every feature it supports, it accepts what Kind 2 accepts, rejects what Kind 2
rejects, and gives the same meaning and verdicts. Before a feature is built, Kind 2 is
probed on its edge cases. A feature that is not built yet is rejected with a
diagnostic that says so. Any other difference is listed with its reason in the
milestone's results, and is allowed only where Kind 2's behaviour is unsound or
comes from how it is built rather than from what the language means.

Behaviour of Kind 2 that looks wrong, copied or not, is listed in
[`kind2-caveats.md`](kind2-caveats.md), with a program that shows it, to be reported
to the Kind 2 project.

Fixed rules of the dialect, which no flag changes because Kind 2 has no other
behaviour:

| Rule | Diagnostic |
|---|---|
| Every constant with a value has a type. `const c = 1;` is rejected. | `E0005`, with the type as a fix when the value is a literal |
| Each type declaration has its own `type` keyword. | `E0004`, with a fix that adds the keyword |
| Unary minus binds looser than `*`, `div` and `mod`. | none; it is how the dialect parses |

Extensions over the core, in the order they are planned:

| Extension | Milestone |
|---|---|
| Properties: `check e;`, `--%PROPERTY e;`, `--%MAIN;` | M3 ✓ |
| Machine integers `int8` `int16` `int32` `int64` `uint8` `uint16` `uint32` `uint64`, with explicit conversions | M5 ✓ |
| Enums, records, arrays (no slices or concatenation, as in Kind 2) | M5 ✓ |
| Subrange types | M5 ✓ |
| Contracts: `assume`, `guarantee`, `mode`, contract nodes, imported nodes | M6 ✓ |
| Clocks: `when`, `merge`, `activate`, `restart`, `condact` (`current` and clocked variables rejected, as in Kind 2) | M8 ✓ |
| Refinement types, `any`, quantifiers, `frame` and `if` blocks, polymorphic nodes, as far as Kind 2 3.0.0 has them | M8 |

### 4.4 Numbers

- `int` is an unbounded mathematical integer. In SMT it is the `Int` sort; in the
  interpreter it is an arbitrary-precision integer.
- `real` is an exact rational. In SMT it is the `Real` sort; the interpreter uses
  exact rational arithmetic, so that it always agrees with solver models.
- Machine integers are fixed-width bit vectors with wrap-around arithmetic. There is
  no implicit conversion between them and `int`.

## 5. Architecture

### 5.1 Pipeline

```
source text
  → parse                (parser)   AST with source spans
  → feature gate         (core)     warn or error on what the dialect's flags rule out
  → resolve + typecheck  (core)     names, types, causality
  → lower + normalize    (core)     dialect constructs → core IR; node calls flattened;
                                    one explicit state variable per pre / ->
  ├→ interpreter         (core)     run a node on an input trace, no solver
  └→ transition system   (core)     init and step predicates, properties
       → engines         (core)     BMC, k-induction, later IC3
       → results                    verdict per property; counterexamples as traces
                                    over the user's own stream names
```

### 5.2 Solver session

`core` builds SMT-LIB commands and reads SMT-LIB responses. It reaches a solver only
through a trait that a backend implements. A backend has one job: pass a command to a
solver and return the reply.

```rust
// Sketch, not final.
pub trait SolverSession {
    fn capabilities(&self) -> Capabilities;   // unsat cores, interpolation, ...
    async fn exchange(&mut self, command: &str) -> Result<String, SolverError>;
}
```

- The session is incremental: declarations, assertions and `push` / `pop` persist
  between calls.
- It is async, because a solver in the browser cannot be called synchronously. The
  engines are therefore async too, and `core` depends on no particular async runtime.
- Backends live outside `core`:
  - `cli`: a subprocess speaking SMT-LIB over pipes. Z3, cvc5 and others are
    configuration.
  - `web`: an in-browser solver; the `z3-solver` npm package is the first candidate.
  - `core` (tests only): a scripted session that replays recorded replies.

### 5.3 Diagnostics

The bar is the Rust compiler. Every error and warning, from every stage, is one
structured value with:

- a severity (error, warning) and a stable code such as `E0201` or `W0201`;
- a primary source span with a label, and any number of secondary labelled spans;
- notes that explain why, and a help line with a concrete fix where one exists;
- a long-form explanation per code, shown by `lustre explain <code>`.

Illustrations of the target output (codes and wording are not final):

```
error[E0201]: mismatched types
  ┌─ speed.lus:4:7
  │
2 │ var v: real;
  │        ---- `v` is declared `real` here
3 │ let
4 │   v = 0 -> pre v + dx;
  │       ^ expected `real`, found `int`
  │
  = help: write the literal as `0.0`

warning[W0201]: `pre n` has no value in the first step
  ┌─ counter.lus:3:7
  │
3 │   n = pre n + 1;
  │       ^^^^^ undefined in the first step
  │
  = help: give it an initial value: `0 -> pre n + 1`
```

Rules that follow from this:

- **Diagnostics are data.** No stage prints. The CLI renders them as text or JSON;
  the web app turns the same data into underlines, hovers and quick fixes.
- **Spans survive every stage.** AST nodes carry spans, and the normalized IR keeps a
  link to its origin. Later stages can then point at source: a causality cycle is
  shown as the chain of equations that form it, and a counterexample names the
  user's streams.
- **Report everything in one run.** The parser recovers and continues after a syntax
  error. The typechecker gives a failed expression an error type, so that one mistake
  does not produce a cascade of follow-up errors.
- **Warnings for legal but suspicious programs**, for example a `pre` that can be read
  in the first step without a `->` guard, or an unused local. `--deny-warnings` turns
  them into errors for CI.
- **Syntax errors get targeted messages.** The grammar has error rules for common
  mistakes such as `==` for `=` and `!=` for `<>`, and the parser's own errors are
  reworded from the facts behind them. Section 7.2 lists the techniques.

### 5.4 Packages

**parser.** Holds `LustreCore.g4`, the dialect grammars and the generated Rust code.
Its public API is: source text and a dialect in, our AST and syntax diagnostics out.
No ANTLR type appears in that API. As the lowest package, it also defines the span
and diagnostic types and a pure text renderer for them; `core` re-exports these.
The generated code is not checked in. `moon run parser:generate` writes it, every Rust
task of the parser runs that first, and moon's cache restores the output unless a
grammar has changed. It needs Java, which mise installs. A plain `cargo build` on a
fresh checkout fails until moon has run once. If `antlr4rust` fails us, the grammar can be generated
for another ANTLR target and linked into this package; nothing else changes. We do
not prepare for that now.

**core.** Everything in the pipeline after parsing. Must compile to WASM, so it does
no I/O and spawns no processes.

**cli.** Working name `lustre`.

```
lustre check <file>                      # parse, gate, typecheck
lustre sim   <file> --node N [--input T] [--steps K]   # run N on input trace T
lustre prove <file> [--node N] [--solver z3]
lustre explain <code>                    # long-form explanation of a diagnostic
common: --dialect kind2  --feature <flag>=<on|off>  --format text|json  --deny-warnings
```

`sim` runs as many steps as the input trace has rows, or `--steps K` steps. A node
without inputs has no rows, so for it `--steps` is required; Kind 2's simulator runs
zero steps in that case and shows empty outputs, which looks like a broken node.

**wasm.** Exposes `check`, `sim` and `prove` to JavaScript. `prove` takes a session
object from the host, so the host decides where solving happens. TypeScript types are
generated from the Rust types.

**web.** Editor with live diagnostics, a prove button, and a waveform view for
simulation traces and counterexamples. The WASM module and the solver run in a Web
Worker.

**lsp** (M11). A language server over stdio, on `core`: diagnostics, quick fixes,
hover and go to definition.

**vscode** (M11). A VS Code extension that starts `lsp` and adds syntax
highlighting and the dialect's settings.

## 6. Testing

- **Parser:** snapshot tests of ASTs.
- **Diagnostics:** one small `.lus` file per diagnostic code, with a snapshot of the
  rendered output. A change in wording or span shows up in review.
- **Interpreter:** input trace and expected output trace per corpus file.
- **Engines without a solver:** the scripted session.
- **Counterexample replay:** every counterexample an engine returns is run through
  the interpreter and must violate the property. This catches encoding bugs.
- **Kind 2 as oracle:** run Kind 2 on the corpus and compare verdicts. A wrong
  "valid" is the worst bug a model checker can have, and this is the cheapest defence.
- **CI:** mise installs the tools, then `moon ci` runs only what a change affects.

## 7. Milestones

| # | Deliverable | Done when |
|---|---|---|
| M0 ✓ | moon workspace, five empty packages, CI. ANTLR spike: a core grammar, a dialect grammar that imports it, generated to Rust. | A test parses a 20-line node through the `parser` API. Done 2026-12-04; see section 7.1. |
| M1 ✓ | Full V4 core grammar, AST, `kind2` dialect with its feature flags. Diagnostic types, text renderer, an error strategy for the parser, targeted syntax errors. | Core corpus parses and is valid Kind 2; a switched-off feature is reported by name; a file with several syntax errors reports all of them. Done 2026-12-04; see section 7.2. |
| M2 ✓ | Typechecker and interpreter. CLI `check` and `sim`. | Corpus traces match expected outputs. Done 2026-12-04; see section 7.4. |
| M3 ✓ | Normalization, transition system, SMT layer, `SolverSession`, BMC and k-induction, subprocess backend, property syntax. CLI `prove`. | Verdicts match Kind 2 on the core corpus; all counterexamples replay. Done 2026-12-04; see section 7.6. |
| M4 ✓ | WASM build and web app with in-browser solving. | A property is proved and a counterexample is shown, with no server. Done 2026-12-04; see section 7.7. |
| M5 ✓ | Machine integers, enums, records, arrays, subranges. | Verdicts match Kind 2 on programs using them. Done; see sections 7.8 to 7.13. |
| M6 ✓ | Contracts and compositional verification. | Verdicts match Kind 2 on contract examples. Done; see section 7.14. |
| M7 ✓ | IC3, invariant generation, path compression for k-induction, parallel engines. More solvers and an LSP were first in scope too; the goal needs neither, and they are dropped; the LSP returns in M11. | Every property of the web examples that Kind 2 decides is decided. Done 2026-12-07; see sections 7.15 to 7.17. |
| M8 | The rest of Kind 2's language (section 4.3). Done: clocks, `include`, hexadecimal numbers, the warning for an unguarded `pre`. Left, from Kind 2 3.0.0's own grammar (section 7.22): refinement types with `any` and `choose`, quantifiers, `if`, `when`, `cond` and `frame` blocks, polymorphic nodes, contracts and types, the property forms `reachable` and `provided`, `opaque` and `transparent`, `param`, `assumption_vars`, tuples, functional updates, sets and maps, bit-vectors of any width, and smaller forms. | Each feature is probed in Kind 2 3.0.0 first, and accepted, rejected and proved as Kind 2 does. |
| M9 | A large test suite that checks this toolchain against Kind 2 3.0.0. Programs from every source: the probes of M1 to M8 (about 1,200, kept in the scratchpad until now), Kind 2's own regression tests and examples (licence permitting), and programs generated from the grammar, typed and untyped. For each, Kind 2's answer is recorded and checked in: accepted or rejected, the warnings, the verdict of every property, and traces of its interpreter. A test compares ours with the record, without Kind 2; a script records again where Kind 2 is installed. Each difference is either fixed or listed with its reason in `kind2-caveats.md`. | The suite runs in CI and agrees with Kind 2 on every program, except the listed caveats. |
| M10 | Web app, after M9: the simulation opens in a popover, with room for long runs and many inputs. In the simulation's input table, one action selects or deselects every value of a row, and one every value of a column. The nested shape of the state graph is removed and replaced by the graph without unrolling: probably a single state, whose transitions are the step relation, as the Formulas tab writes it. | Each works in the web app and is covered by its tests. |
| M11 | A language server (`lsp`, Rust, over stdio) on `core`, and a VS Code extension (`vscode`) that starts it. The server reports the diagnostics of `check` as the user types, with their fixes as quick fixes, and follows `include` across files; it shows types on hover and goes to the definition of nodes, contracts, types, constants and variables. The extension adds syntax highlighting and the settings of the dialect and its feature flags. Proving from the editor can come later. | In VS Code, a file shows the same diagnostics as `lustre check`, and hover and go to definition work across included files. |
| M12 | An MCP server, so that AI assistants can check, simulate and prove Lustre programs: tools for `check` (diagnostics as JSON), `sim` (a trace from inputs), `prove` (verdicts with counterexamples) and `explain`. Open: whether it wraps the CLI, whose `check` already writes JSON, or calls `core` directly, as the language server will (section 9). | An assistant connected to it checks, simulates and proves the corpus programs, with the same results as the CLI. |

### 7.1 M0 results

**`antlr4rust` 0.6.0 passed the spike.** Verified by tests in `parser/tests/`:

- A dialect grammar imports the core grammar and overrides a parser rule (`check`)
  and a lexer rule (`--%PROPERTY` against the core's line comment).
- After syntax errors the parser recovers, reports every error, and still returns a
  tree.
- Token positions are UTF-8 byte offsets, also when the source is not ASCII.
- The whole chain down to `wasm` compiles for `wasm32-unknown-unknown` (681 KB in
  release mode). The module has not been executed yet; that is M4.

Quirks to know when writing the M1 grammar and lowering code:

- The generated `X_all()` token accessors return every terminal child of a rule, not
  only tokens of type `X`. Filter by token type.
- The tool's `-no-listener` option produces code that does not compile. Keep the
  listener.
- ANTLR keywords such as `locals` cannot be rule names, and a rule named after a Rust
  keyword (`type`) is best avoided.
- Generated parsers contain `unsafe` blocks, so the workspace cannot forbid
  `unsafe_code` globally.
- The default syntax messages are as poor as R6 expects, for example
  `extraneous input '=' expecting {'(', '-', 'pre', …}` for `ok == n`.

**A second ANTLR generator for Rust exists: `antlr-rust-runtime` 0.34.** I ran the
same two grammars through it. It produced the same parse trees and the same error
messages as `antlr4rust`, on valid and on broken input.

| | `antlr4rust` 0.6 (in use) | `antlr-rust-runtime` 0.34 |
|---|---|---|
| Generator | The real ANTLR tool with a Rust back end; needs Java | Written from scratch in Rust; no Java |
| Runtime dependencies | 8 crates | none |
| `unsafe` in generated code | yes | no |
| Position of a lexer error | line and column only | byte span |
| Custom error strategy | yes, a trait as in Java ANTLR | none found; an error listener only |
| Maturity | continues the older `antlr-rust` runtime; slow releases | new and moving fast: already at 0.34 |
| Generator as a build dependency | not applicable | pulls in a Python interpreter; about a minute to build |

We stay on `antlr4rust`: it is the real ANTLR tool, and its error-strategy trait is
the hook R6 needs. `antlr-rust-runtime` is the first fallback, because it takes the
same `.g4` files unchanged.

**moon.** A task dependency that declares no outputs does not invalidate its
dependents' caches unless `cacheStrategy: 'hash'` is set. Without it, a change in
`parser` left the cached test results of `core` in place. `.moon/tasks/rust.yml` sets
it.

**Not verified.** The GitHub Actions workflow has never run; the repository has no
remote yet.

### 7.2 M1 results

**Language.** The grammar now covers the V4 core of section 4.2: `include`, `const`
(global and local, with or without a value), `type` (alias or abstract), `node` and
`function`, `assert`, `fby`, the `int` and `real` conversions, and tuples. `include`
is parsed but not resolved yet; that needs file access and belongs to M2.

**Feature flags.** `core/src/kind2.rs` holds the flags of the `kind2` dialect and the
checks that apply them. The dialect has one flag so far, `fby`.

**Diagnostics.** One `Diagnostic` type carries severity, code, message, a primary
label, secondary labels, notes, help and suggested edits. `annotate-snippets`
renders it, which settles the open question about the renderer; the Rust project
maintains that crate, so the output has the shape of rustc's. Each code has an explanation
file, shown by `lustre explain`.

| Code | Meaning |
|---|---|
| `E0001` | A character that starts no token, or an unterminated string |
| `E0002` | A token the grammar does not allow at this place |
| `E0003` | An operator from another language: `==`, `!=`, `!`, `&&`, `\|\|`, `:=` |
| `E0004` | Several type declarations after one `type` keyword |
| `E0005` | A constant with a value and no type |
| `E0102` | The `fby` operator while the feature is off |

How the syntax errors got better than ANTLR's:

- **A custom error strategy** (`parser/src/kind2/strategy.rs`). It follows ANTLR's
  default strategy and differs in four ways:
  - It records facts (kind of error, token found, tokens expected) and leaves the
    wording to us. Nothing is read from ANTLR's message strings.
  - It resumes only at punctuation and keywords. ANTLR resumes at any token that
    may follow a rule being parsed; an identifier or `(` nearly always qualifies, so
    the remains of a broken statement came back as new errors.
  - A `;` that no rule is waiting for ends the broken construct. The statements
    after it are parsed normally and stay in the tree.
  - It never drops a keyword or a punctuation mark to make the next token fit. ANTLR
    read `if then 1 else 2` as `if 1 else 2` and then complained about `else`.
- **A grammar without long lookahead.** Alternatives that started with the same
  tokens are merged (parenthesised expression and tuple; the forms of a constant).
  The parser then fails at the token that is wrong, where it still knows what it
  expected, and the lowering code rejects the combinations that make no sense.
- **Named groups.** A set of expected tokens that means "any expression", "any
  type", "any operator", "an equation" or "a declaration" is named as such.
- **Missing tokens** are reported where they belong, at the end of the previous
  token, with an edit that inserts them. A comment in between does not move the
  error.
- **Foreign operators** are grammar alternatives. The parser accepts `==` and the
  lowering code reports it with a fix, so the tree is the one `=` would have built
  and no follow-up error appears.
- **Misspelled keywords** get a suggestion: `retruns` → `returns`.
- **Unknown characters** are reported once per run of them, and the parser's
  complaint about the token behind them is dropped.

The result, pinned by tests: one mistake gives one error, and independent mistakes
in one file are all reported.

**Tests.** `core/tests/ui/` holds one small `.lus` file per case with a snapshot of
the rendered output; `BLESS=1` regenerates the snapshots. A test fails if a code has
no snapshot. `core/tests/corpus/` holds four valid programs that must check clean.

**Not done, and why.**

- JSON output of diagnostics (`--format json`). It moves to M2 with the rest of the
  CLI work.

### 7.3 Checks against Kind 2

Run with the Kind 2 3.0.0 release binary and Z3, and read from Kind 2's parser
source where a version difference mattered.

| Question | Kind 2's answer | What we did |
|---|---|---|
| `fby` | 3.0.0 has no usable `fby`: infix `a fby b` is a syntax error. The development branch adds it, right-associative, binding tighter than `*` and looser than `pre`. | A flag of the dialect, off by default, because Kind 2 versions differ. When on, it parses as in the development branch: `0 fby n + 1` is `(0 fby n) + 1`. |
| Constant without a type | Rejected, globally and inside a node: "Untyped constants not supported". | A fixed rule of the dialect, error `E0005`; the error offers the type when the value is a literal. |
| Unary minus | Binds looser than `*`, `div` and `mod`: `- 5 mod 3` is `-2`, not `1`. | Grammar changed to match. This differs from Lustre V4 and changes verdicts. |
| `div` and `mod` on negative operands | Euclidean, as in SMT-LIB: `(-7) div 2 = -4`, `(-7) mod 2 = 1`, `7 div (-2) = -3`, `7 mod (-2) = 1`, `(-7) div (-2) = 4`. | Recorded for the interpreter and the SMT encoding in M2 and M3. |
| Several types after one `type` | A syntax error; each declaration needs the keyword. `type a, b = int;` is fine. | Error `E0004` with a fix that adds the keyword. |
| Real literals | `.5` and `1.e3` are reals; `1.` is a syntax error. | Lexer changed to match. |
| Node without inputs | Verified like any node, as the top node and when called. In simulation the outputs come out empty: the interpreter runs one step per row of input values, and its step count defaults to 0. With `--interpreter_steps 3` the node `n = 0 -> pre n + 1` gives 0 1 2. The web interface shows the empty result. | Accepted without a flag or a warning; the empty simulation is a matter of how the interpreter is called, not of the language. Our `sim` must not take its length from the inputs alone (section 5.4). |
| Our corpus | All four programs are accepted, and every property in them is valid. | The corpus is now known to be valid Kind 2. |

About twenty more syntax forms were run through both parsers (tuples, conversions,
functions, local constants, optional semicolons, comments, annotations, includes).
They agree except for the following, where we are stricter or not there yet:

- `returns ()`, a node without outputs, is accepted by Kind 2 and rejected by us.
  Accepted since M5.
- Hexadecimal integers such as `0x1F` are accepted by Kind 2 and rejected by us. M8.
  Done in M8 (section 7.20).
- Kind 2 rejects `pre` and `->` inside a `function`. We do not check that yet; it
  belongs to the typechecker in M2. Done (E0210).

### 7.4 M2 results

**Typechecker** (`core/src/typecheck.rs`). It resolves names and checks types by
Kind 2's rules, each of which was probed against Kind 2 3.0.0 first:

- `int` and `real` never mix. `+ - *` take two `int` or two `real`; `div` and `mod`
  take `int`; `/` works on both and is `div` on integers.
- `int x` and `real x` convert, and are allowed on a value that already has the type.
- Declarations may come in any order. A local name must not hide a global constant.
- Every output and local variable has exactly one equation. Inputs and constants
  have none.
- A function uses no `pre`, `->` or `fby` and calls no node.
- The value of a constant uses no variable.

An expression with an error gets an error type that fits everywhere, so one mistake
is reported once. After a syntax error the typechecker does not run, because the gaps
in the tree would show up as unknown names. Unknown names get a "similar name"
suggestion, and an `int` literal where a `real` is needed gets a fix.

**Causality** (`core/src/causality.rs`). A variable that needs its own value within
one step is an error, shown as the chain of equations. Dependencies through calls are
exact: for each node the pass works out which inputs each output needs in the same
step, so `(p, q) = pass(q + a)` is accepted when `pass` delays the input on its way
to `q`. Kind 2 accepts the same program. Recursion between nodes is an error.

**Interpreter** (`core/src/interp.rs`). `int` is unbounded and `real` an exact
rational. A step has two phases: first every variable is computed, with `pre` reading
what the previous step stored; then the operand of every `pre` is evaluated and
stored. Every expression runs in every step, so a node inside an untaken `if` branch
still advances. `pre` in the first step has no value, shown as `_`.

The interpreter works on the syntax tree, not on the normalized form that section
5.1 plans. That is deliberate: M3's encoding will be checked by replaying its
counterexamples here, and an interpreter that shares no code with the encoding is the
stronger check.

**`lustre sim`** reads a CSV table of inputs and prints a table of inputs and
outputs. It reports each property as holding, violated in a step, or without value,
and fails if a property is violated. A node without inputs needs `--steps`.

**Checked against Kind 2's interpreter.** Seven nodes of the corpus were run in both
tools on the same inputs: 17 output streams over 8 to 18 steps, including Euclidean
`div` and `mod` on negative numbers, `int` rounding down, and unary minus. All values
agree. The traces are checked in as `core/tests/corpus/*.trace.csv` and replayed by a
test.

One difference was Kind 2's: its interpreter reads the input `-0.5` as `1/2`. A
negative decimal with a zero before the point loses its sign (`-1.5` is read
correctly). Our trace keeps such a value; the comparison used `-1.125` in its place.

New diagnostic codes, each with an explanation and a snapshot:

| Code | Meaning |
|---|---|
| `E0201` | Mismatched types |
| `E0202` | Unknown name |
| `E0203` | Name declared twice |
| `E0204` | Wrong number of arguments |
| `E0205` | Equation for an input or a constant |
| `E0206` | Output or local variable without an equation |
| `E0207` | Variable defined twice |
| `E0208` | Causality cycle |
| `E0209` | Recursive node |
| `E0210` | State in a function |
| `E0211` | Constant that depends on a variable |
| `E0212` | `include` of a file that cannot be read (until M8: `include` at all) |
| `W0201` | Local variable that nothing reads |

**Not done, and why.**

- `include` is reported as unsupported (`E0212`). Reading other files needs spans
  that name their file, which touches every diagnostic. Moved to M3, now M8. Done
  in M8 (section 7.19).
- JSON output of diagnostics. Moved to M3, and done there.
- No warning yet for a `pre` that is read in the first step without `->`. M8.
  Done in M8 (section 7.21).
- An input of an abstract type cannot be simulated, because no value of it can be
  written.

### 7.5 The examples of the Kind 2 web interface

The 40 example programs of the web interface at `kind.cs.uiowa.edu/app` are in
`core/tests/corpus/kind2-web/`, copied unchanged from its API. They are what a new
Kind 2 user meets first.

**Accepted: 39 of 40**, since M6. `STATUS.tsv` records the result for each example,
and a test fails when it changes. The eight that were not accepted at first needed
features from later milestones:

| Example | Needs |
|---|---|
| ~~`BacteriaPopulation`, `ElevatorSpec`, `StopwatchSpec`~~ | accepted since M6 (contracts) |
| ~~`RailroadController`~~ | accepted since M5 (enums, `returns ()`) |
| ~~`Thermostat`~~ | accepted since M6 (contracts, imported nodes) |
| ~~`Array`~~ | accepted since M5 (arrays) |
| ~~`CruiseController`~~ | accepted since M6 (imported nodes) |
| `Alur` | rejected, as by Kind 2 3.0.0: it names a variable `in`, a keyword |

To get from 19 to 32, the `kind2` dialect gained four things that these examples
use:

- `--%MAIN;` and `--!MAIN : true;`, which mark the node to analyse;
- a name on a property: `check "name" e;` and `--%PROPERTY "name" e;`;
- inputs declared `const`, whose arguments must be constant;
- a line that starts with `--%` and is no known annotation is a comment, as in
  Kind 2.

**Simulated: 59 nodes, 300 steps each.** For every accepted example, each node that
no other node calls was run on generated inputs, and the run is recorded as
`NAME.NODE.trace.csv`. A test replays all of them. The inputs come from a seeded
generator in the test, so a trace can be recorded again.

**Compared with Kind 2 3.0.0's interpreter** on the same inputs:

- 58 of the 59 traces agree in every value: 133 output streams.
- For three nodes of `Car`, only the first 30 steps were compared. Kind 2's
  interpreter calls the solver in every step and did not finish 300 steps of them in
  45 seconds.
- `ReqIgnoresSecond.ReqN` could not be compared. The generated inputs violate an
  assertion of the node, and Kind 2's interpreter then stops with "Transition
  relation not satisfiable". Ours reports the violated assertion and goes on.

The comparison was run by hand with a script; Kind 2 is not part of CI yet.

Development builds now optimize dependencies, and lightly our own code. Without
that, replaying the traces took 13 seconds; it takes one.

### 7.6 M3 results

**SMT layer** (`core/src/smt.rs`). Terms print as SMT-LIB. `SolverSession` is the
only thing a backend implements: one async method that passes a command to a solver
and returns the reply. The solver runs with `:print-success`, so every command has
exactly one reply. `core` contains no solver.

**Encoding** (`core/src/encode.rs`). Every call of a node becomes its own instance, so
the system is flat. Each variable has one solver constant per position, and an
equation becomes an equality at every position. `pre e` at a position is `e` at the
position before; at position 0 it is a fresh, unconstrained constant. The same
unrolling serves both engines:

- from the first step of a run, where `a -> b` is `a` at position 0;
- from an arbitrary later step, where `a -> b` is `b` everywhere.

There is no separate normalized IR, unlike section 5.1 planned. The encoder reads the
checked syntax tree, as the interpreter does. The two share no code, which is what
makes replaying counterexamples a real check.

**Engines** (`core/src/prove.rs`). For k = 0, 1, 2, ... a base session looks for a
run that falsifies a property in step k, and a step session asks whether k steps that
satisfy it force the next one. A proved property is assumed in the step session from
then on. Properties of called nodes are proved too, one per instance.

**`lustre prove`** runs a solver as a subprocess (`z3`, or `cvc5`, which is untested).
Without `--node` it proves the nodes marked as main, or else every node that no other
node calls, as Kind 2 does. It prints a verdict per property and, for a falsified one,
the run as a table. mise now pins Z3.

**Every counterexample is replayed in the interpreter.** If the interpreter finds the
property false in the same step, the counterexample is real. If it finds it true, the
output says "internal error". If it cannot decide (the property reads an unguarded
`pre`, or belongs to a called node), the output says so.

**Compared with Kind 2 3.0.0.**

- Core corpus: all 7 properties are valid in both tools.
- Web examples: `lustre prove` reports 73 properties on the 32 accepted examples: 62
  valid, 9 falsified, 2 unknown. For all 71 decided ones Kind 2 gives the same
  verdict. All 9 counterexamples are confirmed by the interpreter.
- The 2 unknown ones, in `5810`, are valid for Kind 2. They are not k-inductive for
  k up to 20; Kind 2 proves them with its IC3 engine or with generated invariants.
  That is M7.
- Kind 2 reports a few more properties: range invariants that it generates itself,
  and the guarantees of the contract in `Car`.

`core/tests/corpus/kind2-web/VERDICTS.txt` records our verdict lines, and a test
compares them. Proving all 32 examples takes about a second.

**A silent gap, now a warning.** `Car` has its contract inside a `(*@contract ... *)`
comment. We read that as a comment, so the node showed no properties, without a
word. Such a comment now gets warning `W0006`: the contract is ignored.

**Not done, and why.**

- `include` and JSON output of diagnostics have slipped a second time. Neither blocks
  proving. They are listed under M4 now.
- A scripted solver session for tests without a solver. The tests run Z3 instead.
- `cvc5` is wired up but was never run; it is not installed here.
- Counterexamples for properties of called nodes are not replayed; the interpreter
  reports only the properties of the node it runs.
- Kind 2's other property forms (`check reachable`, `check ... provided`) are not
  parsed. Done in M8 (section 7.27).

### 7.7 M4 results

**Three layers.**

1. `core` is a Rust library and returns Rust types. A simulation or a counterexample
   is a `Trace`: typed columns (name, type, role) and a `Value` per step. Reading and
   writing values as text (CSV, constants given on a command line) is in
   `core::text`, at the edge.
2. `core::report`, behind the cargo feature `report`, presents those types as plain
   data with serde: places in the source as UTF-8 offsets, UTF-16 offsets (what the
   editor counts) and line and column; values as JSON (`true`, `"-3"`, `"1/3"`,
   `null`). Only `cli` and `wasm` enable it, so a plain user of `core` gets no serde.
   `lustre check --format json` prints these reports.
3. `wasm` is the wrapper for the website. It exposes `check`, `simulate`, `prove`,
   `explain` and `features`; each takes and returns JSON text in the shapes of the
   reports. `wasm/ts/index.ts` turns that into typed functions. `prove` takes a
   function that opens a solver session; the Rust side calls its `exchange` and
   awaits the promise. The module is 1.9 MB.

**Generated TypeScript.** ts-rs derives a TypeScript declaration from every report
type and every type that `wasm` adds, behind the cargo feature `typescript`.
`moon run wasm:types` writes them to `wasm/ts/generated.ts`, and every TypeScript task
depends on it. The file is not checked in, like `wasm/pkg/`: whatever reads one needs
the other. JSON stays the format across the boundary because the CLI and the browser
share it, and the generated types make the one `JSON.parse` per function safe.

The same rule now holds for every generated file, the ANTLR parser included: none is
checked in, and moon generates each before the tasks that need it.

**Z3 in the browser** (`wasm/ts/z3.ts`). One Z3 context per session, fed SMT-LIB text.
Z3 replies to each command exactly once, as the native binary does.

z3-solver 5.4.2 has a race that breaks this. Its `eval_smtlib2_string` passes the
command through Emscripten's `ccall`, which puts the string on the stack and releases
it when the call returns; but the call only starts Z3's work on a worker thread, which
then reads released memory. Under Node.js the timing happened to work. In Chrome,
proofs failed with syntax errors at columns beyond the end of the command, on some
runs and not others. Our session now copies each command to Z3's heap and frees it
after the reply. With that, 16 proofs in a row succeeded in Chrome. The bug should be
reported to the Z3 project.

**Web app** (`web/`). React with shadcn/ui (Radix base, Nova style) and Tailwind 4;
CodeMirror 6 for the editor.

- A sidebar, collapsible to icons, lists the sessions: the programs open in the app,
  kept in the browser's local storage. Examples open in a new session from the
  menu at its bottom.
- Each session has a dialect, chosen at the top right together with that dialect's
  feature flags and their explanations.
- The editor has Lustre highlighting, diagnostics as you type, and fixes as quick
  fixes. It is marked as code, so spell checkers, Grammarly, LanguageTool and page
  translation leave it alone.
- Below the editor, the problems: each one a tree of cards for its location, notes,
  help, fixes (with an Apply button), the explanation of its code, and the related
  places.
- Beside them, two tabs. Simulation is a table that reads from top to bottom, one
  row per step: inputs are editable (checkboxes for booleans), internal variables
  and outputs are not, and the run follows every edit. Proof has the depth limit,
  Prove, and the verdicts; a counterexample is the same kind of table with the
  failing step marked.
- Columns run input, internal, output, with an icon for each kind and a border
  between the kinds. The simulation now includes the node's internal variables,
  in the CLI too.
- The theme follows the system's light or dark setting.

There is no router: the app is one screen. The first need for one would be shareable
URLs, such as a link to an example or to the explanation of a code; it would be
TanStack Router.

Deviation from section 5.4: nothing runs in a Web Worker. Z3 already solves on its own
threads, so the page stays responsive; our module's work is small; and z3-solver's
loader must run as a classic script, which a module worker cannot load. A proof cannot
be cancelled yet.

**Hosting.** The page must be served with `Cross-Origin-Opener-Policy: same-origin`
and `Cross-Origin-Embedder-Policy: require-corp`, or Z3 cannot use threads; the app
says so if they are missing. Vite's dev and preview servers set them. The build is
41 MB, of which Z3 is 39.5 MB.

**Verified in Chrome** by driving a headless browser over the DevTools protocol: the
page loads and is isolated; the counter example proves in 0.3 s; after an edit, a
property is falsified in step 9 and the interpreter confirms it; a type error appears
in the editor and the problems panel while typing; simulation of the stopwatch runs
20 steps. The JavaScript tests run the same code under Node.js with Z3 in WebAssembly.

**Counterexamples now include the local variables** of the node, not only its inputs
and outputs. The run that refutes `n < limit` now shows `n` climbing to the limit.

**Not done, and why.**

- `include` has slipped a third time. The browser would need a way to supply the
  other files. Listed under M5.
- Cancelling a proof, and a progress display while it runs.
- Only Chrome was tried. Firefox and Safari support the isolation headers, but were
  not run.

### 7.8 M5 results: enumerations

**Enumerations work end to end:** syntax, typechecker, interpreter, prover, reports
and the web app. Each rule was probed in Kind 2 3.0.0 first
(`type color = enum { red, green };`):

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| An enumeration is only the definition of a named type; written in place, it is a syntax error. | Same. The error says why and how to declare it. |
| `=`, `<>`, `if`, `pre`, `->` work on enumeration values; `<` and `int x` are errors. | Same; the error for `<` notes that the values have no order. |
| Two enumerations are different types, even with the same values. | Same. |
| The values are global names: a second enumeration, a constant or a variable with the name of a value is an error. | Same (E0203). |
| `type e = color;` for an enumeration `color` is an error: Kind 2 reads it as a second declaration of the values. | A fixed rule of the dialect, E0103, with Kind 2's reason. |
| A node may have no outputs: `returns ()`. | Accepted; `RailroadController` needs it. |

- **Prover.** An enumeration is an SMT datatype with one constructor per value
  (`|enum.red|`), so no range constraints are needed, and a model names the value.
  Verdicts and the counterexample agree with Kind 2 on all probes.
- **Interpreter.** It now computes values on demand. `RailroadController` feeds an
  output of one call into another call whose output goes back into the first: causal,
  since no output depends on itself in the same step, but the old interpreter
  evaluated every argument first and never ended. Each instance still advances in
  every step. On 60 steps that reach every train mode, the outputs of
  `train_system` agree with Kind 2's interpreter.
- **Reports and web app.** A column or parameter of an enumeration carries its values
  (`variants`). The trace table shows a choice of values for an input, and the
  generated inputs draw from them. A simulation run now names its properties, in the
  web app and in `lustre sim`.
- **Corpus.** `crossing.lus`, a pedestrian crossing with three valid properties and a
  40-step trace that agrees with Kind 2.
- **Web examples: 33 of 40 accepted.** `RailroadController` is accepted. Its property
  "No crashes" is valid for Kind 2 (k = 12), and unknown for us up to depth 20: plain
  k-induction keeps unreachable loops of states. Kind 2 adds a simple-path
  constraint ("path compression") to the step check, which makes k-induction
  complete for finite state spaces like this one. Listed under M7, with IC3.

### 7.9 Looking inside a proof

- **Formulas** (the State machine tab next to the problems; `core/src/machine.rs`).
  The node with every call inlined, as the prover encodes it: the calls
  (`counter#1`), the variables, the initial states, the transition and the
  properties, written with Lustre operators. `x` is a value in one state, `x'` its
  value in the next; the open first value of a `pre` is an unknown (`_pre1`). These
  are the first two positions of the prover's unrolling, so they cannot drift from it.
- **Graph** (Show graph, in a dialog; `core/src/graph.rs`, `web/src/StateDiagram.tsx`,
  `lustre graph`). The states that runs reach, drawn as UML state machines and found by
  the solver from the prover's own step relation. A state is what a run remembers:
  the operand of each `pre` and `fby` (in calls too), the inputs declared `const`, and
  the constants without a value. At position 0 in the encoder's arbitrary mode, `pre e`
  is a free constant (the value remembered) and `e` the value to remember next; the
  initial mode gives the first step. The solver lists the first states, then every
  successor of each state found, each time excluding what it found; it stops at 40
  states. Guards: with few `bool` and enumeration inputs the solver lists the input
  combinations, written as a minimal condition (prime conjunctions, chosen greedily);
  numeric inputs are not sampled: the solver eliminates every other constant (`qe`)
  and simplifies (`ctx-solver-simplify`), one combination of the few-valued inputs at a
  time, and integer bounds are written back as `=` and `<>`. An unguarded `pre` is any
  value in the first step, as in the prover. The graph needs a solver, so Show graph is
  off without one. Two shapes:
  - *Flat*: the node and its calls together.
  - *Nested*: the node and each call as a machine of its own, inside the part that
    makes the call: UML orthogonal regions, since a call runs in every step, in
    lockstep with its caller. A machine inside a single state would be a call that
    runs only in that state (Kind 2's `condact`, clocks), which the dialect does not
    have. Each part's machine is the projection of the reachable states onto what the
    part remembers, its guards over the part's own inputs.
- **Caveats, shown for the nested shape.** It is an abstraction: the parts exchange
  values within a step, so together the regions allow more runs than the node has, and
  a part whose next state also depends on what its calls remember is named (two
  transitions from one state whose guards overlap). An incomplete graph says so.
- The graph was first built by running the interpreter on sampled inputs; that version
  was replaced, since it could miss states and differed from the prover on unguarded
  `pre`.
- **SMT-LIB transcript** (the SMT-LIB button next to Prove; `wasm/ts/transcript.ts`).
  Every command a proof sent to Z3, each answer as a comment with its time, one
  section per solver session after a `(reset)`; Z3 runs the file again (tested). The
  prover passes each session a note of what each check asks, which the transcript
  keeps. A file generated without a solver was tried and removed: the prover drives
  the solver and reacts to each answer, so no fixed file is the input of a proof.

The Proof tab has a Solver field: Z3, the only solver in the browser for now, or
empty (cleared with ×), which turns Prove and Show graph off. Selects open beneath
their field. The browser remembers the open tabs, the panel sizes, the sidebar and the
graph's shape. The graph sits in a pane that fills the dialog, starts fitted, and zooms
(wheel, pinch, buttons) and pans (drag); double-click or the fit button fits it again.

### 7.10 M5 results: machine integers

**`int8` to `int64` and `uint8` to `uint64` work end to end**, probed in Kind 2 3.0.0
first (about 60 probes, kept with the scratch files):

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| A machine integer constant is a conversion: `int8 5`; a bare literal next to a machine integer is an error. | Same; the error offers `(int8 5)`. |
| A conversion reaches as far right as it can: `int8 1 + x` is `int8 (1 + x)`. | Same. When an error comes out of such a conversion, a note says so and offers the parentheses. |
| Arithmetic wraps around; `div` and `mod` round towards zero (`-7 div 2 = -3`, `-7 mod 2 = -1`), unlike `int`. | Same. |
| `/` on machine integers is `div`; between two constants it makes Kind 2 fail (caveat 3). | `/` is `div`, also between constants. |
| Conversions from `int` wrap; between machine integers of the same sign they cut or extend; signed to unsigned and machine integer to `real` are errors; `int x` works. | Same, with the way through `int` as help. |
| `lsh` and `rsh` bind tighter than `*` and do not chain; the amount is unsigned and of the same width; `rsh` keeps the sign. | Same. |
| `!` flips every bit; on a `bool` it is an error. `land`, `lor`, `&`, `|` do not exist. | Same; `!` is now judged by the typechecker, with its operand's type. |
| A division by zero crashes Kind 2's solver call. | The value SMT-LIB gives it (`x div 0` is all ones), in the prover and in the interpreter alike. |

- **Prover**: bit vectors (`bvadd`, `bvsdiv`, `bvashr`, `int2bv`, `extract`, `sign_extend`,
  `bv2nat`); a literal conversion becomes a constant. Model values come back as bits and
  take the sign of their type. Every verdict on the probes matches Kind 2, and every
  counterexample replays in the interpreter.
- **Interpreter**: a machine integer value keeps its type; every operation wraps.
- **Corpus**: `checksum.lus`, an 8-bit sum against a 16-bit one; three properties
  valid in both tools (0.06 s for us, 0.8 s for Kind 2); its 40-step trace agrees with
  Kind 2's interpreter. Kind 2's interpreter reads no machine integer inputs at all, so
  the input is an `int`, converted.
- **Cost**: mixing bit vectors with mathematical integers (`int sum = total`) is hard
  for Z3: 27 s for one such property, and 58 s in Kind 2.
- **Views**: guards and formulas read as the program writes them: `step > (int8 0)`,
  `(uint8 b) = (uint8 128)`, `wide + (uint16 byte)`.

### 7.11 M5 results: arrays

**Arrays work end to end**, probed in Kind 2 3.0.0 first (about 50 probes):

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `T^n` with `n` a constant or an input declared `const`; `int^2^3` is three `int^2`. | Same; a size that uses a variable is an error (E0211). |
| `[a, b, c]`, `x^n`, `a[i]` with an `int` index; indexing binds tightest, `^` tighter than `*`. | Same. |
| `A[i] = e` defines every element, with `i` an `int` in `e`; it may shadow an input; `A[i][j]` too; it defines one array only; `a[i + 1]` in it is a cycle. | Same. An element may read the elements before it (`a[i - 1]`); anything else is a cycle (E0208). |
| An element out of range has any value: `a[5] = a[2]` is falsified for `int^3`. | Same in the prover; a warning (W0202) for a constant index; no value in the interpreter. |
| Slices, `|` and quantifiers are not supported. | Not supported either. |
| Kind 2's interpreter prints arrays as lists, and reads no array inputs. | Arrays are written `[1, 2, 3]`, in traces and inputs. |

- **Prover**: SMT arrays indexed by `Int`. Equality and indexed definitions hold within
  the size only, so elements out of range stay free: element by element for known
  sizes (up to 64 or 256 elements), one `forall` otherwise. A `pre` inside an indexed
  definition has one unknown per element in the first step. Counterexamples read
  arrays element by element.
- **Interpreter**: array values; an indexed definition is computed element by element,
  and its `pre` remembers each element.
- **Web examples: 34 of 40 accepted.** `Array` (a sliding window of size `n`, a `const`
  input) is proved valid as in Kind 2, and its 300-step trace agrees with Kind 2's
  interpreter. Corpus: `window.lus`, three properties valid in both tools, trace
  agreed.
- **Graph**: an array of fixed size is one state value per element; `pre w[i - 1]`
  keeps `w[0]`, and an element out of range keeps nothing. An array whose size depends
  on an input cannot be drawn.

### 7.12 M5 results: records

**Records work end to end**, probed in Kind 2 3.0.0 first (about 40 probes):

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `type p = struct { x: int; y: bool };`, `struct` optional, fields grouped `x, y: int`, empty records allowed; only as the definition of a named type. | Same; an inline record type is an error with a note that says where it goes. |
| Records are nominal: `p` and `q` with the same fields are different types; an alias `type r = p` is `p`. Field names may repeat across types. | Same. |
| `p { y = true; x = 1 }`: the type's name, `;` between fields, any order, a trailing `;`; a missing or unknown field is an error. | Same (E0206, E0202 with a similar field as fix). Without the name, `{ x = 1 }`, one error says the name is missing. |
| `r.x` binds as tightly as an index: `pre a.x`, `a[1].x`, `f(i).x`. | Same. |
| Two fields of the same name are accepted silently: `r.x` reads the first, and a value for `x` must fit both. | Same, with a warning (W0204); an error with the flag `duplicate-fields` off. |
| A record that contains itself is an error. | Same, once per cycle, used or not; a cycle of several records says so. |
| No update: `r with .x = e` is a syntax error, and `with` is reserved. | Same, as one error that says how to write the whole value. |
| Kind 2's interpreter reads and prints a record as one stream per field: `a.x`, `a.y`. | Records are written `{x = 1; y = true}`, in traces and inputs. |

- **Prover**: a record type is an SMT datatype with one constructor (`record.p`) and one
  accessor per field (`field.p.x`); equality is field by field, so that arrays inside
  hold within their size. Every verdict on the probes matches Kind 2, and every
  counterexample replays; counterexamples read records and arrays inside them scalar
  by scalar.
- **Interpreter**: record values, built and read by field.
- **Corpus**: `robot.lus`, a robot on a 3 by 3 grid with an enum heading and record
  position and command; three properties valid in both tools; its 40-step trace agrees
  with Kind 2's interpreter, record input and outputs compared field by field.
- **Graph**: a record in the state is one value per field (`s.light`), and a record input
  is split into its fields in the guards (`c.press and c.level <= 5`).
- **Web**: inputs and outputs carry a `shape` (`ShapeReport`: bool, int, real, machine,
  enum, array, record), from which the app generates inputs of any of these types,
  nested ones included; it replaces the enum-only `variants`.
- **Syntax errors**: `.` is now a token, so `1.` reads as a field access without a name;
  it gets its own error ("a real number needs a digit after the point").

### 7.13 M5 results: subranges

**Subranges work end to end**, probed in Kind 2 3.0.0 first (about 45 probes). M5 is
done.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `subrange [low, high] of int`, inline or as a named type; `*` leaves a side open. `of real`, `of int8` and enumerations are syntax errors; `subrange` and `of` are reserved. | Same; the error notes that a subrange is of `int` only. |
| At a variable, a bound is any `int` expression of the node: inputs (also declared later), outputs, locals, `pre`, `->`, calls, even the variable itself. In a named type, constants only. | Same; a bound is read in each step. `pre` in a bound of a function has memory, as in Kind 2; with the flag `state-in-function-bounds` off, it is an error (E0210). |
| `subrange [0, 3] of int ^ 2` is an array of two subranges; a subrange may be a record field. | Same. |
| An empty range `[5, 2]` is an error; a constant's value must be inside its range. | Same (E0213, E0201). |
| A subrange is an `int` in every expression. | Same. |
| The inputs of the analysed node are assumed in range; its outputs and local variables are checked (`SubRange[...]`). | Same; the property is named `y in [0, 3]` and placed at the variable. |
| In a call, the callee's inputs and outputs are checked (`f[...].SubRange[...]`), not assumed; its local variables are neither. Kind 2 leaves out a call that no property reads. | Same, as properties of the call's instance. A call that nothing checked reads is left out (flag `slicing`), except a call of a node with an output in a subrange of constant bounds, as in Kind 2. |

- **Prover**: `int` in the solver; the range of an input is a constraint of every
  step, the others are properties. Arrays are checked element by element within
  their size, records field by field. Every verdict on the probes matches Kind 2,
  including the step of each counterexample.
- **Interpreter**: an input outside its range is a false assumption, like a false
  `assert`; the run goes on and says which (`the assumption "x in [0, 10]"`). Outputs
  and local variables are properties of the run.
- **Corpus**: `gearbox.lus`, a gearbox whose gear and shift are subranges, with a
  call whose inputs and output are checked; seven properties valid in both tools; its
  40-step trace agrees with Kind 2's interpreter.
- **Graph**: a subrange input of at most 16 values is listed value by value, like an
  enumeration: `shift = 1 and clutch`.
- **Web**: `ShapeReport` has a `subrange` kind with its bounds; generated inputs lie
  in the range, read from the inputs before them where a bound names one, and an
  input that gives a bound is a small positive number.

### 7.14 M6 results: contracts

**Contracts work end to end**, probed in Kind 2 3.0.0 first: about 110 probes of
contracts, 80 of reserved words and 20 of lexical forms. The probes, Kind 2's
answers and the comparison scripts are kept with the scratch files.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| A contract in `(*@contract ... *)`, `/*@contract ... */` or `con ... noc`, right after the signature, one per node. `--@contract` is a comment. | Same; a contract after `var` says where it goes; `--@contract` warns (W0006) that it is a comment. |
| Items: `var x: T = e;` and `const c [: T] = e;` (ghosts), `[weakly] assume ["name"] e;`, `[weakly] guarantee ["name"] e;`, `mode m (require ["name"] e; ... ensure ["name"] e; ...);`, `import c(args) returns (names);`. `requires` come before `ensures`. `weakly` changes no verdict. | Same. |
| `contract c(...) returns (...); let ... tel`, imported by contracts and nodes; a contract is imported once; arguments and returned names match in number and type. | Same (E0203, E0204, E0201). |
| `::m`, `::c::m`: a mode is active; only in contracts; no mode reads itself. | Same (E0202, E0208). |
| A contract sees inputs, outputs, ghosts and constants, not local variables. An assumption, and an argument of an import, may not read a current output, also through a ghost. | Same (E0202, E0214). |
| A ghost named like an input or output is accepted and never read: the name reads the parameter. | Same, with a warning (W0203). |
| A function's contract has no state. | Same (E0210). |
| `node imported f(...) returns (...);`, with or without a contract; no body. | Same; a body, or a missing one on another node, is an error. |
| `assume`, `guarantee`, `mode`, `require`, `ensure` and `weakly` are names elsewhere; `contract`, `import`, `con`, `noc` and 36 other words are reserved (`in`, `when`, `merge`, `forall`, ...). `include` is a name unless a string follows. | Same; a reserved word says it is a keyword of Kind 2. |
| `//` comments; `(*%PROPERTY "p" e; *)` and `(*%MAIN *)` in block comments; `a and then b`, `a or else b`, whose operands have no `pre`, `->`, `fby` or node call. | Same. Before M6, a block annotation was a comment, and its property was lost. |

What a contract item does depends on its node, as in Kind 2 with its default options
(`--compositional false`, `--modular false`, `--check_modes true`,
`--check_reach true`):

| | assumption | guarantee, `ensure` | mode reachable | one mode active |
|---|---|---|---|---|
| the node analysed | assumed | checked | checked | |
| the same, contract alone | assumed | assumed | checked | checked |
| a called node | checked at the call | checked | checked | |
| a called `imported` node | checked at the call | assumed while the assumptions have held | | |

- **Encoding**: every contract is a node without a body (`core/src/contract.rs`): the
  contract of a node is an instance of its own, given the node's inputs and outputs,
  and so is every imported contract. Ghosts never meet the node's local variables.
  An imported node's guarantees hold while its assumptions have held in every step
  so far (in the current step, for a function); the induction may take them to have
  held before once they are proved.
- **Prover**: two systems, as in Kind 2: the node with everything it calls, and, if
  its contract has modes, the contract alone (outputs free). Mode reachability is a
  property of its own: `reachable` with a run, or `unreachable`. An imported node
  analysed on its own has its contract only.
- **Interpreter**: the contract of the node run: an assumption is like an `assert`, a
  guarantee and an `ensure` are properties of the run. An imported node cannot run.
- **Slicing** (flag `slicing`, on by default): as Kind 2 does, a call of the node
  analysed is left out unless what is checked reads it: the node's properties,
  assertions, contract and subrange checks, and the equations they read, through any
  number of others. A call that is left out loses its properties and its assertions;
  a call of a node with an output in a subrange of constant bounds is always kept.
- **Comparison**: on all the probes, every property that Kind 2 reports is reported
  with the same verdict and at the same line, except one that needs invariants (M7). On the web examples every
  decided verdict agrees; thirteen properties that Kind 2 proves with invariant
  generation or IC3 are unknown here (M7), and proving them deeper costs minutes, so
  the verdict test now stops at depth 10. M7 is done when these thirteen are decided.
- **Subrange checks that Kind 2 makes candidates** (flag `subrange-candidates`, on
  by default). Kind 2 3.0.0 narrows the type of every variable by an interval
  analysis of its equation (`lustreAbstractInterpretation.ml`). Where the subrange of
  an output of the node analysed narrows, Kind 2 makes its check a candidate
  invariant, and the check of the declared range, which has the same name, is lost:
  a violation such as `y = 5` for `y: subrange [0, 3] of int` is not reported. For a
  local variable the real check survives, and a called node's checks are all real.
  `core/src/intervals.rs` repeats the analysis as Kind 2 does it, quirks included:
  one pass in reverse source order, `+`, `-` and `*` bound by bound (`3 - x` with `x`
  in `[0, 2]` gives `[3, 1]`), constants inlined, calls at their declared output
  range, per element of an array and per field of a record. On `3 - x`, Kind 2 then
  fails internally and reports nothing, as we do.
- **Corpus**: `limiter.lus`, a rate limiter with an imported contract and three
  modes; every verdict agrees with Kind 2, and its 40-step trace with Kind 2's
  interpreter.
- **Graph**: what a contract remembers is not part of the node's states; its
  assumptions constrain the steps.
- **Web**: proof outcomes name what they check (`guarantee "T1" of contract
  `spec``, `mode `running``), with the verdicts `reachable` and `unreachable`; the
  simulation lists guarantees and `ensure`s.

### 7.15 M7 results: invariants

**All thirteen properties are decided**: the web examples have no unknown verdict
left, and every verdict agrees with Kind 2. The thirteen are T2, T3 and the
`ensure`s of `running` and `stopped` in `StopwatchSpec`; "Accelerating", "Bounded
speed" and "Sprinting" in `Car`; R7a and R7b in `ElevatorSpec`; guarantee 1 of
`CruiseController`; two properties of `5810`; and "No crashes" of
`RailroadController`. The verdict test at depth 10 takes about 20 s, where it took
minutes. The probes of M5 and M6 agree with Kind 2 as before, now with
`ghost-state-modes` too; the remaining differences are Kind 2's crashes
(`kind2-caveats.md`).

Two helpers join k-induction once it has tried 4 steps (`INVARIANT_AFTER`) and
something is still open. Shallow counterexamples and easy proofs come first, and
pay nothing for them.

- **Invariants from templates** (`core/src/invgen.rs`), as Kind 2's invariant
  generators find them. The candidates are `b` and `not b` for every `bool` variable
  of every instance, and `x >= c`, `x <= c`, `x = c` for every `int` and `real`
  variable and every number written in the program (at most 24 per sort, with 0).
  As in Houdini, the candidates false in some run within 2 steps go, then the ones
  that can become false after 2 steps in which all held, until none can. What is left
  is 2-inductive as a whole. The step session assumes it in every position, and the
  invariant engine gets it as lemmas. `Sprinting` needs exactly that: Kind 2 proves
  it with `s <= 10`, `on`, `t >= 0` and `cruiseSpeed = 10` among its invariants;
  here k-induction proves it 8-inductive once the templates found them.
- **An invariant engine** (`core/src/chc.rs`): Z3's Spacer, an IC3 engine, through
  constrained Horn clauses. The state between two steps is whether the next step is
  the first, the memory of every `pre` and `fby`, the `const` inputs and the free
  constants. A new encoder mode, `Mode::Step`, gives one step of the transition
  relation, with `->` as an `ite` on the first-step flag and every `pre` reading a
  memory. One query per open property, in a fresh session, with a timeout of 20 s;
  the properties proved so far are lemmas. A `forall` (an array whose size depends on
  an input) or a `pre` inside an indexed definition keeps a property out of its reach,
  and a solver without the `HORN` logic has no such engine. Its proofs print as
  `valid (by an inductive invariant)`.

The CLI switches each off: `--invariant-timeout 0` the engine,
`--no-invariant-templates` the templates. Sessions for both have the role
`invariant`; the SMT-LIB transcript of the web app has them as sections of their
own. In the browser, Z3 compiled to WebAssembly runs both.

### 7.16 M7 results: engines in parallel

**The engines run at once** (`core/src/engines.rs`): the base case, the
induction, the templates and the invariant engine, each on sessions of its
own, share a board of verdicts. The core stays single-threaded: the engines
are futures polled together, and they run side by side because their solvers
do, as processes in the CLI and as instances of Z3 in the browser. The proof
ends when every property is decided; what is still running is dropped, which
kills its solver process or interrupts its Z3 check.

- **Soundness.** A property that induction proves `k`-inductive is valid only
  once the base case has found every open property true in the steps 0 to k.
  Until then nothing assumes it. Engines assume proved properties only.
- **The induction waits for news.** In parallel, the induction can reach its
  last k before the templates have found anything. It then checks again
  whenever a property is proved or invariants are found, until the other
  engines are done.
- **In sequence** (`--sequential` in the CLI; the default of the library and of
  the wasm API), the same engines take turns in the order of section 7.15: for
  each k the base case, then the induction, with the templates before and the
  invariant engine after the induction at k = 4. Answers are reproducible, and
  no two sessions are busy at once. The verdict snapshot of the web examples is
  taken in sequence; a second test checks that in parallel every verdict is the
  same.
- **CLI**: parallel by default. A solver process per engine and per invariant
  query; the session reads the solver's replies on a thread of its own, so
  waiting does not block.
- **Browser**: three instances of Z3, one for the base case, one for the
  induction, one for the invariant queries (`z3Sessions` in `wasm/ts/z3.ts`).
  Each instance runs one call at a time, so the calls of its sessions wait in a
  queue that belongs to the instance. Each instance reserves 2 GiB of address
  space, the least its build accepts; three of them use about 150 MB. A browser
  that cannot make three proves in sequence on one. When a proof is decided, a
  check that still runs is interrupted (`Z3_interrupt`); the page may then wait
  a moment for a lock of Z3's worker, and Emscripten logs a warning about
  blocking the main thread.

| `Car`, depth 10 | in sequence | in parallel |
|---|---|---|
| CLI | 18 s | 2 s |
| browser | 40 s | 4.5 s |

Kind 2 runs the same kinds of engine as parallel processes. As there, which
engine proves a property first, and at which k, depends on timing; the verdict
does not.

### 7.17 M7 results: path compression

**k-induction compresses paths, as Kind 2 does by default** (`--ind_compress`,
`--ind_compress_equal`). A run that makes a property false for the first time does
so on a shortest path, which never comes back to a state it was in. So the
induction may assume that the positions it looks at remember different things:
then a finite state space cannot hide a counterexample to induction in a loop, and
k-induction is complete for it.

- **Lazily, as in Kind 2.** When a step check finds a counterexample, the engine
  compares what the positions remember, in the solver's model. Where two remember
  the same, it assumes from then on that they differ, and checks again.
- **The state** is every memory: each `pre` and `fby`, and whether the assumptions
  of a called imported node have held. Before the first comparison, the induction
  builds every property and follows the memories that memories read: a state that
  missed a memory would make the assumption too strong, and the proof unsound.
  Kind 2 compares every variable but the inputs; comparing the memories only is
  weaker, and cuts more loops.
- A `pre` inside an indexed definition has a memory per element; such a system is
  not compressed.
- `RailroadController`'s "No crashes", which plain k-induction does not prove at
  any depth, is 9-inductive with it (Kind 2: k = 12). `cli/tests/data/stuck.lus`
  is the smallest such case. The CLI switches it off with `--no-path-compression`.

More solvers and an LSP were in M7's first scope. The goal needs neither, and they
are dropped; the solver session takes any SMT-LIB solver should one be wanted.

### 7.18 M8 results: clocks

**Kind 2's clocks work**, probed in Kind 2 3.0.0 first: 130 probes of syntax,
clock rules, meaning (traces from Kind 2's interpreter) and verdicts. All agree,
except one program on which Kind 2 fails (`kind2-caveats.md`, entry 6).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `merge(c; a; b)` and `merge c (true -> a) (false -> b)` on a `bool`, `merge c (A -> a) (B -> b)` on an enumeration: the case of the clock's value. A `bool` merge has `true`, then `false`; an enumeration's names every value once, in any order. The clock is a variable. | Same (E0215; E0201 for a clock of another type). |
| `e when c`, `e when not c`, `e when A(c)`: loosest of all operators, and only the whole of a case of `merge`, on the case's own clock; a `merge` inside a case of another may not sample. It only samples: `(0 -> pre x) when c` reads the previous step, not the previous tick. | Same (E0215). |
| `(activate f every c initial default d)(x)`, `condact(c, f(x), d)`: `f` takes a step only where `c` holds; its `pre` reads its last step, its `->` its first; elsewhere its outputs keep their last values, `d` before its first step (evaluated then, and again after a restart of the caller). Its assertions, properties, assumptions and subrange checks count in its steps only. Without `initial default`, only as a case of `merge` on the activation's clock, whose arguments may be sampled on it. `every` takes any `bool` expression. | Same (E0215 without defaults elsewhere; E0204 and E0201 for the defaults). |
| `(restart f every r)(x)`, and `(activate (restart f every r) every c ...)`: where `r` holds in a step of `f`, `f` starts again: `->` takes its left side, `pre` has no value. A restart propagates to everything `f` calls. | Same. |
| `current`, variables on a clock (`x: int when c`). | Rejected as in Kind 2 (E0007). |

- **Encoding** (`core/src/encode.rs`): an instance whose call, or a caller's, is
  clocked is *clocked*. It has a term for whether it steps (`act`) and whether it
  starts again (`rst`), from its caller's and its call's clocks. Its state is
  explicit: a latch per `pre`, which takes the operand's value in its steps; a flag
  for whether it has stepped since it (re)started, for `->`; and, per output of an
  activated call, the value the caller sees between the steps. These are state
  variables, declared and defined the first time a term needs them; the
  definitions travel with the declarations (`take_pending_constraints`). Unclocked
  instances are encoded as before. The state variables are memories for the
  invariant engine and for path compression.
- **Interpreter**: the same rules, step by step, as an independent check of the
  encoding: every counterexample on the probes replays; `laptimer.lus` and three
  traces of Kind 2's interpreter agree stream by stream.
- **Interval analysis**: an activated call is narrowed to its node's declared
  output range, its defaults ignored, as in Kind 2 (entry 6 of the caveats).
- **Corpus**: `laptimer.lus`, a lap timer with an activated counter, a restarted
  one and a `merge` on an enumeration; its properties are valid in both tools, and
  its 40-step trace agrees with Kind 2's interpreter.
- **Not yet**: the state graph and the state machine of the web app reject a
  program with activated or restarted nodes.

### 7.19 M8 results: `include`

**`include` reads other files**, as Kind 2 3.0.0 does; 24 probes agree, except for
absolute paths (below).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `include "f.lus"` among the declarations, with or without `;`, before or after others: the declarations of `f.lus` stand in its place, and its own includes are read the same way. | Same. |
| The path is read from the directory of the file that contains the `include`, never from the current directory; then from each `--include_dir`, in order. | Same, with `--include-dir`. In the web app, the path names another open program: `include "lib.lus"` reads the one named `lib.lus`, or else `lib`. |
| A file is read once, however its path is written (`lib.lus`, `./lib.lus`, `sub/../lib.lus`): a second `include` adds nothing, and cycles end. The file given to Kind 2 does not count as read, so a file that includes itself declares everything twice. | Same: files are compared by their canonical path. |
| A missing file, an empty path or a directory is an error. | Same (E0212); names are then not checked, so a missing file reports nothing else. |
| An error in an included file is reported at its place in that file. | Same: the message shows each file it has places in. |
| An absolute path is never found (`kind2-caveats.md`, entry 7). | The file is read: Kind 2's failure comes from how it joins paths, not from the language. |

- **Places** (`parser/src/sources.rs`): the texts of all files are laid end to end,
  each after a line break, so that a `Span` still is two offsets and says by them
  which file it is in. `Sources` turns an offset into a file, a line and a column.
  A file is parsed alone and its spans are then moved by its offset
  (`parser/src/shift.rs`). Diagnostics render one snippet per file.
- **Reading** (`core/src/include.rs`): the core does no I/O; the host implements
  `Includes`. The CLI reads the file system, the web app passes its other programs
  in the settings (`name`, `files`), and `analyze` on a single text reads nothing.
- **Reports**: a `Place` names its file, and counts its offsets, line and column
  from the start of that file. The web app underlines in the editor only what is in
  the program shown, lists the rest with the file's name, and applies only fixes to
  the program shown.
- **Not yet**: the names of called instances (`clamp@254`) use the call's offset in
  the joined text, not a line and column of its file.

### 7.20 M8 results: hexadecimal numbers

**Hexadecimal numbers are read as in Kind 2 3.0.0**: 65 probes agree, except for
integers of 62 bits and more (below).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| Integers `0x1F`, `0x1f`, `0x00ff`, with a lowercase `x`: everywhere an integer may stand, in array sizes, subrange bounds, constants and conversions. | Same. |
| Reals `0x1.8`, `0x.8`, `0x1.`, `0xA.8` and `0x1p4`, `0x1.8p-1`: the exponent after a lowercase `p` is a decimal power of 2; in `0x1.8e1`, `e` is a digit. Their value is exact, also beyond what a double holds (`0x1.00000000000001 > 1.0`, `0x1p-1080 > 0.0`). | Same. Lowering turns them into exact decimal digits, so nothing after the parser knows them. An exponent beyond 10000 either way is rejected (E0007). |
| `0X1F`, `0x1.8P1`, `0x`, `0x.`, `0xp1`, `0b101`, `0o17`, `1_000`: syntax errors. | Same; the first three say what is wrong, with a fix for the uppercase letters. |
| A literal of 2^62 or more is misread (hexadecimal, up to 2^63 - 1, as a negative number) or ends Kind 2 (`kind2-caveats.md`, entry 8). | Read exactly. The verdicts then differ where Kind 2 misreads: `0x4000000000000000 > 0` is valid here, falsified by Kind 2. This comes from how Kind 2 is built (OCaml's 63-bit `int_of_string`), not from the language. |

The editor highlights them as numbers.

### 7.21 M8 results: the unguarded `pre`

**Warning W0205 marks a `pre` that may be read in the first step**, where it has no
value, at the places Kind 2 3.0.0 warns: 54 probes, and every program of the
earlier probes, the corpus and the Kind 2 web examples that Kind 2 parses (331
files), give the same places (`core/src/unguarded.rs`).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| The right operand of `->` is guarded, everything in it too: `0 -> if c then pre x else 1`, `0 -> pre z + pre x`, `0 -> a[pre i]`, `0 -> merge(...)`. The guard is yes or no, not a count: `0 -> 0 -> pre pre x` warns. | Same. |
| The operand of a `pre` is not guarded: `0 -> pre pre x` and `pre (pre x)` warn about the inner `pre`; `0 -> pre (0 -> pre x)` does not. | Same. |
| The arguments of a call are not guarded, of a node, an imported node or a function alike, and of an activated call and `condact`; the `every` of an activation and its defaults are. | Same. Only the arguments of a node can matter: a function keeps no state. |
| Equations, assertions, properties, contracts (assumptions, guarantees, ghosts, modes, contract declarations) and subrange bounds, also of a function, and nodes that nothing calls. | Same. The body and contract of a function, where a `pre` is an error (E0210), and the operands of `and then` and `or else`, which E0210 covers too, are left out. |
| A warning at the `pre`, which Kind 2 repeats for a subrange bound. | Once, with the first step's value explained: any value in a proof, `_` in a simulation. |

### 7.22 M8: what is left

The list of M8 named the features in Kind 2's documentation. Kind 2 3.0.0's own
grammar (`src/lustre/lustreParser.mly` at tag v3.0.0) has more, and the binary
accepts and proves nearly all of it. 74 probes, each run through Kind 2:

| Feature | Kind 2 3.0.0 | Size here |
|---|---|---|
| `check invariant p;`, `==>` (implication), `when c then a else b` (a lazy `if`) | Accepted; mean what their plain forms mean. | Done (section 7.23). |
| `(e : T)` (type ascription) | A call of a generated node; a subrange `T` is checked. | Done (section 7.26). |
| `(activate f every c initial default d restart every r)(x)`, `condact(c, (restart f every r)(x), d)` | Accepted. | Done (section 7.23). |
| `&&`, `\|\|` on machine integers | Bitwise and, or. We rejected them (E0003): a mistake of M5. | Done (section 7.23). |
| `param k: int;` | A constant without a value, as `const k: int;`. | Done (section 7.23). |
| `assumption_vars x;` in a contract | Accepted; for Kind 2's assumption generation, which is off by default. | Done (section 7.28). |
| `opaque node`, `transparent node` | Opaque: a call is known by its contract alone (`f(x) = x + 1` is then not provable from `y >= x`); needs a contract. Transparent: the body. | Done (section 7.28). |
| `if c then ... elsif ... else ... fi`, `when c then ... else ... end`, `cond \| c: ... otherwise: ... end`, `frame (y) init let ... tel` in node bodies | Accepted; a variable that a branch does not define keeps its value in a frame. | Done (section 7.24). |
| `subtype { n: int \| p }`, `x: int \| p` | Inputs assume it, outputs and locals check it (`SubType` properties). | Done (section 7.25), but for arrays of unknown size. |
| `any { ... }`, `choose { ... }`, `any@<T>` | Generated nodes with a guarantee (`lustreGenNodes.ml`). | Done (section 7.26), but the interpreter runs none. |
| `check reachable p` with `from`, `within`, `at`; `check p provided q` | Reachability verdicts (reachable at step k, unreachable); `provided` checks that its guard is reachable too. | Done (section 7.27). |
| Tuples: `[int, bool]`, `'(x, true)`, `t[0]` | Accepted. | Done (section 7.29). |
| Functional updates: `r[a := x]`, `a[1 := x]` | Accepted. | Done (section 7.29). |
| Polymorphism: `node id<T>(x: T)`, `id@<int>(x)` or `id(x)`, `type Pair<T> = ...`, `contract c<T>`, `Box@<int> { ... }` | Accepted; `node f = id<int>;` is not supported. | Large: type parameters and inference. |
| Quantifiers: `forall`, `exists`, over `int`, subranges and `history(x)` | Only in properties and contracts. | Large: the interpreter cannot evaluate them over `int`; the prover needs quantified SMT. |
| Bit-vectors `sint<N>`, `uint<N>`, `uint@<N> e`, `a ++ b`, `a[3:0]` | Accepted. | Large: machine integers of any width. |
| Sets and maps: `set<T>`, `{1, 2}`, `x in s`; `map<K, V>`, `map[1 := 2]`, `m[k]` | Accepted. | Large: new types and values, SMT arrays. |
| `current`, `fby(a, n, b)`, `#(...)`, `with`, array slices and `\|` | Rejected by Kind 2 too. | Nothing to do. |

Every row is probed in detail before it is built, as the rows before were.

### 7.23 M8 results: the small forms

**Kind 2's small forms work**: 62 probes give Kind 2's acceptance and verdicts,
except type ascription, which moved to the refinement types (below).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `a && b`, `a \|\| b`: bitwise and, or, of two machine integers of one type. They bind tighter than `*` and the comparisons, looser than the shifts, `&&` tighter than `\|\|`. On `bool` or `int` they are a type error. | Same. On a `bool`, E0003 with a fix to `and` or `or`, as for `!`; before M8 every `&&` was E0003. |
| `a ==> b`: `=>`, at its precedence. `when c then a else b`: `if`. Their operands, branches, have no `pre`, `->` or node call; functions are fine. | Same (E0210, as for `and then`). A postfix `when` still samples: `when a then b else c when c` samples the whole. |
| `check invariant p;`, `--%PROPERTY invariant p;` | `check p;`. |
| `param k: int;`, `param a, b: int;`: constants without a value; a value is a syntax error. | Same; the value is error E0002 with a note. |
| `(activate f every c initial default d1, d2 restart every r)(x)`, `(activate f every c restart every r)(x)`, `condact(c, (restart f every r)(x), d)` | Same, as the forms of section 7.18. Restarting twice is an error. |
| `(e : T)`: a call of a generated node whose input has type `T` (`lustreGenNodes.ml`). A subrange `T` gives a `TypeAscription` check, which slicing drops like any call that nothing checked reads; `pre` in `e` is unguarded. | Done (section 7.26). |

- **A merge case without a label** is reported once per case, with the note on
  how cases are written: since `when` can start an expression now, the error
  recovery would otherwise cascade.
- **Caveat 4 is wider than it said**: Kind 2's inductive step fails on any
  falsifiable property over machine integers narrower than 64 bits, not only on a
  division; the verdicts are right. Found while testing `&&`.
- **Z3 versions**: a test run outside `mise exec` used Homebrew's Z3 5.5.0, and one
  recorded verdict of the web examples changed its engine (still valid). The pinned
  5.4.1 gives the record; run tests through moon or `mise exec`.

### 7.24 M8 results: blocks of equations

**Kind 2's blocks work**, from its own desugaring (`lustreDesugarIfBlocks.ml`,
`lustreDesugarFrameBlocks.ml`): 47 probes of what is accepted and rejected, 15
traces of Kind 2's interpreter and 4 programs of verdicts agree, except one program
on which Kind 2 fails (`kind2-caveats.md`, entry 9).

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `if c then ... elsif d then ... else ... fi`: one equation per variable, `y = if c then a else if d then b else e`. Outside a frame, a variable is defined in every branch, also the implicit `else`. `if` blocks nest. | Same (E0008). |
| `when c then ... else ... end`, `cond \| c: ... \| d: ... otherwise: ... end`: lazy `if`s; every branch defines every variable, also in a frame; no state in the branches. | Same (E0008, E0210). |
| `frame (y, z) y = i; let ... tel`: a branch that leaves `y` undefined gives `i -> pre y`, or `pre y` without `i`; a variable of the header that the body leaves undefined is `i -> pre y`, or `pre y`; one that the body defines directly ignores `i`. The body and the initializations define only the header's variables; the initializations have no `pre` or `->`, but may call nodes; no frame in a function. Kind 2 warns "Uninitialized frame block variable" where the result reads an unguarded `pre`. | Same; the warning is W0009, at `frame`. |
| No assertion, property or `--%MAIN` in a block; no frame in another block; no `when` in an `if`, no `if` in a `when`. | Same (E0008). |
| `y, z = (a, b)` and `y, z = f(x)` in a branch; arrays by element (`a[i] = ...`), with other index names in other branches. | Same: a call with several outputs moves to new local variables (`y~1`) outside the block. |
| An array by element in one branch and whole in another fails (entry 9). | Read plainly: the whole array is indexed. |

- **Where**: the parser's lowering (`parser/src/kind2/blocks.rs`), since it is all
  syntax; nothing after the parser knows blocks. Each generated expression has a
  place of its own (a variable's `if` reaches from the block to the variable, a
  frame's `pre y` stands at `y` in the header), because later passes key facts by
  place; with one place for all, two variables' `pre`s were mixed up.
- **The unguarded `pre`** of the rule now lives in the AST
  (`Expr::unguarded_pres`), shared by W0205 and W0009. W0205 runs on the generated
  equations, as Kind 2's check does: a generated `pre y` is reported at `y` in the
  header, where Kind 2 reports it at `frame`.
- **Corpus**: `blocks.lus`, a thermostat with a `cond` block, a frame of counters and
  a `when` block; its 30-step trace agrees with Kind 2's interpreter, its properties
  are valid in both tools.
- **Differs**: a call with several outputs in a `when` block moves out of the block,
  so a node call there is not reported, where Kind 2 reports one.
- **CI**: besides the tests, CI now builds `lustre` for Linux, Windows and macOS on
  amd64 and arm64 (macOS amd64 is cross-compiled; tried locally), from a parser
  generated once.

### 7.25 M8 results: refinement types

**Refinement types work as in Kind 2**, which treats them as it treats subranges
(`lustreAstNormalizer.ml`): 32 probes and two test programs give Kind 2's verdicts,
property by property.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `subtype { v: T \| p }` wherever a type stands, and `x: T \| p` for one variable (not for several). A refinement of a refinement requires both; a record field's or an array element's refinement is required of `r.a`, `a[0]`, ... The predicate may read `pre`, functions and, for a variable's own type, other variables; that of a named type only its variable and constants. | Same (E0002, E0202). An array whose size is not known needs a quantified constraint: E0007 until quantifiers come (M8). |
| The inputs of the node analysed are assumed to satisfy theirs, and the outputs of a called imported node. Every other one is checked as a property `SubType`: the outputs and local variables of the node, the inputs, outputs and locals of every call, ghosts, and global constants. Unlike a subrange, no interval analysis narrows a check. Slicing leaves out a call that nothing checked reads, with its checks. | Same, as properties `x: Pos`. Kind 2 places the check of a local variable or a constant at `var` or `const`; here at its name. |

- **How** (`core/src/refine.rs`, before typechecking): for each variable, the
  predicate of its type with the variable written in place of the type's own; the
  results, `ast::Node::constraints`, are boolean expressions of the node, which the
  typechecker, the prover and the interpreter read like assertions and properties.
  So a `pre` in a predicate has its memory, a call its instance.
- **One predicate, many variables**: later passes key what they know of an
  expression by its place, so the second copy of a predicate gets a place of its
  own, in a copy of its text added to `Sources`. Two variables of `type Mono =
  subtype { v: int | true -> v >= pre v }` keep apart memories; Kind 2 agrees.
- **Corpus**: `refinements.lus`, with refinement types on inputs, outputs, a local
  variable and a called node; its 30-step trace agrees with Kind 2's interpreter, its
  six properties are valid in both tools.

### 7.26 M8 results: `any`, `choose` and type ascriptions

**All three read as in Kind 2**, which replaces each with a call of a node it
generates (`lustreGenNodes.ml`); `core/src/generated.rs` does the same, before the
refinement types. 37 probes, the test program `generated.lus` and the corpus program
`ascriptions.lus` (a 30-step trace) agree with Kind 2.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `any { v: T \| p }`: an imported node whose contract guarantees `p` of its output, of the variables `p` reads; another value in every step. A function has no `any`. | Same (E0210, with `choose` suggested). |
| `choose { v: T \| p }`: the same as an imported function, so the same value for the same inputs. `any@<T>` and `choose@<T>` take the predicate of a refinement type `T`, or none. | Same. |
| An imported function is an uninterpreted function: two calls with the same inputs give the same outputs, in every step. | Same, since this milestone (before, each call of an imported function was free, as for an imported node). IC3 then steps aside: Z3's Horn clause solver takes no uninterpreted function. |
| `(e : T)`: a function from an input of type `T` to an output of `T` without names, refinements and subranges. So `T` is checked of `e` as the input of a call, `TypeAscription` at the `(`, where a property reads it; nothing assumes it of the result. `x: T \| p` is no type here. | Same, the check named by the ascription as written: `"(x - 1 : Pos)"`. A named record or enumeration stays named. |

- **Generated names** stay out of sight: the checks of a generated node are reported
  at its caller's path, messages name `any`, `choose` or the type ascription, and
  the web app offers no generated node to run.
- **The interpreter runs no `any` and no `choose`**: Kind 2's interpreter asks the
  solver for a value that satisfies the guarantee; ours runs no imported node
  (section 7.14). A counterexample through one is not confirmed by the interpreter.
  A type ascription runs.
- **Where Kind 2 differs, also for plain calls**: its terms are simplified before
  slicing, so `check (x : T) >= 0 or true;` checks nothing of `T`, and
  `check f(x) >= 0 or true;` drops the checks of the call. Here the call stays, with
  its checks. Found with the probes of this milestone; to be matched, or listed,
  in M9.

### 7.27 M8 results: reachability properties

**`check reachable` and `provided` read as in Kind 2**: 26 probes, the test program
`reachable.lus` and its simulation agree with Kind 2, verdict for verdict, at the
same lines.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `check reachable p;`, also `--%PROPERTY reachable p;` and in a block comment: the property `not p`, whose counterexample is a run that reaches `p`. `reachable` with the step, or `unreachable`. | Same. The witness is shown and replayed by the interpreter, as a counterexample is. |
| `from 7`, `within 3`, `at 4`, `from 2 within 8`: a counter of the steps of the node's instance, from 0, added to the node; `not p or counter < 2 or counter > 8`. A clocked call counts its own steps. In a function, a bound is an error. | Same, the counter a memory of the encoding, made only where a bound reads it. In a function, E0210 at the bound. |
| `check p provided q;` (not in a block comment): the invariant `q => p` and the reachability of `q`, named `Guard of ...`, at `q`. `p` and `q` are each a `bool`. | Same; the guard is reported as `guard of "name"`. |
| An unreachable property, and an unreachable mode, is a failure: exit code 40. | Same: exit code 1. Before, an unreachable mode exited with 0. |
| `reachable`, `provided`, `from`, `within`, `at` are keywords. | Same. |

- **The simulation** reports the step that reaches a reachability property, or that
  none does; a run that reaches nothing breaks nothing. Kind 2's interpreter
  reports no properties.
- **Kind 2's own slips**, not repeated: its summary says `unreachable at step 1`
  for `at 0`, and warns twice about a `pre` in a guard.

### 7.28 M8 results: `opaque`, `transparent` and `assumption_vars`

**All three read as in Kind 2**: 30 probes and the test program `opaque.lus` agree
with Kind 2, verdict for verdict.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `opaque node f`: a call of `f` is a call of an imported node with `f`'s contract. Its guarantees, the subranges and refinement types of its outputs are assumed while its assumptions have held, its assumptions are checked at the call, and nothing inside it is checked. An opaque function is an uninterpreted function. `f` analysed itself, or simulated, runs its body. | Same. A counterexample through an opaque call that the interpreter, running the body, does not confirm is noted as such, not as an internal error. |
| An opaque node without a contract, and a transparent imported node, are errors. `transparent` is what a node is without either. | Same (E0002). |
| `assumption_vars x, y;` in the contract of a node names inputs and outputs for the assumption generation (`--assumption_gen`, off by default): no verdict changes. Another name, and `assumption_vars` in a contract declaration, are errors. | Same (E0202, E0216). |
| `opaque`, `transparent`, `assumption_vars` are keywords. | Same. |

- **Found on the way, for imported nodes too**: Kind 2 takes the subrange and the
  refinement type of an imported node's output as guarantees, which hold only while
  its assumptions have. We assumed the refinement type always, and the subrange
  never. Both now read as in Kind 2.
- **Z3 5.5.0** (Homebrew's) proves `Sprinting` in `Car.lus` 8-inductive, where the
  pinned 5.4.1 finds an invariant: the recorded verdicts hold for the pinned Z3,
  through `mise`.

### 7.29 M8 results: tuples and functional updates

**Both read as in Kind 2**, where Kind 2 reads them at all: 41 probes, the test
program `tuples.lus` and the corpus program `updates.lus` (a 30-step trace) agree
with Kind 2.

| Kind 2 3.0.0 | `kind2` dialect |
|---|---|
| `[int, bool]`, a tuple type; `'(x, true)`, a value of it; `t[0]`, an element, chosen by a constant in range. A tuple is one value: neither `(x, true)` nor a call with two outputs is one. | Same; the error for several values explains `'(...)`. In core, a tuple is a record whose fields are `0`, `1`, ..., which no identifier names, so it is stored, proved and shown as a record is; two tuple types with the same elements, a subrange read as `int`, are one. A trace writes a tuple `(1, true)`, and reads `'(1, true)` too. |
| `a[i := x]`, `r[f := x]`, `t[0 := x]`, and several, `a[i := x; j := y]`: a copy with these elements or fields changed. | Same. The parser cannot tell a field from an index; the typechecker resolves `f` to a field, so that it reads no variable. |
| The refinement type of a tuple's element is checked at the variable (`SubType`). | Same. |

- **Where Kind 2 fails, we give the verdict**: Kind 2 crashes on an update at an
  index that is not a constant, on several updates of an array in one bracket, on
  two updates one after the other (`a[1 := x][2 := y]`), and on an update inside
  an array of records; and it loses an update whose new value is an array
  (`a[1 := [x, x]]` keeps the old row). To be listed, or matched, in M9.
- **`with`**, which Kind 2 reserves, now points at the update.

## 8. Risks

- **R1: `antlr4rust` is not an official ANTLR target.** Its generator lives in a fork
  of ANTLR. It passed the M0 spike (section 7.1), which also found a working
  fallback. The `parser` API limits the damage if it has to be replaced.
- **R2: Z3 in the browser.** It works (section 7.7), but needs COOP and COEP headers,
  so a host must let us set them, and it is a 40 MB download. We also work around a
  race in z3-solver; a fix upstream, or a newer version, may change what we rely on.
- **R3: Parallel engines in the browser.** They need three instances of Z3, each with
  2 GiB of address space reserved (section 7.16). A browser or device that refuses
  the memory proves in sequence, about ten times slower on hard programs. A build of
  Z3 with less memory, or engines in workers of their own, would lower the cost.
- **R4: IC3 needs solver-specific features.** The invariant engine is Z3's own
  (Spacer, through Horn clauses), so with another solver only the templates and
  k-induction remain. An IC3 of our own would need unsat cores, for which the
  capability flags on the session exist.
- **R5: Compatibility drift.** Kind 2's language keeps changing. The compatibility
  rule is checked against one pinned Kind 2 version.
- **R6: Syntax-error quality from a generated parser.** ANTLR's default messages
  ("mismatched input … expecting …") are far below the bar in section 5.3. M1 closed
  most of the gap with its own error strategy and a grammar shaped for good errors
  (section 7.2). The strategy uses parts of `antlr4rust` that are public but not
  documented, and it copies six state-kind numbers that the crate keeps private. An
  update of the crate can break it; the parser tests would show that.

## 9. Open questions

1. Which Kind 2 version is the reference in the long run? The checks so far used
   3.0.0, the latest release. Its development branch already differs (`fby`).
2. How to run Kind 2 in CI as the oracle (M3). Planned answer (M9): CI runs
   without Kind 2, against Kind 2's answers recorded and checked in.
3. Should `prove` offer a Luke-style option that treats every boolean output of the
   main node as a property?
4. Project and binary name. `lustre` is a placeholder.
5. ~~Should the `kind2` dialect accept the forms where it is stricter than Kind 2
   today (section 7.3)?~~ Yes, by the compatibility rule: nodes without outputs
   since M5, hexadecimal integers in M8.
6. Under which terms may the web interface's examples be redistributed? They carry
   no licence notice. The repository is public since 2026-12-11, with them in
   `core/tests/corpus/kind2-web/`; the web app does not include them. Still to
   check.
7. `const` is accepted on outputs and local variables too, and ignored there. Find
   out what Kind 2 does and match it.
8. Does the MCP server (M12) wrap the CLI or call `core` directly? Over the CLI it
   is small, but `sim` and `prove` need JSON output first, it starts a process per
   call, and it needs the binary and a solver installed. On `core`, it shares the
   work of the language server (M11) and can keep a program analysed between calls.

## 10. References

- Kind 2: [repository](https://github.com/kind2-mc/kind2),
  [Lustre input](https://kind.cs.uiowa.edu/kind2_user_doc/2_input/1_lustre.html),
  [arrays](https://kind.cs.uiowa.edu/kind2_user_doc/2_input/2_arrays.html),
  [machine integers](https://kind.cs.uiowa.edu/kind2_user_doc/2_input/3_machine_ints.html),
  [syntax-test.lus](https://raw.githubusercontent.com/kind2-mc/kind2/develop/examples/syntax-test.lus)
- Lustre V6: [reference manual](https://www-verimag.imag.fr/DIST-TOOLS/SYNCHRONE/lustre-v6/doc/lv6-ref-man.pdf)
- Luke: [manual from the Iowa course](https://homepage.cs.uiowa.edu/~tinelli/classes/181/Spring10/luke.shtml)
- ANTLR Rust target: [antlr4rust](https://docs.rs/crate/antlr4rust/latest)
- moon: [v2 migration guide](https://moonrepo.dev/docs/migrate/2.0)
- Z3 in the browser: [z3-solver](https://npmjs.com/package/z3-solver)

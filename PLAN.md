# Lustre toolchain: plan

Status: M0 done, M1 next. Last updated 2026-12-04.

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
| Dialects | Several dialects can exist; each has feature flags | Luke, Kind 2 and Lustre V6 differ in details that users care about. |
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

A **dialect** is a named variant of Lustre, for example `kind2`. Each dialect has
**feature flags** that switch individual language rules on or off. The first dialect
is `kind2`; it is the default.

All dialects share one **V4 core** and extend it. Sharing happens at three levels:

1. **Grammar.** `LustreCore.g4` defines the core. Each dialect grammar imports it and
   adds or overrides rules (ANTLR grammar import).
2. **AST.** There is one AST. Dialect-specific constructs are extra variants.
3. **Semantics.** Each dialect lowers its constructs to one normalized IR. Everything
   after that point (interpreter, transition system, engines) knows nothing about
   dialects.

Feature flags do not change the grammar. The grammar accepts the permissive form, and
a gate pass after parsing reports what the active flags rule out. The user gets a
precise diagnostic that names the flag, not a generic syntax error.

What "off" means is defined per flag: a warning if the program still has a meaning
without the feature, an error if it does not.

Flags so far:

| Flag | Default in `kind2` | Effect when off |
|---|---|---|
| `nodes-without-inputs` | on | Warning on `node n() returns (...)`. The node is still accepted. |

Kind 2 accepts nodes without inputs but does nothing useful with them, so the
compatibility rule in section 4.3 does not cover verdicts for such nodes.

Each later extension (machine integers, contracts, …) gets its own flag when it lands.

How a later dialect would fit, as a check on the design (not planned work): Luke
treats `int` as a fixed bit width. A `luke` dialect would lower `int` to the machine
type of that width, and nothing after lowering would change.

### 4.2 The V4 core

Shared by every dialect:

- Declarations: `node`, `function`, `const`, `type` aliases, `include`
- Types: `bool`, `int`, `real`
- Temporal operators: `pre`, `->`, `fby`
- Boolean operators: `and`, `or`, `xor`, `not`, `=>`
- Comparison: `=`, `<>`, `<`, `<=`, `>`, `>=`
- Arithmetic: `+`, `-`, `*`, `div`, `mod` on `int`; `+`, `-`, `*`, `/` on `real`
- `if then else`, node calls, equations with several left-hand sides
- `assert`

Not in the core for now: clocks (`when`, `current`, `merge`), arrays, static recursion.

### 4.3 The `kind2` dialect

Compatibility rule: every program accepted by the `kind2` dialect with default flags
is a valid Kind 2 program, and both tools give the same verdict. We do not promise to
accept everything Kind 2 accepts.

Extensions over the core, in the order they are planned:

| Extension | Milestone |
|---|---|
| Properties: `check e;`, `--%PROPERTY e;`, `--%MAIN;` | M3 |
| Machine integers `int8` `int16` `int32` `int64` `uint8` `uint16` `uint32` `uint64`, with explicit conversions | M5 |
| Enums, records, arrays (no slices or concatenation, as in Kind 2) | M5 |
| Subrange types | M5 |
| Contracts: `assume`, `guarantee`, `mode`, contract nodes | M6 |

Undecided, to revisit after M6: `merge` / `activate` / `restart`, refinement types,
`any`, quantifiers, `frame` and `if` blocks, polymorphic nodes.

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

- a severity (error, warning) and a stable code such as `E0201` or `W0001`;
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

warning[W0001]: node `tick` has no inputs
  ┌─ counter.lus:1:6
  │
1 │ node tick() returns (n: int);
  │      ^^^^ declared without inputs
  │
  = note: flag `nodes-without-inputs` is off for dialect `kind2`
  = help: add an input, or pass `--feature nodes-without-inputs=on`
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
  mistakes such as `==` for `=`, `!=` for `<>`, a missing `;` and a missing `tel`.
  See risk R6.

### 5.4 Packages

**parser.** Holds `LustreCore.g4`, the dialect grammars and the generated Rust code.
Its public API is: source text and a dialect in, our AST and syntax diagnostics out.
No ANTLR type appears in that API. As the lowest package, it also defines the span
and diagnostic types and a pure text renderer for them; `core` re-exports these.
`moon run parser:generate` regenerates the code after a grammar change, and CI fails
if the checked-in code is stale. The generated code is checked in, so only people
who edit a grammar need Java. If `antlr4rust` fails us, the grammar can be generated
for another ANTLR target and linked into this package; nothing else changes. We do
not prepare for that now.

**core.** Everything in the pipeline after parsing. Must compile to WASM, so it does
no I/O and spawns no processes.

**cli.** Working name `lustre`.

```
lustre check <file>                      # parse, gate, typecheck
lustre sim   <file> --node N --input T   # run N on input trace T
lustre prove <file> [--node N] [--solver z3]
lustre explain <code>                    # long-form explanation of a diagnostic
common: --dialect kind2  --feature <flag>=<on|off>  --format text|json  --deny-warnings
```

**wasm.** Exposes `check`, `sim` and `prove` to JavaScript. `prove` takes a session
object from the host, so the host decides where solving happens. TypeScript types are
generated from the Rust types.

**web.** Editor with live diagnostics, a prove button, and a waveform view for
simulation traces and counterexamples. The WASM module and the solver run in a Web
Worker.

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
| M1 | Full V4 core grammar, AST, `kind2` dialect, feature gate with `nodes-without-inputs`. Diagnostic types, text renderer, parser error recovery, targeted syntax errors. | Core corpus parses; with the flag off, an input-less node gets the warning; a file with several syntax errors reports all of them. |
| M2 | Typechecker and interpreter. CLI `check` and `sim`. | Corpus traces match expected outputs. |
| M3 | Normalization, transition system, SMT layer, `SolverSession`, BMC and k-induction, subprocess backend, property syntax. CLI `prove`. | Verdicts match Kind 2 on the core corpus; all counterexamples replay. |
| M4 | WASM build and web app with in-browser solving. | A property is proved and a counterexample is shown, with no server. |
| M5 | Machine integers, enums, records, arrays, subranges. | Verdicts match Kind 2 on programs using them. |
| M6 | Contracts and compositional verification. | Verdicts match Kind 2 on contract examples. |
| M7 | IC3, invariant generation, more solvers, parallel engines, LSP. | To be scoped after M6. |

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

## 8. Risks

- **R1: `antlr4rust` is not an official ANTLR target.** Its generator lives in a fork
  of ANTLR. It passed the M0 spike (section 7.1), which also found a working
  fallback. The `parser` API limits the damage if it has to be replaced.
- **R2: Z3 in the browser.** It needs `SharedArrayBuffer`, so the site must send
  COOP and COEP headers, and the solver is a large download. This constrains hosting.
- **R3: Parallel engines.** Kind 2 runs engines as parallel processes. In the browser
  each would need its own worker and solver instance. Engines run one at a time
  until M7.
- **R4: IC3 needs solver-specific features** such as unsat cores and interpolation.
  The capability flags on the session exist for this. Not needed before M7.
- **R5: Compatibility drift.** Kind 2's language keeps changing. The compatibility
  rule is checked against one pinned Kind 2 version.
- **R6: Syntax-error quality from a generated parser.** ANTLR's default messages
  ("mismatched input … expecting …") are far below the bar in section 5.3. Reaching
  it needs a custom error strategy plus error rules in the grammar. M1 must show
  that `antlr4rust` exposes enough hooks for this; if it does not, that is a second
  reason to replace the parser behind its API.

## 9. Open questions

1. What exactly does Kind 2 do with a node that has no inputs? Pin it down in M1 and
   record it next to the flag.
2. What do `div` and `mod` return for negative operands in Kind 2? Match it and add
   corpus cases in M2.
3. Should `prove` offer a Luke-style option that treats every boolean output of the
   main node as a property?
4. Which Kind 2 version to pin as the oracle, and how to run it in CI.
5. Editor component for the web app: CodeMirror or Monaco. Decide in M4.
6. Project and binary name. `lustre` is a placeholder.
7. Which library renders diagnostics as text (candidates: `annotate-snippets`,
   `ariadne`, `miette`), or whether to write our own. Decide in M1.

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

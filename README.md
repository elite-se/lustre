# Lustre toolchain

Parse Lustre programs, run them, and prove safety properties about them. See
[PLAN.md](PLAN.md) for the design, the milestones and the open questions.

Status: milestone M3. `lustre check` parses and typechecks the core language,
`lustre sim` runs a node step by step, and `lustre prove` proves or refutes its
properties with an SMT solver.

## Packages

| Package | What it is |
|---|---|
| `parser/` | ANTLR grammars, generated parser, AST, syntax diagnostics (Rust) |
| `core/` | Dialects, typechecker, interpreter, SMT layer, proof engines (Rust) |
| `cli/` | The `lustre` command (Rust) |
| `wasm/` | WebAssembly bindings over `core` (Rust) |
| `web/` | Web app (React, Vite) |

## Setup

[mise](https://mise.jdx.dev) pins every tool in `mise.toml`: Rust, Node.js, pnpm,
moon and Java.

```sh
mise install
pnpm install
```

The commands below assume a shell with mise activated. Without activation, put
`mise exec --` in front of them.

## Tasks

[moon](https://moonrepo.dev) runs every task and caches the results.

```sh
moon run :build :test :lint :format   # in all packages
moon run parser:test                  # one task in one package
moon ci                               # what CI runs: only what a change affects
moon run web:dev                      # dev server for the web app
```

Rust code is linted with clippy and formatted with rustfmt. TypeScript is linted
with oxlint, formatted with oxfmt, and typechecked with `tsc` (`web:typecheck`).

Try the CLI:

```sh
cargo run -p lustre-cli -- check core/tests/corpus/edge.lus
cargo run -p lustre-cli -- check core/tests/ui/several-errors-in-one-file.lus
cargo run -p lustre-cli -- explain E0208
```

Prove the properties of a node. This runs `z3`, which mise installs:

```sh
cargo run -p lustre-cli -- prove core/tests/corpus/counter.lus
cargo run -p lustre-cli -- prove cli/tests/data/count.lus      # a counterexample
```

Run a node on a table of inputs, one column per input and one row per step:

```sh
printf 'toggle,clear\nfalse,false\ntrue,false\nfalse,false\n' > inputs.csv
cargo run -p lustre-cli -- sim core/tests/corpus/stopwatch.lus --node stopwatch --input inputs.csv
```

## Diagnostics

Every error and warning has a code, and `lustre explain <code>` describes it.
`core/tests/ui/` holds one small program per case, next to a snapshot of what
the user sees. After an intended change to a message, regenerate the snapshots
and review the diff:

```sh
BLESS=1 cargo test -p lustre-core --test ui
```

`core/tests/corpus/` holds valid programs and, next to them, recorded runs
(`PROGRAM.NODE.trace.csv`) that a test replays. They were compared with Kind 2's
interpreter when they were recorded.

`core/tests/corpus/kind2-web/` holds the 40 examples of the Kind 2 web
interface, a record of which ones the toolchain accepts, and a 300-step trace
for each node of those. See the README in that directory.

## Changing a grammar

The grammars are in `parser/grammar/`. The Rust code generated from them is
checked in under `parser/src/generated/`. After a grammar change, regenerate it
and commit the result:

```sh
moon run parser:generate
```

This is the only step that needs Java. The script downloads the ANTLR tool on
first use and verifies its checksum. CI fails if the checked-in code does not
match the grammars.

# Lustre toolchain

Parse Lustre programs, run them, and prove safety properties about them. See
[PLAN.md](PLAN.md) for the design, the milestones and the open questions.

Status: milestone M1. The parser handles the core language, and `lustre check`
reports syntax errors and uses of switched-off dialect features. Nothing is
typechecked or proved yet.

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
cargo run -p lustre-cli -- explain E0003
```

## Diagnostics

Every error and warning has a code, and `lustre explain <code>` describes it.
`core/tests/ui/` holds one small program per case, next to a snapshot of what
the user sees. After an intended change to a message, regenerate the snapshots
and review the diff:

```sh
BLESS=1 cargo test -p lustre-core --test ui
```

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

// Runs the WebAssembly build under Node.js, with Z3 compiled to WebAssembly as
// the solver: the same code path as in the browser.
import { readFileSync } from "node:fs";

import { init as initZ3, killThreads } from "z3-solver";
import { afterAll, beforeAll, expect, test } from "vitest";

import { check, explain, load, prove, simulate, type SolverSession } from "./index.ts";
import { z3Sessions } from "./z3.ts";

const counter = `
node counter(tick: bool) returns (n: int);
let
  n = 0 -> if tick then pre n + 1 else pre n;
  check "small" n < 2;
  check "never negative" n >= 0;
tel
`;

let z3: Awaited<ReturnType<typeof initZ3>>;
let openSession: () => SolverSession;

beforeAll(async () => {
  await load(readFileSync(new URL("../pkg/lustre_wasm_bg.wasm", import.meta.url)));
  z3 = await initZ3();
  openSession = z3Sessions(z3);
});

afterAll(() => {
  // Z3's worker threads would keep the process alive.
  killThreads(z3.em);
});

test("check reports a syntax error with its place and fix", () => {
  const result = check("node n(x: int) returns (y: int);\nlet\n  y = x\ntel\n");
  expect(result.nodes).toEqual([]);
  const [diagnostic] = result.diagnostics;
  expect(diagnostic.code).toBe("E0002");
  expect(diagnostic.primary.place).toMatchObject({ line: 3, column: 8 });
  expect(diagnostic.fixes[0].edits[0].replacement).toBe(";");
});

test("places count UTF-16 for the editor", () => {
  // `é` is two bytes in UTF-8 and one unit in UTF-16.
  const result = check("-- é\nnode n(x: int) returns (y: int); let y = x tel");
  const place = result.diagnostics[0].primary.place;
  expect(place.start - place.startUtf16).toBe(1);
});

test("check describes the nodes", () => {
  const result = check(counter);
  expect(result.diagnostics).toEqual([]);
  expect(result.rootNodes).toEqual(["counter"]);
  expect(result.nodes[0].inputs).toEqual([{ name: "tick", type: "bool", constant: false }]);
});

test("simulate runs a node on a table of inputs", () => {
  const run = simulate(counter, "counter", "tick\ntrue\nfalse\ntrue\n");
  expect(run.trace.columns).toEqual([
    { name: "tick", type: "bool", role: "input" },
    { name: "n", type: "int", role: "output" },
  ]);
  // Booleans are booleans; numbers are exact, so they are text.
  expect(run.trace.steps).toEqual([
    [true, "0"],
    [false, "0"],
    [true, "1"],
  ]);
  expect(run.properties.map((property) => property.violatedAt)).toEqual([null, null]);
});

test("simulate needs a number of steps for a node without inputs", () => {
  const ticker = "node t() returns (n: int); let n = 0 -> pre n + 1; tel";
  expect(() => simulate(ticker, "t", "")).toThrow(/number of steps/);
  expect(simulate(ticker, "t", "", { steps: 3 }).trace.steps).toEqual([["0"], ["1"], ["2"]]);
});

test("prove refutes one property and proves the other, with Z3 in WebAssembly", async () => {
  const outcomes = await prove(counter, openSession);
  expect(outcomes.map((outcome) => [outcome.name, outcome.verdict.kind])).toEqual([
    ["small", "falsified"],
    ["never negative", "valid"],
  ]);
  const falsified = outcomes[0].verdict;
  if (falsified.kind !== "falsified") throw new Error("unreachable");
  expect(falsified.step).toBe(2);
  expect(falsified.replay).toBe("confirmed");
  expect(falsified.trace.columns.map((column) => column.name)).toEqual(["tick", "n"]);
  expect(falsified.trace.steps.at(-1)).toEqual([true, "2"]);
});

test("prove closes every session it opens", async () => {
  let opened = 0;
  let closed = 0;
  const counting = () => {
    opened += 1;
    const session = openSession();
    return {
      exchange: session.exchange,
      close: () => {
        closed += 1;
        session.close();
      },
    };
  };
  await prove(counter, counting);
  expect(opened).toBe(2);
  expect(closed).toBe(2);
});

test("prove handles a program that calls a node", async () => {
  // Calls give solver names with `/` and `@`. Before the session code kept
  // its commands on the heap, a browser saw garbled commands here.
  const source = readFileSync(new URL("../../core/tests/corpus/counter.lus", import.meta.url), "utf8");
  const outcomes = await prove(source, openSession);
  expect(outcomes.map((outcome) => outcome.verdict.kind)).toEqual(["valid", "valid"]);
});

test("sessions survive long commands back to back", async () => {
  const session = openSession();
  try {
    expect(await session.exchange("(set-option :print-success true)")).toBe("success\n");
    for (let index = 0; index < 200; index++) {
      const name = `|instance/node@${index}.variable@${index}|`.padEnd(300, " ");
      expect(await session.exchange(`(declare-const ${name} Int)`)).toBe("success\n");
    }
  } finally {
    session.close();
  }
});

test("explain returns the long form of a code", () => {
  expect(explain("E0208")).toMatch(/depends on its own value/);
  expect(explain("E9999")).toBeUndefined();
});

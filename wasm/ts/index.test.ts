// Runs the WebAssembly build under Node.js, with Z3 compiled to WebAssembly as
// the solver: the same code path as in the browser.
import { readFileSync } from "node:fs";

import { init as initZ3, killThreads } from "z3-solver";
import { afterAll, beforeAll, expect, test } from "vitest";

import {
  check,
  explain,
  load,
  prove,
  recordSessions,
  simulate,
  stateGraph,
  stateMachine,
  type OpenSession,
} from "./index.ts";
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
// Two more instances, for the engines to run at once.
let others: Awaited<ReturnType<typeof initZ3>>[] = [];
let openSession: OpenSession;

beforeAll(async () => {
  await load(readFileSync(new URL("../pkg/lustre_wasm_bg.wasm", import.meta.url)));
  z3 = await initZ3();
  openSession = z3Sessions(z3);
});

afterAll(() => {
  // Z3's worker threads would keep the process alive.
  for (const instance of [z3, ...others]) killThreads(instance.em);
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

test("include reads another program, and places name the program they are in", () => {
  const main =
    'include "lib.lus"\nnode main(x: int) returns (y: int);\nlet\n  y = twice(x);\ntel\n';
  const lib = "node twice(x: int) returns (y: int);\nlet\n  y = x + true;\ntel\n";
  const settings = { name: "main", files: { lib } };
  const result = check(main, settings);
  const [diagnostic] = result.diagnostics;
  expect(diagnostic.code).toBe("E0201");
  expect(diagnostic.primary.place).toMatchObject({ file: "lib", line: 3, column: 9, start: 49 });

  const fixed = check(main, { name: "main", files: { lib: lib.replace("true", "x") } });
  expect(fixed.diagnostics).toEqual([]);
  expect(fixed.rootNodes).toEqual(["main"]);

  const missing = check(main, { name: "main" });
  expect(missing.diagnostics[0].message).toBe("cannot read `lib.lus`");
  expect(missing.diagnostics[0].notes).toEqual(["no program named `lib.lus` or `lib` is open"]);
});

test("check describes the nodes", () => {
  const result = check(counter);
  expect(result.diagnostics).toEqual([]);
  expect(result.rootNodes).toEqual(["counter"]);
  expect(result.nodes[0].inputs).toEqual([
    { name: "tick", type: "bool", shape: { kind: "bool" }, constant: false },
  ]);
});

test("simulate runs a node on a table of inputs", () => {
  const run = simulate(counter, "counter", "tick\ntrue\nfalse\ntrue\n");
  expect(run.trace.columns).toEqual([
    { name: "tick", type: "bool", shape: { kind: "bool" }, role: "input" },
    { name: "n", type: "int", shape: { kind: "int" }, role: "output" },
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
  const counting: OpenSession = (node, role) => {
    opened += 1;
    const session = openSession(node, role);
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

test("in parallel, the engines run on instances of their own and close every session", async () => {
  others = [await initZ3(), await initZ3()];
  const pool = z3Sessions([z3, ...others]);
  const roles: string[] = [];
  let closed = 0;
  const counting: OpenSession = (node, role) => {
    roles.push(role);
    const session = pool(node, role);
    return {
      exchange: session.exchange,
      close: () => {
        closed += 1;
        session.close();
      },
    };
  };
  // Not k-inductive on its own; an invariant proves it.
  const climb = `
node climb(up: bool) returns (x: int);
let
  x = 0 -> if up then pre x + 1 else pre x;
  check "never -5" x <> -5;
tel
`;
  const outcomes = await prove(climb, counting, { parallel: true });
  expect(outcomes.map((outcome) => outcome.verdict.kind)).toEqual(["valid"]);
  expect(roles).toContain("invariant");
  expect(closed).toBe(roles.length);
});

test("prove handles a program that calls a node", async () => {
  // Calls give solver names with `/` and `@`. Before the session code kept
  // its commands on the heap, a browser saw garbled commands here.
  const source = readFileSync(
    new URL("../../core/tests/corpus/counter.lus", import.meta.url),
    "utf8",
  );
  const outcomes = await prove(source, openSession);
  expect(outcomes.map((outcome) => outcome.verdict.kind)).toEqual(["valid", "valid"]);
});

const light = `
type color = enum { red, amber, green };

node light(go: bool) returns (c: color);
let
  c = red -> if go then (if pre c = red then amber else green) else red;
  check "never green" c <> green;
tel
`;

test("an enumeration carries its values, as inputs, columns and counterexample values", async () => {
  const result = check(light);
  expect(result.diagnostics).toEqual([]);
  expect(result.nodes[0].outputs).toEqual([
    {
      name: "c",
      type: "color",
      shape: { kind: "enum", variants: ["red", "amber", "green"] },
      constant: false,
    },
  ]);
  const run = simulate(light, "light", "go\ntrue\ntrue\ntrue\n");
  expect(run.trace.columns[1]).toMatchObject({
    name: "c",
    shape: { kind: "enum", variants: ["red", "amber", "green"] },
  });
  expect(run.trace.steps.map((values) => values[1])).toEqual(["red", "amber", "green"]);
  expect(run.properties[0]).toMatchObject({ name: "never green", violatedAt: 2 });

  // The solver sees the enumeration as a datatype.
  const [outcome] = await prove(light, openSession);
  if (outcome.verdict.kind !== "falsified")
    throw new Error(`not falsified: ${outcome.verdict.kind}`);
  expect(outcome.verdict.replay).toBe("confirmed");
  expect(outcome.verdict.trace.steps.map((values) => values[1])).toEqual(["red", "amber", "green"]);
});

test("a record crosses as a shape, a value in the trace and a counterexample, with Z3", async () => {
  const source = `
type point = struct { x, y: int };

node walk(d: point) returns (p: point);
let
  p = point { x = 0; y = 0 } -> point { x = pre p.x + d.x; y = pre p.y + d.y };
  check "stays home" p.x = 0;
tel
`;
  const result = check(source);
  expect(result.diagnostics).toEqual([]);
  expect(result.nodes[0].inputs[0].shape).toEqual({
    kind: "record",
    fields: [
      { name: "x", shape: { kind: "int" } },
      { name: "y", shape: { kind: "int" } },
    ],
  });
  const run = simulate(source, "walk", "d\n{x = 1; y = 2}\n{x = 3; y = 4}\n");
  expect(run.trace.steps.map((values) => values[1])).toEqual(["{x = 0; y = 0}", "{x = 3; y = 4}"]);

  const [outcome] = await prove(source, openSession);
  if (outcome.verdict.kind !== "falsified")
    throw new Error(`not falsified: ${outcome.verdict.kind}`);
  expect(outcome.verdict.replay).toBe("confirmed");
  expect(outcome.verdict.trace.steps[1][1]).toMatch(/^\{x = -?[1-9]\d*; y = -?\d+\}$/);
});

test("a subrange is assumed of an input and checked of an output, with Z3", async () => {
  const source = `
node gear(shift: subrange [-1, 1] of int) returns (g: subrange [1, 4] of int);
let
  g = 1 -> pre g + shift;
tel
`;
  const result = check(source);
  expect(result.diagnostics).toEqual([]);
  expect(result.nodes[0].inputs[0].shape).toEqual({ kind: "subrange", low: "-1", high: "1" });

  const run = simulate(source, "gear", "shift\n1\n5\n");
  expect(run.failedAssertions).toMatchObject([{ name: "shift in [-1, 1]", step: 1 }]);
  expect(run.properties).toMatchObject([{ name: "g in [1, 4]", violatedAt: 1 }]);

  const [outcome] = await prove(source, openSession);
  expect(outcome.name).toBe("g in [1, 4]");
  if (outcome.verdict.kind !== "falsified")
    throw new Error(`not falsified: ${outcome.verdict.kind}`);
  expect(outcome.verdict.replay).toBe("confirmed");
  // The counterexample keeps the input in its range.
  for (const values of outcome.verdict.trace.steps) {
    expect(Math.abs(Number(values[0]))).toBeLessThanOrEqual(1);
  }
});

test("a contract is proved: guarantees, modes and their reachability, with Z3", async () => {
  const source = `
contract clampSpec(x: int) returns (y: int);
let
  assume x > -100;
  guarantee "bounded" y <= 10;
  mode high (require x > 10; ensure y = 10;);
  mode low (require x <= 10; ensure y = x;);
  mode impossible (require x < -100;);
tel

node clamp(x: int) returns (y: int);
(*@contract import clampSpec(x) returns (y); *)
let
  y = if x > 10 then 10 else x;
tel
`;
  expect(check(source).diagnostics).toEqual([]);
  const outcomes = await prove(source, openSession);
  const summary = outcomes.map((outcome) => [
    outcome.kind.kind,
    outcome.name,
    outcome.contractAlone,
    outcome.verdict.kind,
  ]);
  expect(summary).toContainEqual(["guarantee", "bounded", false, "valid"]);
  expect(summary).toContainEqual(["ensure", null, false, "valid"]);
  expect(summary).toContainEqual(["modeReachable", null, false, "reachable"]);
  expect(summary).toContainEqual(["modeReachable", null, false, "unreachable"]);
  expect(summary).toContainEqual(["oneModeActive", null, true, "valid"]);
  expect(outcomes[0].contract).toBe("contract `clampSpec`");

  const run = simulate(source, "clamp", "x\n3\n50\n-200\n");
  expect(run.properties.map((property) => property.kind.kind)).toEqual([
    "guarantee",
    "ensure",
    "ensure",
  ]);
  expect(run.failedAssertions).toMatchObject([{ step: 2, contract: true }]);
});

test("the state machine inlines calls and names the next state with a prime", () => {
  const source = readFileSync(
    new URL("../../core/tests/corpus/counter.lus", import.meta.url),
    "utf8",
  );
  const machine = stateMachine(source, "counter_observer");
  expect(machine.instances).toEqual([{ name: "counter#1", node: "counter", call: "20:15" }]);
  expect(machine.variables[0]).toEqual({ name: "reset", type: "bool", kind: "input", note: null });
  expect(machine.transition).toContain("counter#1.prev' = counter#1.n");
});

test("the state graph lists the reachable states and the inputs between them, with Z3", async () => {
  const graph = await stateGraph(light, "light", openSession);
  expect(graph.incomplete).toBeNull();
  expect(graph.states.map((state) => state.remembered)).toEqual([
    [{ name: "c", value: "red" }],
    [{ name: "c", value: "amber" }],
    [{ name: "c", value: "green" }],
  ]);
  expect(graph.transitions).toContainEqual({ from: 0, to: 1, guard: "go" });
  expect(graph.transitions).toContainEqual({ from: null, to: 0, guard: "" });
});

test("a recording keeps what the prover sent and Z3 answered, and Z3 runs it again", async () => {
  const recording = recordSessions(openSession, "Z3");
  const [outcome] = await prove(light, recording.open);
  expect(outcome.verdict.kind).toBe("falsified");
  const transcript = recording.text();
  expect(transcript).toContain("; ---- node `light`, base case");
  expect(transcript).toContain("; ---- node `light`, inductive step");
  expect(transcript).toContain(
    '; base case, step 2, property 1 "never green": sat means the property is false in step 2 of a run',
  );
  // The counterexample: the prover asked for the values, and Z3 gave them.
  expect(transcript).toMatch(/\(check-sat\)\n; sat/);
  expect(transcript).toMatch(/\(get-value \(\|light\.go@0\|/);
  expect(transcript).toContain("; (set-option :print-success true)");

  const session = openSession("light", "base");
  const replayed = await session.exchange(transcript);
  session.close();
  expect(replayed).not.toContain("error");
});

test("sessions survive long commands back to back", async () => {
  const session = openSession("n", "base");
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

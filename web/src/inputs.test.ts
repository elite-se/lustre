import { expect, test } from "vitest";

import type { NodeInfo } from "./engine";
import { editKey, inputRows, signals, toCsv } from "./inputs";

const node: NodeInfo = {
  name: "n",
  inputs: [
    { name: "b", type: "bool", shape: { kind: "bool" }, constant: false },
    { name: "i", type: "int", shape: { kind: "int" }, constant: false },
    { name: "r", type: "real", shape: { kind: "real" }, constant: false },
    { name: "k", type: "int", shape: { kind: "int" }, constant: true },
  ],
  outputs: [],
};

test("generated inputs have the right types and stay the same", () => {
  const rows = inputRows(node, 5, 0, {});
  expect(rows).toHaveLength(5);
  for (const [b, i, r] of rows) {
    expect(typeof b).toBe("boolean");
    expect(Number.isInteger(Number(i))).toBe(true);
    expect(r).toMatch(/^-?\d+\.\d\d$/);
  }
  expect(inputRows(node, 5, 0, {})).toEqual(rows);
  // A longer run keeps the steps it had.
  expect(inputRows(node, 8, 0, {}).slice(0, 5)).toEqual(rows);
  // A new generation draws new values.
  expect(inputRows(node, 5, 1, {})).not.toEqual(rows);
});

test("a generated value of an enumeration is one of its values", () => {
  const colors = ["red", "amber", "green"];
  const lamp: NodeInfo = {
    name: "lamp",
    inputs: [
      { name: "c", type: "color", shape: { kind: "enum", variants: colors }, constant: false },
    ],
    outputs: [],
  };
  const values = inputRows(lamp, 40, 0, {}).map((row) => row[0]);
  for (const value of values) expect(colors).toContain(value);
  // Forty draws from three values reach all of them.
  expect(new Set(values).size).toBe(3);
});

test("a generated machine integer is in the range of its type", () => {
  const bytes: NodeInfo = {
    name: "bytes",
    inputs: [
      {
        name: "s",
        type: "int8",
        shape: { kind: "machine", signed: true, bits: 8 },
        constant: false,
      },
      {
        name: "u",
        type: "uint16",
        shape: { kind: "machine", signed: false, bits: 16 },
        constant: false,
      },
    ],
    outputs: [],
  };
  for (const [s, u] of inputRows(bytes, 30, 0, {})) {
    expect(Number(s)).toBeGreaterThanOrEqual(-128);
    expect(Number(s)).toBeLessThanOrEqual(127);
    expect(Number(u)).toBeGreaterThanOrEqual(0);
  }
});

test("a generated array has the size of its type, or of the constant input it names", () => {
  const slide: NodeInfo = {
    name: "slide",
    inputs: [
      { name: "n", type: "int", shape: { kind: "int" }, constant: true },
      {
        name: "fixed",
        type: "bool^2",
        shape: { kind: "array", element: { kind: "bool" }, size: "2" },
        constant: false,
      },
      {
        name: "window",
        type: "int^n",
        shape: { kind: "array", element: { kind: "int" }, size: "n" },
        constant: false,
      },
    ],
    outputs: [],
  };
  for (const [n, fixed, window] of inputRows(slide, 5, 0, {})) {
    expect(String(fixed)).toMatch(/^\[(true|false), (true|false)\]$/);
    expect(String(window).split(",")).toHaveLength(Number(n));
  }
});

test("a generated record has every field, with values of its type", () => {
  const robot: NodeInfo = {
    name: "robot",
    inputs: [
      {
        name: "c",
        type: "command",
        shape: {
          kind: "record",
          fields: [
            { name: "turn", shape: { kind: "bool" } },
            { name: "to", shape: { kind: "enum", variants: ["north", "south"] } },
            { name: "steps", shape: { kind: "array", element: { kind: "int" }, size: "2" } },
          ],
        },
        constant: false,
      },
    ],
    outputs: [],
  };
  for (const [c] of inputRows(robot, 10, 0, {})) {
    expect(c).toMatch(/^\{turn = (true|false); to = (north|south); steps = \[-?\d+, -?\d+\]\}$/);
  }
});

test("a generated subrange value lies in its range", () => {
  const gear: NodeInfo = {
    name: "gear",
    inputs: [
      { name: "n", type: "int", shape: { kind: "int" }, constant: true },
      {
        name: "shift",
        type: "subrange [-1, 1] of int",
        shape: { kind: "subrange", low: "-1", high: "1" },
        constant: false,
      },
      {
        name: "upTo",
        type: "subrange [0, n] of int",
        shape: { kind: "subrange", low: "0", high: "n" },
        constant: false,
      },
      { name: "k", type: "int", shape: { kind: "int" }, constant: false },
      {
        name: "belowK",
        type: "subrange [*, k] of int",
        shape: { kind: "subrange", low: null, high: "k" },
        constant: false,
      },
      {
        name: "from",
        type: "subrange [5, *] of int",
        shape: { kind: "subrange", low: "5", high: null },
        constant: false,
      },
    ],
    outputs: [],
  };
  const rows = inputRows(gear, 40, 0, {});
  for (const [n, shift, upTo, k, belowK, from] of rows) {
    // An input that bounds a subrange changes from step to step.
    expect(Number(belowK)).toBeLessThanOrEqual(Number(k));
    expect([-1, 0, 1]).toContain(Number(shift));
    expect(Number(upTo)).toBeGreaterThanOrEqual(0);
    expect(Number(upTo)).toBeLessThanOrEqual(Number(n));
    expect(Number(from)).toBeGreaterThanOrEqual(5);
  }
  expect(new Set(rows.map((row) => row[1])).size).toBe(3);
  expect(new Set(rows.map((row) => row[3])).size).toBeGreaterThan(1);
});

test("an input of an abstract type gets no generated value", () => {
  const opaque: NodeInfo = {
    name: "opaque",
    inputs: [{ name: "h", type: "handle", shape: { kind: "other" }, constant: false }],
    outputs: [],
  };
  expect(inputRows(opaque, 2, 0, {})).toEqual([[""], [""]]);
});

test("a constant input has one value in every step", () => {
  const values = inputRows(node, 6, 0, {}).map((row) => row[3]);
  expect(new Set(values).size).toBe(1);
});

test("edits replace generated values, in one step or, for a constant, in all", () => {
  const edits = {
    [editKey("n", node.inputs[0], 2)]: true,
    [editKey("n", node.inputs[3], 4)]: "7",
  };
  const rows = inputRows(node, 5, 0, edits);
  expect(rows[2][0]).toBe(true);
  expect(rows.map((row) => row[3])).toEqual(["7", "7", "7", "7", "7"]);
});

test("inputs become CSV", () => {
  expect(toCsv(node, [[true, "1", "0.50", "3"]])).toBe("b,i,r,k\ntrue,1,0.50,3\n");
});

test("signals turn a trace into one series per variable", () => {
  expect(
    signals({
      columns: [
        { name: "tick", type: "bool", shape: { kind: "bool" }, role: "input" },
        { name: "n", type: "int", shape: { kind: "int" }, role: "output" },
      ],
      steps: [
        [true, "0"],
        [false, null],
      ],
    }),
  ).toEqual([
    { name: "tick", type: "bool", shape: { kind: "bool" }, role: "input", values: [true, false] },
    { name: "n", type: "int", shape: { kind: "int" }, role: "output", values: ["0", null] },
  ]);
});

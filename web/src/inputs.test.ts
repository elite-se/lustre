import { expect, test } from "vitest";

import { randomInputs, signals } from "./inputs";

test("random inputs have one column per input and one row per step", () => {
  let seed = 0;
  const random = () => (seed = (seed * 9301 + 49297) % 233280) / 233280;
  const csv = randomInputs(
    {
      name: "n",
      inputs: [
        { name: "b", type: "bool" },
        { name: "i", type: "int" },
        { name: "r", type: "real" },
      ],
      outputs: [],
    },
    5,
    random,
  );
  const lines = csv.trim().split("\n");
  expect(lines[0]).toBe("b,i,r");
  expect(lines).toHaveLength(6);
  for (const line of lines.slice(1)) {
    const [b, i, r] = line.split(",");
    expect(["true", "false"]).toContain(b);
    expect(Number.isInteger(Number(i))).toBe(true);
    expect(r).toMatch(/^-?\d+\.\d\d$/);
  }
});

test("signals turn a trace into one series per variable", () => {
  expect(
    signals({
      columns: [
        { name: "tick", type: "bool", role: "input" },
        { name: "n", type: "int", role: "output" },
      ],
      steps: [
        [true, "0"],
        [false, null],
      ],
    }),
  ).toEqual([
    { name: "tick", type: "bool", role: "input", values: [true, false] },
    { name: "n", type: "int", role: "output", values: ["0", null] },
  ]);
});

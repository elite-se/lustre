import type { NodeInfo, Trace } from "./engine";

/** Random values for every input of `node`, one row per step, as CSV. */
export function randomInputs(node: NodeInfo, steps: number, random = Math.random): string {
  const value = (type: string): string => {
    if (type === "bool") return random() < 0.5 ? "true" : "false";
    if (type === "int") return String(Math.floor(random() * 21) - 10);
    if (type === "real") return (Math.round(random() * 400 - 200) / 20).toFixed(2);
    return "";
  };
  const lines = [node.inputs.map((input) => input.name).join(",")];
  for (let step = 0; step < steps; step++) {
    lines.push(node.inputs.map((input) => value(input.type)).join(","));
  }
  return lines.join("\n") + "\n";
}

/** A trace as one series of values per variable. */
export function signals(trace: Trace): Signal[] {
  return trace.columns.map((column, index) => ({
    ...column,
    values: trace.steps.map((values) => values[index]),
  }));
}

export interface Signal {
  name: string;
  type: string;
  role: "input" | "output" | "local";
  values: (boolean | string | null)[];
}

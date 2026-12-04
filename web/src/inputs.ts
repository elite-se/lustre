import type { NodeInfo, Param, Trace } from "./engine";

/** An input value as the user sees and edits it: a boolean, or number text. */
export type Cell = boolean | string;

/** Edits the user made, by `editKey`. */
export type Edits = Record<string, Cell>;

/**
 * Where an edit is kept. An input declared `const` has one value for the whole
 * run, so its edits do not depend on the step.
 */
export function editKey(node: string, input: Param, step: number): string {
  return input.constant ? `${node}/${input.name}` : `${node}/${input.name}/${step}`;
}

/**
 * The inputs of `node` for `steps` steps: the user's edits, and otherwise
 * generated values. Generation is seeded, so the same values come back on every
 * render and a longer run keeps the steps it had. A new `generation` draws new
 * values.
 */
export function inputRows(
  node: NodeInfo,
  steps: number,
  generation: number,
  edits: Edits,
): Cell[][] {
  return Array.from({ length: steps }, (_, step) =>
    node.inputs.map((input) => {
      const edited = edits[editKey(node.name, input, step)];
      if (edited !== undefined) return edited;
      // A constant input takes the value of the first step everywhere.
      const at = input.constant ? 0 : step;
      return generated(input, `${node.name}/${input.name}/${generation}/${at}`);
    }),
  );
}

/** The inputs as CSV, as `simulate` reads them. */
export function toCsv(node: NodeInfo, rows: Cell[][]): string {
  const lines = [node.inputs.map((input) => input.name).join(",")];
  for (const row of rows) lines.push(row.map(String).join(","));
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
  variants?: string[];
  role: "input" | "output" | "local";
  values: (boolean | string | null)[];
}

function generated({ type, variants }: Param, seed: string): Cell {
  const random = uniform(seed);
  if (variants) return variants[Math.floor(random * variants.length)];
  if (type === "bool") return random < 0.5;
  if (type === "int") return String(Math.floor(random * 21) - 10);
  // Machine integers: small numbers too, in range.
  if (/^int(8|16|32|64)$/.test(type)) return String(Math.floor(random * 21) - 10);
  if (/^uint(8|16|32|64)$/.test(type)) return String(Math.floor(random * 21));
  if (type === "real") return (Math.round(random * 400 - 200) / 20).toFixed(2);
  return "";
}

/** A number in [0, 1) that depends only on `seed`: FNV-1a, then one round of mulberry32. */
function uniform(seed: string): number {
  let hash = 0x811c9dc5;
  for (let index = 0; index < seed.length; index++) {
    hash = Math.imul(hash ^ seed.charCodeAt(index), 0x01000193);
  }
  let t = (hash + 0x6d2b79f5) | 0;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

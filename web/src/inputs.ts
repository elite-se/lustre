import type { NodeInfo, Param, ShapeReport, Trace } from "./engine";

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
  // A constant input that sizes an array, `int^n`, is a small positive number.
  const sizes = new Set(
    [...node.inputs, ...node.outputs].flatMap((param) => sizeNames(param.shape)),
  );
  return Array.from({ length: steps }, (_, step) => {
    const row: Cell[] = [];
    node.inputs.forEach((input) => {
      const edited = edits[editKey(node.name, input, step)];
      if (edited !== undefined) {
        row.push(edited);
        return;
      }
      // A constant input takes the value of the first step everywhere.
      const at = input.constant ? 0 : step;
      // An array may take its size from a constant input before it: `int^n`.
      const sizeOf = (name: string) => {
        const index = node.inputs.findIndex((other) => other.name === name && other.constant);
        return index >= 0 && index < row.length ? Number(row[index]) : NaN;
      };
      const seed = `${node.name}/${input.name}/${generation}/${at}`;
      if (input.constant && input.shape.kind === "int" && sizes.has(input.name)) {
        row.push(String(1 + Math.floor(uniform(seed) * 8)));
        return;
      }
      const value = generated(input.shape, seed, sizeOf);
      row.push(value === undefined ? "" : value);
    });
    return row;
  });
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
  shape: ShapeReport;
  role: "input" | "output" | "local";
  values: (boolean | string | null)[];
}

/** The names of the constant inputs that give the size of an array in `shape`. */
function sizeNames(shape: ShapeReport): string[] {
  switch (shape.kind) {
    case "array":
      return [...(/^\w+$/.test(shape.size) ? [shape.size] : []), ...sizeNames(shape.element)];
    case "record":
      return shape.fields.flatMap((field) => sizeNames(field.shape));
    default:
      return [];
  }
}

/**
 * A value of `shape`: a boolean, or text as `simulate` reads it, such as `3`,
 * `[1, 2]` or `{x = 1; y = true}`. `undefined` if none can be written.
 */
function generated(
  shape: ShapeReport,
  seed: string,
  sizeOf: (name: string) => number,
): Cell | undefined {
  const random = uniform(seed);
  switch (shape.kind) {
    case "bool":
      return random < 0.5;
    case "int":
      return String(Math.floor(random * 21) - 10);
    // Machine integers: small numbers too, in range.
    case "machine":
      return String(Math.floor(random * 21) - (shape.signed ? 10 : 0));
    case "real":
      return (Math.round(random * 400 - 200) / 20).toFixed(2);
    case "enum":
      return shape.variants[Math.floor(random * shape.variants.length)];
    case "array": {
      const count = /^\d+$/.test(shape.size) ? Number(shape.size) : sizeOf(shape.size);
      if (!Number.isInteger(count) || count < 0 || count > 1000) return undefined;
      const elements = [];
      for (let index = 0; index < count; index++) {
        const element = generated(shape.element, `${seed}/${index}`, sizeOf);
        if (element === undefined) return undefined;
        elements.push(String(element));
      }
      return `[${elements.join(", ")}]`;
    }
    case "record": {
      const fields = [];
      for (const field of shape.fields) {
        const value = generated(field.shape, `${seed}/${field.name}`, sizeOf);
        if (value === undefined) return undefined;
        fields.push(`${field.name} = ${String(value)}`);
      }
      return `{${fields.join("; ")}}`;
    }
    case "other":
      return undefined;
  }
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

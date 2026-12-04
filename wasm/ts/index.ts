/**
 * The Lustre toolchain in WebAssembly, with typed results.
 *
 * Call `load` once before anything else.
 */
import initWasm, * as raw from "../pkg/lustre_wasm.js";

import type {
  CheckResult,
  DiagnosticReport,
  DialectInfo,
  FixReport,
  OutcomeReport,
  RunReport,
  Settings,
  TraceReport,
  VerdictReport,
} from "./generated.ts";

// The shapes come from the Rust types; see src/bin/typescript.rs.
export type * from "./generated.ts";

/** Shorter names for the types that the API returns. */
export type Diagnostic = DiagnosticReport;
export type Fix = FixReport;
export type Run = RunReport;
export type Outcome = OutcomeReport;
export type Trace = TraceReport;
export type Verdict = VerdictReport;
export type { CheckResult, Settings };

/** A conversation with an SMT solver, one SMT-LIB command at a time. */
export interface SolverSession {
  /** Sends one command and resolves to the solver's reply. */
  exchange(command: string): Promise<string>;
  close(): void;
}

/**
 * Loads the WebAssembly module. In a browser it is fetched next to this
 * module; elsewhere, pass its bytes.
 */
export async function load(module?: BufferSource): Promise<void> {
  await initWasm(module === undefined ? undefined : { module_or_path: module });
}

export function check(source: string, settings: Settings = {}): CheckResult {
  return JSON.parse(raw.check(source, JSON.stringify(settings)));
}

/**
 * Runs `node` on a CSV table of inputs: a header with one name per input, then
 * one row per step. `steps` is required for a node without inputs.
 */
export function simulate(
  source: string,
  node: string,
  inputs: string,
  options: { settings?: Settings; steps?: number } = {},
): Run {
  return JSON.parse(
    raw.simulate(source, JSON.stringify(options.settings ?? {}), node, inputs, options.steps),
  );
}

/**
 * Proves the properties of `node`, or of the nodes that Kind 2 would analyse.
 * `openSession` is called twice per node; the sessions are closed afterwards.
 */
export async function prove(
  source: string,
  openSession: () => SolverSession,
  options: { settings?: Settings; node?: string; maxDepth?: number } = {},
): Promise<Outcome[]> {
  const result = await raw.prove(
    source,
    JSON.stringify(options.settings ?? {}),
    options.node,
    options.maxDepth ?? 50,
    openSession,
  );
  return JSON.parse(result);
}

/** The long-form explanation of a diagnostic code. */
export function explain(code: string): string | undefined {
  return raw.explain(code) ?? undefined;
}

/** Every dialect, with its feature flags and their descriptions. */
export function dialects(): DialectInfo[] {
  return JSON.parse(raw.dialects());
}

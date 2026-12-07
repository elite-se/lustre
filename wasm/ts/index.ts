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
  StateGraph,
  StateMachine,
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
  /** Hears what the next check asks, in words. Optional. */
  note?(text: string): void;
}

/**
 * What a session is for: the base case or the inductive step of a proof, a
 * query that looks for invariants, or listing the states of a state graph and
 * simplifying its guards.
 */
export type SessionRole = "base" | "step" | "invariant" | "graph" | "guards";

/** Opens a fresh session for `node`, for the given role. */
export type OpenSession = (node: string, role: SessionRole) => SolverSession;

export { recordSessions, type Recording } from "./transcript.ts";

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
 * `openSession` is called for each engine of a proof, and for each query that
 * looks for invariants; the sessions are closed afterwards.
 *
 * With `parallel`, the engines run at once, and calls of different sessions
 * may overlap: only for sessions that can run side by side. Otherwise the
 * engines take turns, and no two sessions are busy at once.
 */
export async function prove(
  source: string,
  openSession: OpenSession,
  options: { settings?: Settings; node?: string; maxDepth?: number; parallel?: boolean } = {},
): Promise<Outcome[]> {
  const result = await raw.prove(
    source,
    JSON.stringify(options.settings ?? {}),
    options.node,
    options.maxDepth ?? 50,
    options.parallel ?? false,
    openSession,
  );
  return JSON.parse(result);
}

/** The state machine of `node`, with every call inlined, as the prover sees it. */
export function stateMachine(
  source: string,
  node: string,
  options: { settings?: Settings } = {},
): StateMachine {
  return JSON.parse(raw.state_machine(source, JSON.stringify(options.settings ?? {}), node));
}

/**
 * The states of `node` that runs reach, with the inputs that lead between
 * them, found with a solver. `openSession` is called twice.
 */
export async function stateGraph(
  source: string,
  node: string,
  openSession: OpenSession,
  options: { settings?: Settings } = {},
): Promise<StateGraph> {
  return JSON.parse(
    await raw.state_graph(source, JSON.stringify(options.settings ?? {}), node, openSession),
  );
}

/** The long-form explanation of a diagnostic code. */
export function explain(code: string): string | undefined {
  return raw.explain(code) ?? undefined;
}

/** Every dialect, with its feature flags and their descriptions. */
export function dialects(): DialectInfo[] {
  return JSON.parse(raw.dialects());
}

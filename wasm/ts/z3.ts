/**
 * Solver sessions on Z3 compiled to WebAssembly (the `z3-solver` package).
 *
 * The caller loads Z3, because that differs between Node.js and browsers, and
 * passes in what `init()` returns.
 */
import type { OpenSession, SolverSession } from "./index.ts";

/** The part of what z3-solver's `init()` returns that a session needs. */
export interface Z3LowLevel {
  Z3: {
    mk_config(): unknown;
    del_config(config: unknown): void;
    mk_context_rc(config: unknown): unknown;
    del_context(context: unknown): void;
    interrupt(context: unknown): void;
    eval_smtlib2_string(context: unknown, command: string): Promise<string>;
  };
  /** The Emscripten module. */
  em?: Partial<Emscripten>;
}

interface Emscripten {
  HEAPU8: Uint8Array;
  _malloc(size: number): number;
  _free(pointer: number): void;
  _async_Z3_eval_smtlib2_string(context: unknown, command: number): void;
  async_call<T>(f: (...args: never[]) => void, ...args: unknown[]): Promise<T>;
}

/**
 * Returns a function that opens a fresh session: one Z3 context, which reads
 * SMT-LIB text. Z3 answers each command with one reply.
 *
 * Z3 solves on its own worker threads, so a session does not block the page.
 * An instance of Z3 runs one call at a time: the calls of its sessions wait
 * for each other. Given several instances, the sessions of a proof go to them
 * by role, the base case to the first, the inductive step to the second and
 * the queries that look for invariants to the third, and run side by side.
 */
export function z3Sessions(z3: Z3LowLevel | Z3LowLevel[]): OpenSession {
  const instances = (Array.isArray(z3) ? z3 : [z3]).map(instance);
  return (_node, role) => {
    const at = role === "step" ? 1 : role === "invariant" ? 2 : 0;
    return instances[at % instances.length]();
  };
}

/**
 * For each instance of Z3, its last call so far, of any session: the next one
 * starts when it ends. A call can outlive its proof, when the proof is
 * decided while a check of another engine still runs.
 */
const lastCalls = new WeakMap<object, Promise<unknown>>();

/** Opens sessions on one instance of Z3, whose calls run one at a time. */
function instance({ Z3, em }: Z3LowLevel): () => SolverSession {
  const evaluate = heapEvaluate(em) ?? Z3.eval_smtlib2_string;
  return () => {
    const config = Z3.mk_config();
    const context = Z3.mk_context_rc(config);
    Z3.del_config(config);
    let open = true;
    // The last call of this session, and whether Z3 is working on it.
    let own: Promise<unknown> = Promise.resolve();
    let running = false;
    return {
      exchange: (command) => {
        const last = lastCalls.get(Z3) ?? Promise.resolve();
        const reply = last.then(async () => {
          if (!open) throw new Error("the session is closed");
          running = true;
          try {
            return await evaluate(context, command);
          } finally {
            running = false;
          }
        });
        own = reply.catch(() => undefined);
        lastCalls.set(Z3, own);
        return reply;
      },
      close: () => {
        if (open) {
          open = false;
          // A check in progress, of an engine that is no longer needed, gives
          // up, so that the next proof need not wait for it. The page may
          // wait a moment for a lock of Z3's worker, and Emscripten warns
          // about blocking the main thread; the worker never waits for the
          // page while it solves. The context goes once the call has ended.
          if (running) Z3.interrupt(context);
          void own.then(() => Z3.del_context(context));
        }
      },
    };
  };
}

/**
 * `eval_smtlib2_string` without a race in z3-solver 5.4.
 *
 * The package passes the command through Emscripten's `ccall`, which puts the
 * string on the stack and releases it as soon as the call returns. The call
 * only starts the work on a worker thread, which then reads released memory.
 * In a browser the next call overwrites it, and Z3 reports a syntax error in a
 * command it never got. Here the command lives on the heap until Z3 replies.
 */
function heapEvaluate(
  em: Partial<Emscripten> | undefined,
): ((context: unknown, command: string) => Promise<string>) | undefined {
  if (
    !em?.HEAPU8 ||
    !em._malloc ||
    !em._free ||
    !em._async_Z3_eval_smtlib2_string ||
    !em.async_call
  ) {
    return undefined;
  }
  const module = em as Emscripten;
  const encoder = new TextEncoder();
  return async (context, command) => {
    const bytes = encoder.encode(command);
    const pointer = module._malloc(bytes.length + 1);
    // Read HEAPU8 each time: it is replaced when the memory grows.
    module.HEAPU8.set(bytes, pointer);
    module.HEAPU8[pointer + bytes.length] = 0;
    try {
      return await module.async_call<string>(
        module._async_Z3_eval_smtlib2_string,
        context,
        pointer,
      );
    } finally {
      module._free(pointer);
    }
  };
}

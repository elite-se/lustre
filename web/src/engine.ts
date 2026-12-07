/**
 * Loads the toolchain and the solver, once, for the whole page.
 *
 * The toolchain is small and loads at once. Z3 is about 40 MB, so it loads in
 * the background, and only proving waits for it.
 */
import { load, type OpenSession } from "@lustre/wasm";
import { z3Sessions } from "@lustre/wasm/z3";

export * from "@lustre/wasm";

let toolchain: Promise<void> | undefined;
let solver: Promise<Solver> | undefined;

/** Z3, ready to open sessions. */
export interface Solver {
  open: OpenSession;
  /**
   * Whether the engines of a proof can run at once: each has an instance of Z3
   * of its own.
   */
  parallel: boolean;
}

/**
 * One instance of Z3 per engine that runs at once: the base case, the
 * inductive step, and the engines that look for invariants. Each instance
 * reserves 2 GiB of address space, of which it uses what it needs.
 */
const INSTANCES = 3;

export function loadToolchain(): Promise<void> {
  toolchain ??= load();
  return toolchain;
}

export function loadSolver(): Promise<Solver> {
  solver ??= (async () => {
    if (!globalThis.crossOriginIsolated) {
      throw new Error(
        "the page is not cross-origin isolated, so Z3 cannot use threads; " +
          "serve it with the headers that vite.config.ts sets",
      );
    }
    const { init } = await import("z3-solver");
    const instances = [await init()];
    // A browser that cannot give the others their memory proves in sequence.
    try {
      while (instances.length < INSTANCES) instances.push(await init());
    } catch {
      // One instance is enough.
    }
    return { open: z3Sessions(instances), parallel: instances.length === INSTANCES };
  })();
  return solver;
}

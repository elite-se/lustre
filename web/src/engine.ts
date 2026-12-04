/**
 * Loads the toolchain and the solver, once, for the whole page.
 *
 * The toolchain is small and loads at once. Z3 is about 40 MB, so it loads in
 * the background, and only proving waits for it.
 */
import { load, type SolverSession } from "@lustre/wasm";
import { z3Sessions } from "@lustre/wasm/z3";

export * from "@lustre/wasm";

let toolchain: Promise<void> | undefined;
let solver: Promise<() => SolverSession> | undefined;

export function loadToolchain(): Promise<void> {
  toolchain ??= load();
  return toolchain;
}

export function loadSolver(): Promise<() => SolverSession> {
  solver ??= (async () => {
    if (!globalThis.crossOriginIsolated) {
      throw new Error(
        "the page is not cross-origin isolated, so Z3 cannot use threads; " +
          "serve it with the headers that vite.config.ts sets",
      );
    }
    const { init } = await import("z3-solver");
    return z3Sessions(await init());
  })();
  return solver;
}

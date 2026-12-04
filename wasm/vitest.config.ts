import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // Loading Z3 compiled to WebAssembly takes a few seconds.
    hookTimeout: 60_000,
    testTimeout: 60_000,
  },
});

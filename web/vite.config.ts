import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";

import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

// Z3 compiled to WebAssembly uses threads, so it needs SharedArrayBuffer, which
// browsers only offer to a page that is isolated from other origins.
const isolation = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
};

/**
 * Serves Z3's loader and module at /z3/. They must not be bundled: the loader
 * starts its worker threads from its own URL (see the z3-solver README).
 */
function z3Files(): Plugin {
  const require = createRequire(import.meta.url);
  const build = join(dirname(require.resolve("z3-solver/package.json")), "build");
  const files: Record<string, string> = {
    "z3/z3-built.js": "text/javascript",
    "z3/z3-built.wasm": "application/wasm",
  };
  return {
    name: "z3-files",
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        const path = request.url?.split("?")[0].replace(/^\//, "") ?? "";
        const type = files[path];
        if (!type) return next();
        response.setHeader("Content-Type", type);
        for (const [name, value] of Object.entries(isolation)) response.setHeader(name, value);
        response.end(readFileSync(join(build, path.replace("z3/", ""))));
      });
    },
    generateBundle() {
      for (const path of Object.keys(files)) {
        this.emitFile({
          type: "asset",
          fileName: path,
          source: readFileSync(join(build, path.replace("z3/", ""))),
        });
      }
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), z3Files()],
  resolve: { alias: { "@": resolve(import.meta.dirname, "src") } },
  server: { headers: isolation },
  preview: { headers: isolation },
});

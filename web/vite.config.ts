import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";

import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

// Z3 compiled to WebAssembly uses threads, so it needs SharedArrayBuffer, which
// browsers only offer to a page that is isolated from other origins. The dev
// server sends these headers; a host that cannot, such as GitHub Pages, gets
// them from coi-serviceworker, which index.html loads first.
const isolation = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
};

/**
 * Serves Z3's loader and module at z3/, and the service worker that isolates
 * the page at coi-serviceworker.js. They must not be bundled: the loader
 * starts its worker threads from its own URL (see the z3-solver README), and
 * a service worker's URL sets what it controls.
 */
function staticFiles(): Plugin {
  const require = createRequire(import.meta.url);
  const z3 = join(dirname(require.resolve("z3-solver/package.json")), "build");
  const coi = dirname(require.resolve("coi-serviceworker/package.json"));
  const files: Record<string, { source: string; type: string }> = {
    "z3/z3-built.js": { source: join(z3, "z3-built.js"), type: "text/javascript" },
    "z3/z3-built.wasm": { source: join(z3, "z3-built.wasm"), type: "application/wasm" },
    "coi-serviceworker.js": {
      source: join(coi, "coi-serviceworker.js"),
      type: "text/javascript",
    },
  };
  return {
    name: "z3-files",
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        const path = request.url?.split("?")[0].replace(/^\//, "") ?? "";
        const file = files[path];
        if (!file) return next();
        response.setHeader("Content-Type", file.type);
        for (const [name, value] of Object.entries(isolation)) response.setHeader(name, value);
        response.end(readFileSync(file.source));
      });
    },
    generateBundle() {
      for (const [path, file] of Object.entries(files)) {
        this.emitFile({ type: "asset", fileName: path, source: readFileSync(file.source) });
      }
    },
  };
}

export default defineConfig({
  // Relative, so that the app runs from any path, such as GitHub Pages'
  // /lustre/.
  base: "./",
  plugins: [react(), tailwindcss(), staticFiles()],
  resolve: { alias: { "@": resolve(import.meta.dirname, "src") } },
  server: { headers: isolation },
  preview: { headers: isolation },
});

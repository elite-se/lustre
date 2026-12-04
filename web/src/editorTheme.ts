import { Compartment, Prec, type Extension } from "@codemirror/state";
import { oneDark } from "@codemirror/theme-one-dark";
import { EditorView } from "@codemirror/view";

// Take the page's background, in both themes, rather than the editor theme's.
const blend = EditorView.theme({
  "&": { backgroundColor: "transparent" },
  ".cm-gutters": { backgroundColor: "transparent", borderRight: "1px solid var(--border)" },
});

const darkScheme = () => window.matchMedia("(prefers-color-scheme: dark)");

/**
 * The colours of a CodeMirror view: the dark theme while the page is dark,
 * on the page's background. `follow` keeps a view in step with the page and
 * returns a function that stops it.
 */
export function colorScheme(): { extension: Extension; follow(view: EditorView): () => void } {
  const theme = new Compartment();
  return {
    extension: [
      theme.of(darkScheme().matches ? oneDark : []),
      // The first of two themes wins; this one must override the dark theme.
      Prec.highest(blend),
    ],
    follow(view) {
      const scheme = darkScheme();
      const update = () =>
        view.dispatch({ effects: theme.reconfigure(scheme.matches ? oneDark : []) });
      scheme.addEventListener("change", update);
      return () => scheme.removeEventListener("change", update);
    },
  };
}

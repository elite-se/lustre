import { setDiagnostics, type Diagnostic as EditorDiagnostic } from "@codemirror/lint";
import { Compartment, EditorState, Prec } from "@codemirror/state";
import { oneDark } from "@codemirror/theme-one-dark";
import { EditorView } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { useEffect, useEffectEvent, useImperativeHandle, useRef, type Ref } from "react";

import type { Diagnostic, Fix } from "./engine";
import { lustre } from "./lustreLanguage";

export interface EditorHandle {
  /** Selects a range, given in UTF-16 offsets, and scrolls it into view. */
  reveal(from: number, to: number): void;
  /** Replaces the whole text. */
  load(source: string): void;
  /** Applies a fix, whose places count UTF-16 offsets. */
  apply(fix: Fix): void;
}

interface Props {
  initial: string;
  /** The source the diagnostics belong to; they are shown only while it matches. */
  checked: { source: string; diagnostics: Diagnostic[] } | null;
  onChange(source: string): void;
  ref?: Ref<EditorHandle>;
}

const theme = new Compartment();

/**
 * Marks the editor as code, so that spell checkers, grammar tools and page
 * translation leave it alone. Grammarly and LanguageTool each honour their own
 * attribute.
 */
const code = [
  EditorView.contentAttributes.of({
    spellcheck: "false",
    autocorrect: "off",
    autocapitalize: "off",
    translate: "no",
    "aria-label": "Lustre source",
    "data-gramm": "false",
    "data-gramm_editor": "false",
    "data-enable-grammarly": "false",
    "data-lt-active": "false",
  }),
  EditorView.editorAttributes.of({ translate: "no" }),
];

// Take the page's background, in both themes, rather than the editor theme's.
const blend = EditorView.theme({
  "&": { backgroundColor: "transparent" },
  ".cm-gutters": { backgroundColor: "transparent", borderRight: "1px solid var(--border)" },
});
const darkScheme = () => window.matchMedia("(prefers-color-scheme: dark)");

export function Editor({ initial, checked, onChange, ref }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  // The editor is created once; `initial` only seeds it.
  const seed = useRef(initial);
  const changed = useEffectEvent(onChange);

  useEffect(() => {
    const editor = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: seed.current,
        extensions: [
          basicSetup,
          lustre,
          code,
          theme.of(darkScheme().matches ? oneDark : []),
          // The first of two themes wins; this one must override the dark theme.
          Prec.highest(blend),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) changed(update.state.doc.toString());
          }),
        ],
      }),
    });
    view.current = editor;
    const scheme = darkScheme();
    const follow = () =>
      editor.dispatch({ effects: theme.reconfigure(scheme.matches ? oneDark : []) });
    scheme.addEventListener("change", follow);
    return () => {
      scheme.removeEventListener("change", follow);
      editor.destroy();
    };
  }, []);

  useImperativeHandle(ref, () => ({
    reveal(from, to) {
      const editor = view.current;
      if (!editor) return;
      editor.dispatch({
        selection: { anchor: from, head: to },
        effects: EditorView.scrollIntoView(from, { y: "center" }),
      });
      editor.focus();
    },
    apply(fix) {
      view.current?.dispatch({ changes: changesOf(fix) });
    },
    load(source) {
      const editor = view.current;
      if (!editor) return;
      editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: source } });
    },
  }));

  useEffect(() => {
    const editor = view.current;
    if (!editor) return;
    // Results for an older text would point at the wrong places.
    const current = checked && checked.source === editor.state.doc.toString() ? checked : null;
    editor.dispatch(setDiagnostics(editor.state, current ? current.diagnostics.map(toEditor) : []));
  }, [checked]);

  return (
    <div
      className="h-full overflow-hidden [&_.cm-editor]:h-full [&_.cm-scroller]:font-mono [&_.cm-scroller]:text-[13px]"
      ref={host}
    />
  );
}

function toEditor(diagnostic: Diagnostic): EditorDiagnostic {
  const { place } = diagnostic.primary;
  const detail = [diagnostic.primary.message, ...diagnostic.notes, ...diagnostic.help]
    .filter(Boolean)
    .join("\n");
  return {
    from: place.startUtf16,
    to: place.endUtf16,
    severity: diagnostic.severity,
    source: diagnostic.code,
    message: detail ? `${diagnostic.message}\n${detail}` : diagnostic.message,
    actions: diagnostic.fixes.map((fix) => ({
      name: fix.message,
      apply(view) {
        view.dispatch({ changes: changesOf(fix) });
      },
    })),
  };
}

function changesOf(fix: Fix) {
  return fix.edits.map((edit) => ({
    from: edit.place.startUtf16,
    to: edit.place.endUtf16,
    insert: edit.replacement,
  }));
}

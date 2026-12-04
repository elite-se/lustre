import { EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { useEffect, useRef } from "react";

import { colorScheme } from "./editorTheme";

interface Props {
  text: string;
  /** The highlighting. */
  language: Extension;
  label: string;
  className?: string;
}

/** Text that can be read, searched and copied, but not changed. */
export function CodeView({ text, language, label, className }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const seed = useRef(text);

  useEffect(() => {
    const colors = colorScheme();
    const editor = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: seed.current,
        extensions: [
          basicSetup,
          language,
          colors.extension,
          EditorState.readOnly.of(true),
          EditorView.contentAttributes.of({ "aria-label": label, translate: "no" }),
        ],
      }),
    });
    view.current = editor;
    const stop = colors.follow(editor);
    return () => {
      stop();
      editor.destroy();
    };
  }, [language, label]);

  useEffect(() => {
    const editor = view.current;
    if (!editor || editor.state.doc.toString() === text) return;
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: text } });
  }, [text]);

  return <div ref={host} className={className} />;
}

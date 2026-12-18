import { StreamLanguage, type StreamParser } from "@codemirror/language";

const keywords = new Set([
  "node",
  "function",
  "returns",
  "var",
  "const",
  "type",
  "enum",
  "struct",
  "subrange",
  "of",
  "let",
  "tel",
  "include",
  "assert",
  "check",
  "if",
  "then",
  "else",
  "pre",
  "fby",
  "not",
  "and",
  "or",
  "xor",
  "div",
  "mod",
  "lsh",
  "rsh",
  "when",
  "merge",
  "activate",
  "restart",
  "every",
  "initial",
  "default",
  "condact",
  "current",
  "param",
  "invariant",
  "elsif",
  "fi",
  "cond",
  "otherwise",
  "end",
  "frame",
  "subtype",
  "any",
  "choose",
  "reachable",
  "provided",
  "from",
  "within",
  "at",
]);
const types = new Set([
  "bool",
  "int",
  "real",
  "int8",
  "int16",
  "int32",
  "int64",
  "uint8",
  "uint16",
  "uint32",
  "uint64",
]);

interface State {
  /** Inside a block comment: the text that ends it, `*)` or `*\/`. */
  commentEnd: string | null;
}

/** Highlighting for the Lustre dialect of Kind 2. */
export const lustreParser: StreamParser<State> = {
  name: "lustre",
  startState: () => ({ commentEnd: null }),
  token(stream, state) {
    if (state.commentEnd) {
      const end = state.commentEnd;
      while (!stream.eol()) {
        if (stream.match(end)) {
          state.commentEnd = null;
          return "comment";
        }
        stream.next();
      }
      return "comment";
    }
    if (stream.eatSpace()) return null;
    if (stream.match(/^--[%!](PROPERTY|MAIN)\b/)) return "meta";
    if (stream.match("--")) {
      stream.skipToEnd();
      return "comment";
    }
    for (const [open, close] of [
      ["(*", "*)"],
      ["/*", "*/"],
    ]) {
      if (stream.match(open)) {
        state.commentEnd = close;
        return "comment";
      }
    }
    if (stream.match(/^"[^"\n]*"/)) return "string";
    // Hexadecimal first: `0x1F`, `0x1.8`, `0x.8`, `0x1p4`, as the lexer reads them.
    if (stream.match(/^0x([\da-fA-F]+\.?[\da-fA-F]*|\.[\da-fA-F]+)(p[+-]?\d+)?/)) return "number";
    if (stream.match(/^(\d*\.\d+([eE][+-]?\d+)?|\d+\.?[eE][+-]?\d+|\d+)/)) return "number";
    const word = stream.match(/^[A-Za-z_]\w*/) as RegExpMatchArray | null;
    if (word) {
      if (word[0] === "true" || word[0] === "false") return "atom";
      if (keywords.has(word[0])) return "keyword";
      if (types.has(word[0])) return "typeName";
      return "variableName";
    }
    if (stream.match(/^(==>|->|=>|<>|<=|>=|&&|\|\||[-+*/=<>!])/)) return "operator";
    stream.next();
    return null;
  },
  languageData: { commentTokens: { line: "--", block: { open: "(*", close: "*)" } } },
};

export const lustre = StreamLanguage.define(lustreParser);

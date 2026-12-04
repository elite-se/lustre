import { StreamLanguage, type StreamParser } from "@codemirror/language";

const commands = new Set([
  "assert",
  "check-sat",
  "declare-const",
  "declare-datatypes",
  "declare-fun",
  "declare-sort",
  "define-fun",
  "echo",
  "get-model",
  "get-value",
  "pop",
  "push",
  "reset",
  "set-logic",
  "set-option",
]);
const operators = new Set([
  "and",
  "or",
  "not",
  "xor",
  "ite",
  "distinct",
  "div",
  "mod",
  "to_real",
  "to_int",
]);
const sorts = new Set(["Bool", "Int", "Real"]);

/** Highlighting for SMT-LIB 2.6 scripts. */
export const smtlibParser: StreamParser<null> = {
  name: "smtlib",
  startState: () => null,
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.match(";")) {
      stream.skipToEnd();
      return "comment";
    }
    // In a string, `""` stands for one `"`.
    if (stream.match(/^"([^"]|"")*"/)) return "string";
    if (stream.match(/^\|[^|]*\|/)) return "variableName";
    if (stream.match(/^:[\w-]+/)) return "meta";
    if (stream.match(/^\d+(\.\d+)?/)) return "number";
    const word = stream.match(/^[^\s()|";]+/) as RegExpMatchArray | null;
    if (word) {
      if (word[0] === "true" || word[0] === "false") return "atom";
      if (commands.has(word[0])) return "keyword";
      if (sorts.has(word[0])) return "typeName";
      if (operators.has(word[0]) || /^[-+*/=<>]+$/.test(word[0])) return "operator";
      return "variableName";
    }
    stream.next();
    return "bracket";
  },
  languageData: { commentTokens: { line: ";" } },
};

export const smtlib = StreamLanguage.define(smtlibParser);

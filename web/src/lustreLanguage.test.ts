import { StringStream } from "@codemirror/language";
import { expect, test } from "vitest";

import { lustreParser } from "./lustreLanguage";

/** The token type of each piece of `line`. */
function tokens(line: string): [string, string | null][] {
  const parser = lustreParser;
  const state = parser.startState!(2);
  const stream = new StringStream(line, 4, 2);
  const result: [string, string | null][] = [];
  while (!stream.eol()) {
    const style = parser.token(stream, state);
    const text = stream.current();
    if (text.trim()) result.push([text, style]);
    stream.start = stream.pos;
  }
  return result;
}

test("the keywords of Kind 2's property forms", () => {
  expect(tokens("check reachable x from 2 within 8;")).toEqual([
    ["check", "keyword"],
    ["reachable", "keyword"],
    ["x", "variableName"],
    ["from", "keyword"],
    ["2", "number"],
    ["within", "keyword"],
    ["8", "number"],
    [";", null],
  ]);
  expect(tokens("check y provided x;")).toEqual([
    ["check", "keyword"],
    ["y", "variableName"],
    ["provided", "keyword"],
    ["x", "variableName"],
    [";", null],
  ]);
});

test("keywords, types, numbers, operators and names", () => {
  expect(tokens("x = 0 -> pre x + 1.5;")).toEqual([
    ["x", "variableName"],
    ["=", "operator"],
    ["0", "number"],
    ["->", "operator"],
    ["pre", "keyword"],
    ["x", "variableName"],
    ["+", "operator"],
    ["1.5", "number"],
    [";", null],
  ]);
  expect(tokens("0x1F + 0x1.8p-1")).toEqual([
    ["0x1F", "number"],
    ["+", "operator"],
    ["0x1.8p-1", "number"],
  ]);
  expect(tokens("a ==> b && c")).toEqual([
    ["a", "variableName"],
    ["==>", "operator"],
    ["b", "variableName"],
    ["&&", "operator"],
    ["c", "variableName"],
  ]);
  expect(tokens("param k: int;")[0]).toEqual(["param", "keyword"]);
  expect(tokens("frame (y) let if c then y = 1; fi tel").map(([, style]) => style)).toEqual([
    "keyword",
    null,
    "variableName",
    null,
    "keyword",
    "keyword",
    "variableName",
    "keyword",
    "variableName",
    "operator",
    "number",
    null,
    "keyword",
    "keyword",
  ]);
  expect(tokens("node n(a: int)")[0]).toEqual(["node", "keyword"]);
  expect(tokens("a: int")[2]).toEqual(["int", "typeName"]);
});

test("annotations are not comments, other `--` lines are", () => {
  expect(tokens("--%PROPERTY x > 0;")[0]).toEqual(["--%PROPERTY", "meta"]);
  expect(tokens("-- a comment")).toEqual([["-- a comment", "comment"]]);
});
